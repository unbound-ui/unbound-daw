use std::error::Error;
use std::fmt;

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const REALTIME_MIN: u8 = 0xF8;
const EXTENDED_MANUFACTURER_PREFIX: u8 = 0x00;
const DATA_BYTE_MAX: u8 = 0x7F;
const EDUCATIONAL_MANUFACTURER_ID: u8 = 0x7D;
const UNIVERSAL_NON_REALTIME_ID: u8 = 0x7E;
const UNIVERSAL_REALTIME_ID: u8 = 0x7F;
const MIN_CHUNK_BYTES: usize = 3;
const MIN_MESSAGE_BYTES: usize = 3;
const DEFAULT_MAX_CHUNK_BYTES: usize = 64;
const DEFAULT_MAX_MESSAGE_BYTES: usize = 65_536;
const DEFAULT_TIMEOUT_MS: u64 = 2_000;
const DEFAULT_INTER_CHUNK_DELAY_US: u32 = 1_000;

pub fn sysex_start_byte() -> u8 {
    SYSEX_START
}

pub fn sysex_end_byte() -> u8 {
    SYSEX_END
}

pub fn default_max_chunk_bytes() -> usize {
    DEFAULT_MAX_CHUNK_BYTES
}

pub fn default_max_message_bytes() -> usize {
    DEFAULT_MAX_MESSAGE_BYTES
}

pub fn default_timeout_ms() -> u64 {
    DEFAULT_TIMEOUT_MS
}

pub fn is_valid_data_byte(byte: u8) -> bool {
    byte <= DATA_BYTE_MAX
}

pub fn is_realtime_byte(byte: u8) -> bool {
    byte >= REALTIME_MIN
}

pub fn is_non_realtime_status_byte(byte: u8) -> bool {
    byte > DATA_BYTE_MAX && byte < REALTIME_MIN && byte != SYSEX_START && byte != SYSEX_END
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysExFramerError {
    InvalidChunkSize {
        chunk_bytes: usize,
        min_bytes: usize,
    },
    InvalidMessageLimit {
        limit_bytes: usize,
        min_bytes: usize,
    },
    ChunkExceedsMessageLimit {
        chunk_bytes: usize,
        limit_bytes: usize,
    },
    InvalidTimeoutMs {
        timeout_ms: u64,
    },
    InvalidDataByte {
        index: usize,
        byte: u8,
    },
    InvalidStandardManufacturerId {
        byte: u8,
    },
    InvalidExtendedManufacturerId {
        high: u8,
        low: u8,
    },
    EmptyManufacturerSection,
    TruncatedExtendedManufacturerId {
        available_bytes: usize,
    },
    MessageExceedsLimit {
        wire_bytes: usize,
        limit_bytes: usize,
    },
}

impl SysExFramerError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidChunkSize {
                chunk_bytes,
                min_bytes,
            } => format!("分片上限字节数 {chunk_bytes} 无效，至少需要 {min_bytes} 字节"),
            Self::InvalidMessageLimit {
                limit_bytes,
                min_bytes,
            } => format!("消息缓冲区上限 {limit_bytes} 字节无效，至少需要 {min_bytes} 字节"),
            Self::ChunkExceedsMessageLimit {
                chunk_bytes,
                limit_bytes,
            } => format!("单分片大小 {chunk_bytes} 字节不得超过消息上限 {limit_bytes} 字节"),
            Self::InvalidTimeoutMs { timeout_ms } => {
                format!("超时阈值 {timeout_ms} 毫秒无效，必须大于 0 毫秒")
            }
            Self::InvalidDataByte { index, byte } => {
                format!(
                    "第 {index} 个负载字节 0x{byte:02X} 非法，SysEx 数据字节必须为 7-bit（0x00..=0x7F）"
                )
            }
            Self::InvalidStandardManufacturerId { byte } => {
                format!("单字节厂商标识 0x{byte:02X} 非法，必须在 0x01..=0x7F 范围内")
            }
            Self::InvalidExtendedManufacturerId { high, low } => {
                format!(
                    "三字节扩展厂商标识 0x00 0x{high:02X} 0x{low:02X} 非法，后两字节必须为 7-bit 且不可全为 0x00"
                )
            }
            Self::EmptyManufacturerSection => {
                String::from("系统专有消息缺少厂商标识，无法完成解析")
            }
            Self::TruncatedExtendedManufacturerId { available_bytes } => {
                format!("三字节扩展厂商标识不完整，仅收到 {available_bytes} 字节")
            }
            Self::MessageExceedsLimit {
                wire_bytes,
                limit_bytes,
            } => format!("封帧后总长度 {wire_bytes} 字节超出上限 {limit_bytes} 字节"),
        }
    }
}

impl fmt::Display for SysExFramerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for SysExFramerError {}

pub fn validate_seven_bit_payload(payload: &[u8]) -> Result<(), SysExFramerError> {
    for (index, &byte) in payload.iter().enumerate() {
        if !is_valid_data_byte(byte) {
            return Err(SysExFramerError::InvalidDataByte { index, byte });
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManufacturerCategory {
    Commercial,
    EducationalDevelopment,
    UniversalNonRealtime,
    UniversalRealtime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManufacturerId {
    Standard(u8),
    Extended(u8, u8),
}

impl ManufacturerId {
    pub fn standard(id: u8) -> Result<Self, SysExFramerError> {
        if id == EXTENDED_MANUFACTURER_PREFIX || !is_valid_data_byte(id) {
            return Err(SysExFramerError::InvalidStandardManufacturerId { byte: id });
        }
        Ok(Self::Standard(id))
    }

    pub fn extended(high: u8, low: u8) -> Result<Self, SysExFramerError> {
        if !is_valid_data_byte(high) || !is_valid_data_byte(low) || (high == 0 && low == 0) {
            return Err(SysExFramerError::InvalidExtendedManufacturerId { high, low });
        }
        Ok(Self::Extended(high, low))
    }

    pub fn parse(bytes: &[u8]) -> Result<(Self, usize), SysExFramerError> {
        let Some(&first) = bytes.first() else {
            return Err(SysExFramerError::EmptyManufacturerSection);
        };
        if first == EXTENDED_MANUFACTURER_PREFIX {
            if bytes.len() < 3 {
                return Err(SysExFramerError::TruncatedExtendedManufacturerId {
                    available_bytes: bytes.len(),
                });
            }
            let id = Self::extended(bytes[1], bytes[2])?;
            return Ok((id, 3));
        }
        let id = Self::standard(first)?;
        Ok((id, 1))
    }

    pub fn encoded_len(&self) -> usize {
        match self {
            Self::Standard(_) => 1,
            Self::Extended(_, _) => 3,
        }
    }

    pub fn encode_into(&self, out: &mut Vec<u8>) {
        match *self {
            Self::Standard(id) => out.push(id),
            Self::Extended(high, low) => {
                out.push(EXTENDED_MANUFACTURER_PREFIX);
                out.push(high);
                out.push(low);
            }
        }
    }

    pub fn category(&self) -> ManufacturerCategory {
        match *self {
            Self::Standard(EDUCATIONAL_MANUFACTURER_ID) => {
                ManufacturerCategory::EducationalDevelopment
            }
            Self::Standard(UNIVERSAL_NON_REALTIME_ID) => ManufacturerCategory::UniversalNonRealtime,
            Self::Standard(UNIVERSAL_REALTIME_ID) => ManufacturerCategory::UniversalRealtime,
            Self::Standard(_) | Self::Extended(_, _) => ManufacturerCategory::Commercial,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SystemRealtimeMessage {
    TimingClock,
    UndefinedF9,
    Start,
    Continue,
    Stop,
    UndefinedFd,
    ActiveSensing,
    SystemReset,
}

impl SystemRealtimeMessage {
    pub fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0xF8 => Some(Self::TimingClock),
            0xF9 => Some(Self::UndefinedF9),
            0xFA => Some(Self::Start),
            0xFB => Some(Self::Continue),
            0xFC => Some(Self::Stop),
            0xFD => Some(Self::UndefinedFd),
            0xFE => Some(Self::ActiveSensing),
            0xFF => Some(Self::SystemReset),
            _ => None,
        }
    }

    pub fn to_byte(self) -> u8 {
        match self {
            Self::TimingClock => 0xF8,
            Self::UndefinedF9 => 0xF9,
            Self::Start => 0xFA,
            Self::Continue => 0xFB,
            Self::Stop => 0xFC,
            Self::UndefinedFd => 0xFD,
            Self::ActiveSensing => 0xFE,
            Self::SystemReset => 0xFF,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysExMessage {
    pub manufacturer: ManufacturerId,
    pub payload: Vec<u8>,
}

impl SysExMessage {
    pub fn new(manufacturer: ManufacturerId, payload: Vec<u8>) -> Result<Self, SysExFramerError> {
        validate_seven_bit_payload(&payload)?;
        Ok(Self {
            manufacturer,
            payload,
        })
    }

    pub fn wire_len(&self) -> usize {
        2 + self.manufacturer.encoded_len() + self.payload.len()
    }

    pub fn to_raw_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.wire_len());
        out.push(SYSEX_START);
        self.manufacturer.encode_into(&mut out);
        out.extend_from_slice(&self.payload);
        out.push(SYSEX_END);
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysExChunkKind {
    Single,
    Start,
    Continue,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysExChunk {
    pub sequence_index: usize,
    pub total_chunks: usize,
    pub kind: SysExChunkKind,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SysExChunkFramerConfig {
    pub max_chunk_bytes: usize,
    pub max_message_bytes: usize,
    pub timeout_ms: u64,
    pub inter_chunk_delay_us: u32,
}

impl Default for SysExChunkFramerConfig {
    fn default() -> Self {
        Self {
            max_chunk_bytes: DEFAULT_MAX_CHUNK_BYTES,
            max_message_bytes: DEFAULT_MAX_MESSAGE_BYTES,
            timeout_ms: DEFAULT_TIMEOUT_MS,
            inter_chunk_delay_us: DEFAULT_INTER_CHUNK_DELAY_US,
        }
    }
}

impl SysExChunkFramerConfig {
    pub fn validate(&self) -> Result<(), SysExFramerError> {
        if self.max_chunk_bytes < MIN_CHUNK_BYTES {
            return Err(SysExFramerError::InvalidChunkSize {
                chunk_bytes: self.max_chunk_bytes,
                min_bytes: MIN_CHUNK_BYTES,
            });
        }
        if self.max_message_bytes < MIN_MESSAGE_BYTES {
            return Err(SysExFramerError::InvalidMessageLimit {
                limit_bytes: self.max_message_bytes,
                min_bytes: MIN_MESSAGE_BYTES,
            });
        }
        if self.max_chunk_bytes > self.max_message_bytes {
            return Err(SysExFramerError::ChunkExceedsMessageLimit {
                chunk_bytes: self.max_chunk_bytes,
                limit_bytes: self.max_message_bytes,
            });
        }
        if self.timeout_ms == 0 {
            return Err(SysExFramerError::InvalidTimeoutMs {
                timeout_ms: self.timeout_ms,
            });
        }
        Ok(())
    }
}

pub fn frame_sysex_message(
    message: &SysExMessage,
    config: &SysExChunkFramerConfig,
) -> Result<Vec<SysExChunk>, SysExFramerError> {
    config.validate()?;
    match message.manufacturer {
        ManufacturerId::Standard(id) => {
            ManufacturerId::standard(id)?;
        }
        ManufacturerId::Extended(high, low) => {
            ManufacturerId::extended(high, low)?;
        }
    }
    validate_seven_bit_payload(&message.payload)?;
    let wire_bytes = message.wire_len();
    if wire_bytes > config.max_message_bytes {
        return Err(SysExFramerError::MessageExceedsLimit {
            wire_bytes,
            limit_bytes: config.max_message_bytes,
        });
    }
    let raw = message.to_raw_bytes();
    let slices: Vec<&[u8]> = raw.chunks(config.max_chunk_bytes).collect();
    let total_chunks = slices.len();
    let mut chunks = Vec::with_capacity(total_chunks);
    for (sequence_index, slice) in slices.into_iter().enumerate() {
        let kind = if total_chunks == 1 {
            SysExChunkKind::Single
        } else if sequence_index == 0 {
            SysExChunkKind::Start
        } else if sequence_index + 1 == total_chunks {
            SysExChunkKind::End
        } else {
            SysExChunkKind::Continue
        };
        chunks.push(SysExChunk {
            sequence_index,
            total_chunks,
            kind,
            bytes: slice.to_vec(),
        });
    }
    Ok(chunks)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReassemblerState {
    Idle,
    Receiving,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysExAbortReason {
    NestedStartOverwroteInProgress,
    InterruptedByStatusByte { status: u8 },
    BufferOverflow { limit_bytes: usize },
    Timeout { elapsed_ms: u64, limit_ms: u64 },
    MalformedFrame { reason: SysExFramerError },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysExEvent {
    Realtime(SystemRealtimeMessage),
    Completed(SysExMessage),
    Aborted(SysExAbortReason),
    IgnoredStrayByte(u8),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SysExTelemetry {
    pub completed_messages: u64,
    pub realtime_interleaved_during_sysex: u64,
    pub realtime_while_idle: u64,
    pub aborted_overflow: u64,
    pub aborted_timeout: u64,
    pub aborted_status_interrupt: u64,
    pub aborted_nested_start: u64,
    pub aborted_malformed: u64,
    pub ignored_stray_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct SysExReassembler {
    config: SysExChunkFramerConfig,
    state: ReassemblerState,
    buffer: Vec<u8>,
    started_at_ms: Option<u64>,
    last_byte_at_ms: Option<u64>,
    telemetry: SysExTelemetry,
}

impl SysExReassembler {
    pub fn new(config: SysExChunkFramerConfig) -> Result<Self, SysExFramerError> {
        config.validate()?;
        Ok(Self {
            config,
            state: ReassemblerState::Idle,
            buffer: Vec::new(),
            started_at_ms: None,
            last_byte_at_ms: None,
            telemetry: SysExTelemetry::default(),
        })
    }

    pub fn config(&self) -> SysExChunkFramerConfig {
        self.config
    }

    pub fn state(&self) -> ReassemblerState {
        self.state
    }

    pub fn buffered_len(&self) -> usize {
        self.buffer.len()
    }

    pub fn started_at_ms(&self) -> Option<u64> {
        self.started_at_ms
    }

    pub fn telemetry(&self) -> &SysExTelemetry {
        &self.telemetry
    }

    pub fn reset(&mut self) {
        self.state = ReassemblerState::Idle;
        self.buffer.clear();
        self.started_at_ms = None;
        self.last_byte_at_ms = None;
    }

    pub fn check_timeout(&mut self, now_ms: u64) -> Option<SysExEvent> {
        if self.state != ReassemblerState::Receiving {
            return None;
        }
        let Some(last_ts) = self.last_byte_at_ms else {
            return None;
        };
        let elapsed_ms = now_ms.saturating_sub(last_ts);
        if elapsed_ms >= self.config.timeout_ms {
            self.telemetry.aborted_timeout += 1;
            self.reset();
            return Some(SysExEvent::Aborted(SysExAbortReason::Timeout {
                elapsed_ms,
                limit_ms: self.config.timeout_ms,
            }));
        }
        None
    }

    pub fn feed_byte(&mut self, byte: u8, now_ms: u64) -> Vec<SysExEvent> {
        if let Some(rt) = SystemRealtimeMessage::from_byte(byte) {
            if self.state == ReassemblerState::Receiving {
                self.telemetry.realtime_interleaved_during_sysex += 1;
            } else {
                self.telemetry.realtime_while_idle += 1;
            }
            return vec![SysExEvent::Realtime(rt)];
        }

        let mut events = Vec::new();
        if let Some(timeout_event) = self.check_timeout(now_ms) {
            events.push(timeout_event);
        }

        if byte == SYSEX_START {
            if self.state == ReassemblerState::Receiving {
                self.telemetry.aborted_nested_start += 1;
                events.push(SysExEvent::Aborted(
                    SysExAbortReason::NestedStartOverwroteInProgress,
                ));
            }
            self.buffer.clear();
            self.buffer.push(SYSEX_START);
            self.state = ReassemblerState::Receiving;
            self.started_at_ms = Some(now_ms);
            self.last_byte_at_ms = Some(now_ms);
            return events;
        }

        if byte == SYSEX_END {
            if self.state != ReassemblerState::Receiving {
                self.telemetry.ignored_stray_bytes += 1;
                events.push(SysExEvent::IgnoredStrayByte(byte));
                return events;
            }
            if self.buffer.len() + 1 > self.config.max_message_bytes {
                self.telemetry.aborted_overflow += 1;
                self.reset();
                events.push(SysExEvent::Aborted(SysExAbortReason::BufferOverflow {
                    limit_bytes: self.config.max_message_bytes,
                }));
                return events;
            }
            let body = if self.buffer.len() > 1 {
                &self.buffer[1..]
            } else {
                &[]
            };
            match ManufacturerId::parse(body) {
                Ok((manufacturer, consumed)) => {
                    let payload = body[consumed..].to_vec();
                    let msg = SysExMessage {
                        manufacturer,
                        payload,
                    };
                    self.telemetry.completed_messages += 1;
                    self.reset();
                    events.push(SysExEvent::Completed(msg));
                }
                Err(reason) => {
                    self.telemetry.aborted_malformed += 1;
                    self.reset();
                    events.push(SysExEvent::Aborted(SysExAbortReason::MalformedFrame {
                        reason,
                    }));
                }
            }
            return events;
        }

        if is_valid_data_byte(byte) {
            if self.state != ReassemblerState::Receiving {
                self.telemetry.ignored_stray_bytes += 1;
                events.push(SysExEvent::IgnoredStrayByte(byte));
                return events;
            }
            if self.buffer.len() + 2 > self.config.max_message_bytes {
                self.telemetry.aborted_overflow += 1;
                self.reset();
                events.push(SysExEvent::Aborted(SysExAbortReason::BufferOverflow {
                    limit_bytes: self.config.max_message_bytes,
                }));
                return events;
            }
            self.buffer.push(byte);
            self.last_byte_at_ms = Some(now_ms);
            return events;
        }

        if self.state == ReassemblerState::Receiving {
            self.telemetry.aborted_status_interrupt += 1;
            self.reset();
            events.push(SysExEvent::Aborted(
                SysExAbortReason::InterruptedByStatusByte { status: byte },
            ));
        } else {
            self.telemetry.ignored_stray_bytes += 1;
            events.push(SysExEvent::IgnoredStrayByte(byte));
        }
        events
    }

    pub fn feed_slice(&mut self, bytes: &[u8], now_ms: u64) -> Vec<SysExEvent> {
        let mut events = Vec::new();
        for &byte in bytes {
            events.extend(self.feed_byte(byte, now_ms));
        }
        events
    }

    pub fn feed_chunk(&mut self, chunk: &SysExChunk, now_ms: u64) -> Vec<SysExEvent> {
        self.feed_slice(&chunk.bytes, now_ms)
    }
}

#[cfg(test)]
mod tests;
