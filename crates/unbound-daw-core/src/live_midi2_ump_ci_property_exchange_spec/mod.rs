use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_MUID_VALUE: u32 = 0x0FFF_FFFF;
const BROADCAST_MUID_VALUE: u32 = 0x0FFF_FFFF;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Midi2SpecError {
    EmptyUmpPacket,
    WordCountMismatch {
        expected: usize,
        actual: usize,
    },
    UnsupportedMessageType {
        raw_type: u8,
    },
    FieldOutOfRange {
        field: &'static str,
        value: u32,
        max: u32,
    },
    InvalidMuid {
        raw: u32,
    },
    MuidConflict {
        muid: u32,
    },
    UnknownPeer {
        muid: u32,
    },
    InvalidStateTransition {
        from: &'static str,
        event: &'static str,
    },
    InvalidChunkRange {
        chunk_index: u16,
        total_chunks: u16,
    },
    DuplicateChunk {
        request_id: u8,
        chunk_index: u16,
    },
    OutOfOrderChunk {
        request_id: u8,
        expected: u16,
        actual: u16,
    },
    MismatchedTotalChunks {
        request_id: u8,
        expected: u16,
        actual: u16,
    },
    ChunkTimedOut {
        request_id: u8,
        elapsed_ms: u64,
        timeout_ms: u64,
    },
    HeaderValidationFailed {
        reason: String,
    },
    PayloadTooLarge {
        size: usize,
        max: usize,
    },
    ProfileNotRegistered {
        profile: [u8; 5],
    },
}

impl fmt::Display for Midi2SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyUmpPacket => write!(f, "UMP 数据包为空，无法解析报文头"),
            Self::WordCountMismatch { expected, actual } => {
                write!(
                    f,
                    "UMP 报文长度不匹配：期望 {expected} 个 32 位字，实际收到 {actual} 个"
                )
            }
            Self::UnsupportedMessageType { raw_type } => {
                write!(f, "不支持的 UMP 消息类型：0x{raw_type:X}")
            }
            Self::FieldOutOfRange { field, value, max } => {
                write!(
                    f,
                    "字段 {field} 超出合法范围：当前值 {value}，最大允许 {max}"
                )
            }
            Self::InvalidMuid { raw } => {
                write!(
                    f,
                    "非法 MUID 值：0x{raw:08X}（须不超过 28 位上限 0x0FFFFFFF）"
                )
            }
            Self::MuidConflict { muid } => {
                write!(f, "检测到 MUID 冲突：远端与本地均使用了 0x{muid:07X}")
            }
            Self::UnknownPeer { muid } => {
                write!(f, "未发现对应对端设备：MUID 0x{muid:07X}")
            }
            Self::InvalidStateTransition { from, event } => {
                write!(
                    f,
                    "MIDI-CI 会话状态转移非法：当前状态 {from} 无法处理事件 {event}"
                )
            }
            Self::InvalidChunkRange {
                chunk_index,
                total_chunks,
            } => {
                write!(
                    f,
                    "属性交换分片序号非法：chunk_index={chunk_index}, total_chunks={total_chunks}"
                )
            }
            Self::DuplicateChunk {
                request_id,
                chunk_index,
            } => {
                write!(
                    f,
                    "收到重复属性交换分片：request_id={request_id}, chunk_index={chunk_index}"
                )
            }
            Self::OutOfOrderChunk {
                request_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "检测到乱序属性交换分片：request_id={request_id}，期望序号 {expected}，实际收到 {actual}"
                )
            }
            Self::MismatchedTotalChunks {
                request_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "属性交换分片总数不一致：request_id={request_id}，期望 {expected}，实际收到 {actual}"
                )
            }
            Self::ChunkTimedOut {
                request_id,
                elapsed_ms,
                timeout_ms,
            } => {
                write!(
                    f,
                    "属性交换分片重组超时：request_id={request_id}，已等待 {elapsed_ms} 毫秒，超时阈值 {timeout_ms} 毫秒"
                )
            }
            Self::HeaderValidationFailed { reason } => {
                write!(f, "属性交换 Header 校验失败：{reason}")
            }
            Self::PayloadTooLarge { size, max } => {
                write!(
                    f,
                    "属性交换 Body 超过限制：当前 {size} 字节，上限 {max} 字节"
                )
            }
            Self::ProfileNotRegistered { profile } => {
                write!(f, "目标 Profile 未注册：{:02X?}", profile)
            }
        }
    }
}

impl std::error::Error for Midi2SpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UmpMessageType {
    Utility,
    System,
    Midi1ChannelVoice,
    Data64,
    Midi2ChannelVoice,
    Data128,
    FlexData,
    Stream,
    Unknown(u8),
}

impl UmpMessageType {
    pub fn from_nibble(nibble: u8) -> Self {
        match nibble & 0x0F {
            0x0 => Self::Utility,
            0x1 => Self::System,
            0x2 => Self::Midi1ChannelVoice,
            0x3 => Self::Data64,
            0x4 => Self::Midi2ChannelVoice,
            0x5 => Self::Data128,
            0xD => Self::FlexData,
            0xF => Self::Stream,
            other => Self::Unknown(other),
        }
    }

    pub fn to_nibble(self) -> u8 {
        match self {
            Self::Utility => 0x0,
            Self::System => 0x1,
            Self::Midi1ChannelVoice => 0x2,
            Self::Data64 => 0x3,
            Self::Midi2ChannelVoice => 0x4,
            Self::Data128 => 0x5,
            Self::FlexData => 0xD,
            Self::Stream => 0xF,
            Self::Unknown(raw) => raw & 0x0F,
        }
    }

    pub fn expected_word_count(self) -> usize {
        match self.to_nibble() {
            0x0 | 0x1 | 0x2 | 0x6 | 0x7 => 1,
            0x3 | 0x4 | 0x8 | 0x9 | 0xA => 2,
            0xB | 0xC => 3,
            _ => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UmpHeader {
    pub message_type: UmpMessageType,
    pub group: u8,
    pub status: u8,
    pub channel: u8,
}

impl UmpHeader {
    pub fn new(
        message_type: UmpMessageType,
        group: u8,
        status: u8,
        channel: u8,
    ) -> Result<Self, Midi2SpecError> {
        if group > 0x0F {
            return Err(Midi2SpecError::FieldOutOfRange {
                field: "group",
                value: u32::from(group),
                max: 0x0F,
            });
        }
        if status > 0x0F {
            return Err(Midi2SpecError::FieldOutOfRange {
                field: "status",
                value: u32::from(status),
                max: 0x0F,
            });
        }
        if channel > 0x0F {
            return Err(Midi2SpecError::FieldOutOfRange {
                field: "channel",
                value: u32::from(channel),
                max: 0x0F,
            });
        }
        Ok(Self {
            message_type,
            group,
            status,
            channel,
        })
    }

    pub fn encode_word0(self, data_byte1: u8, data_byte2: u8) -> u32 {
        let mt = u32::from(self.message_type.to_nibble()) << 28;
        let grp = u32::from(self.group & 0x0F) << 24;
        let st = u32::from(((self.status & 0x0F) << 4) | (self.channel & 0x0F)) << 16;
        let b1 = u32::from(data_byte1) << 8;
        let b2 = u32::from(data_byte2);
        mt | grp | st | b1 | b2
    }

    pub fn decode_word0(word0: u32) -> (Self, u8, u8) {
        let message_type = UmpMessageType::from_nibble(((word0 >> 28) & 0x0F) as u8);
        let group = ((word0 >> 24) & 0x0F) as u8;
        let status_byte = ((word0 >> 16) & 0xFF) as u8;
        let status = (status_byte >> 4) & 0x0F;
        let channel = status_byte & 0x0F;
        let data_byte1 = ((word0 >> 8) & 0xFF) as u8;
        let data_byte2 = (word0 & 0xFF) as u8;
        (
            Self {
                message_type,
                group,
                status,
                channel,
            },
            data_byte1,
            data_byte2,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UmpPacket {
    Word32([u32; 1]),
    Word64([u32; 2]),
    Word96([u32; 3]),
    Word128([u32; 4]),
}

impl UmpPacket {
    pub fn word_count(&self) -> usize {
        match self {
            Self::Word32(_) => 1,
            Self::Word64(_) => 2,
            Self::Word96(_) => 3,
            Self::Word128(_) => 4,
        }
    }

    pub fn header(&self) -> UmpHeader {
        let w0 = match self {
            Self::Word32(w) => w[0],
            Self::Word64(w) => w[0],
            Self::Word96(w) => w[0],
            Self::Word128(w) => w[0],
        };
        UmpHeader::decode_word0(w0).0
    }

    pub fn encode_words(&self) -> Vec<u32> {
        match self {
            Self::Word32(w) => w.to_vec(),
            Self::Word64(w) => w.to_vec(),
            Self::Word96(w) => w.to_vec(),
            Self::Word128(w) => w.to_vec(),
        }
    }

    pub fn decode_words(words: &[u32]) -> Result<Self, Midi2SpecError> {
        let first = words
            .first()
            .copied()
            .ok_or(Midi2SpecError::EmptyUmpPacket)?;
        let mt = UmpMessageType::from_nibble(((first >> 28) & 0x0F) as u8);
        let expected = mt.expected_word_count();
        if words.len() != expected {
            return Err(Midi2SpecError::WordCountMismatch {
                expected,
                actual: words.len(),
            });
        }
        match expected {
            1 => Ok(Self::Word32([words[0]])),
            2 => Ok(Self::Word64([words[0], words[1]])),
            3 => Ok(Self::Word96([words[0], words[1], words[2]])),
            4 => Ok(Self::Word128([words[0], words[1], words[2], words[3]])),
            _ => Err(Midi2SpecError::UnsupportedMessageType {
                raw_type: mt.to_nibble(),
            }),
        }
    }
}

pub fn scale_7bit_to_16bit(value: u8) -> u16 {
    let v = u16::from(value.min(0x7F));
    if v <= 0x40 {
        v << 9
    } else {
        (v << 9) | ((v - 0x40) << 3) | ((v - 0x40) >> 3)
    }
}

pub fn scale_7bit_to_32bit(value: u8) -> u32 {
    let v = u32::from(value.min(0x7F));
    if v == 0 {
        return 0;
    }
    if v == 0x7F {
        return u32::MAX;
    }
    let scale = v << 25;
    scale | ((v & 0x7F) << 18) | ((v & 0x7F) << 11) | ((v & 0x7F) << 4) | (v >> 3)
}

pub fn scale_14bit_to_32bit(value: u16) -> u32 {
    let v = u32::from(value.min(0x3FFF));
    if v == 0 {
        return 0;
    }
    if v == 0x3FFF {
        return u32::MAX;
    }
    (v << 18) | (v << 4) | (v >> 10)
}

pub fn scale_32bit_to_7bit(value: u32) -> u8 {
    (value >> 25) as u8
}

pub fn scale_16bit_to_7bit(value: u16) -> u8 {
    (value >> 9) as u8
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Midi2ChannelVoiceMessage {
    NoteOff {
        group: u8,
        channel: u8,
        note: u8,
        velocity: u16,
        attribute_type: u8,
        attribute_data: u16,
    },
    NoteOn {
        group: u8,
        channel: u8,
        note: u8,
        velocity: u16,
        attribute_type: u8,
        attribute_data: u16,
    },
    PolyPressure {
        group: u8,
        channel: u8,
        note: u8,
        value: u32,
    },
    ControlChange {
        group: u8,
        channel: u8,
        index: u8,
        value: u32,
    },
    ProgramChange {
        group: u8,
        channel: u8,
        program: u8,
        bank_valid: bool,
        bank_msb: u8,
        bank_lsb: u8,
    },
    ChannelPressure {
        group: u8,
        channel: u8,
        value: u32,
    },
    PitchBend {
        group: u8,
        channel: u8,
        value: u32,
    },
    PerNotePitchBend {
        group: u8,
        channel: u8,
        note: u8,
        value: u32,
    },
}

fn check_7bit(field: &'static str, value: u8) -> Result<(), Midi2SpecError> {
    if value > 0x7F {
        return Err(Midi2SpecError::FieldOutOfRange {
            field,
            value: u32::from(value),
            max: 0x7F,
        });
    }
    Ok(())
}

impl Midi2ChannelVoiceMessage {
    pub fn encode(&self) -> Result<UmpPacket, Midi2SpecError> {
        match *self {
            Self::NoteOff {
                group,
                channel,
                note,
                velocity,
                attribute_type,
                attribute_data,
            } => {
                check_7bit("note", note)?;
                let hdr = UmpHeader::new(UmpMessageType::Midi2ChannelVoice, group, 0x8, channel)?;
                let w0 = hdr.encode_word0(note, attribute_type);
                let w1 = (u32::from(velocity) << 16) | u32::from(attribute_data);
                Ok(UmpPacket::Word64([w0, w1]))
            }
            Self::NoteOn {
                group,
                channel,
                note,
                velocity,
                attribute_type,
                attribute_data,
            } => {
                check_7bit("note", note)?;
                let hdr = UmpHeader::new(UmpMessageType::Midi2ChannelVoice, group, 0x9, channel)?;
                let w0 = hdr.encode_word0(note, attribute_type);
                let w1 = (u32::from(velocity) << 16) | u32::from(attribute_data);
                Ok(UmpPacket::Word64([w0, w1]))
            }
            Self::PolyPressure {
                group,
                channel,
                note,
                value,
            } => {
                check_7bit("note", note)?;
                let hdr = UmpHeader::new(UmpMessageType::Midi2ChannelVoice, group, 0xA, channel)?;
                let w0 = hdr.encode_word0(note, 0);
                Ok(UmpPacket::Word64([w0, value]))
            }
            Self::ControlChange {
                group,
                channel,
                index,
                value,
            } => {
                check_7bit("controller_index", index)?;
                let hdr = UmpHeader::new(UmpMessageType::Midi2ChannelVoice, group, 0xB, channel)?;
                let w0 = hdr.encode_word0(index, 0);
                Ok(UmpPacket::Word64([w0, value]))
            }
            Self::ProgramChange {
                group,
                channel,
                program,
                bank_valid,
                bank_msb,
                bank_lsb,
            } => {
                check_7bit("program", program)?;
                check_7bit("bank_msb", bank_msb)?;
                check_7bit("bank_lsb", bank_lsb)?;
                let hdr = UmpHeader::new(UmpMessageType::Midi2ChannelVoice, group, 0xC, channel)?;
                let option_flags = u8::from(bank_valid);
                let w0 = hdr.encode_word0(0, option_flags);
                let w1 =
                    (u32::from(program) << 24) | (u32::from(bank_msb) << 8) | u32::from(bank_lsb);
                Ok(UmpPacket::Word64([w0, w1]))
            }
            Self::ChannelPressure {
                group,
                channel,
                value,
            } => {
                let hdr = UmpHeader::new(UmpMessageType::Midi2ChannelVoice, group, 0xD, channel)?;
                let w0 = hdr.encode_word0(0, 0);
                Ok(UmpPacket::Word64([w0, value]))
            }
            Self::PitchBend {
                group,
                channel,
                value,
            } => {
                let hdr = UmpHeader::new(UmpMessageType::Midi2ChannelVoice, group, 0xE, channel)?;
                let w0 = hdr.encode_word0(0, 0);
                Ok(UmpPacket::Word64([w0, value]))
            }
            Self::PerNotePitchBend {
                group,
                channel,
                note,
                value,
            } => {
                check_7bit("note", note)?;
                let hdr = UmpHeader::new(UmpMessageType::Midi2ChannelVoice, group, 0x6, channel)?;
                let w0 = hdr.encode_word0(note, 0);
                Ok(UmpPacket::Word64([w0, value]))
            }
        }
    }

    pub fn decode(packet: &UmpPacket) -> Result<Self, Midi2SpecError> {
        let words = match *packet {
            UmpPacket::Word64(w) => w,
            _ => {
                return Err(Midi2SpecError::WordCountMismatch {
                    expected: 2,
                    actual: packet.word_count(),
                });
            }
        };
        let (hdr, b1, b2) = UmpHeader::decode_word0(words[0]);
        if hdr.message_type != UmpMessageType::Midi2ChannelVoice {
            return Err(Midi2SpecError::UnsupportedMessageType {
                raw_type: hdr.message_type.to_nibble(),
            });
        }
        match hdr.status {
            0x8 => Ok(Self::NoteOff {
                group: hdr.group,
                channel: hdr.channel,
                note: b1,
                velocity: (words[1] >> 16) as u16,
                attribute_type: b2,
                attribute_data: (words[1] & 0xFFFF) as u16,
            }),
            0x9 => Ok(Self::NoteOn {
                group: hdr.group,
                channel: hdr.channel,
                note: b1,
                velocity: (words[1] >> 16) as u16,
                attribute_type: b2,
                attribute_data: (words[1] & 0xFFFF) as u16,
            }),
            0xA => Ok(Self::PolyPressure {
                group: hdr.group,
                channel: hdr.channel,
                note: b1,
                value: words[1],
            }),
            0xB => Ok(Self::ControlChange {
                group: hdr.group,
                channel: hdr.channel,
                index: b1,
                value: words[1],
            }),
            0xC => Ok(Self::ProgramChange {
                group: hdr.group,
                channel: hdr.channel,
                program: ((words[1] >> 24) & 0x7F) as u8,
                bank_valid: (b2 & 0x01) != 0,
                bank_msb: ((words[1] >> 8) & 0x7F) as u8,
                bank_lsb: (words[1] & 0x7F) as u8,
            }),
            0xD => Ok(Self::ChannelPressure {
                group: hdr.group,
                channel: hdr.channel,
                value: words[1],
            }),
            0xE => Ok(Self::PitchBend {
                group: hdr.group,
                channel: hdr.channel,
                value: words[1],
            }),
            0x6 => Ok(Self::PerNotePitchBend {
                group: hdr.group,
                channel: hdr.channel,
                note: b1,
                value: words[1],
            }),
            other => Err(Midi2SpecError::UnsupportedMessageType { raw_type: other }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Muid(u32);

impl Muid {
    pub fn new(raw: u32) -> Result<Self, Midi2SpecError> {
        if raw > MAX_MUID_VALUE {
            return Err(Midi2SpecError::InvalidMuid { raw });
        }
        Ok(Self(raw))
    }

    pub fn broadcast() -> Self {
        Self(BROADCAST_MUID_VALUE)
    }

    pub fn value(self) -> u32 {
        self.0
    }

    pub fn is_broadcast(self) -> bool {
        self.0 == BROADCAST_MUID_VALUE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProfileId(pub [u8; 5]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileState {
    Disabled,
    Enabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CiSubId2 {
    ProfileInquiry,
    ProfileInquiryReply,
    SetProfileOn,
    SetProfileOff,
    ProfileEnabledReport,
    ProfileDisabledReport,
    PeCapabilities,
    PeCapabilitiesReply,
    PeGetData,
    PeGetDataReply,
    PeSetData,
    PeSetDataReply,
    PeSubscribe,
    PeSubscribeReply,
    PeNotify,
    Discovery,
    DiscoveryReply,
    EndpointInfo,
    EndpointInfoReply,
    InvalidateMuid,
    Nak,
    Unknown(u8),
}

impl CiSubId2 {
    pub fn from_byte(byte: u8) -> Self {
        match byte {
            0x20 => Self::ProfileInquiry,
            0x21 => Self::ProfileInquiryReply,
            0x22 => Self::SetProfileOn,
            0x23 => Self::SetProfileOff,
            0x24 => Self::ProfileEnabledReport,
            0x25 => Self::ProfileDisabledReport,
            0x30 => Self::PeCapabilities,
            0x31 => Self::PeCapabilitiesReply,
            0x34 => Self::PeGetData,
            0x35 => Self::PeGetDataReply,
            0x36 => Self::PeSetData,
            0x37 => Self::PeSetDataReply,
            0x38 => Self::PeSubscribe,
            0x39 => Self::PeSubscribeReply,
            0x3F => Self::PeNotify,
            0x70 => Self::Discovery,
            0x71 => Self::DiscoveryReply,
            0x72 => Self::EndpointInfo,
            0x73 => Self::EndpointInfoReply,
            0x7E => Self::InvalidateMuid,
            0x7F => Self::Nak,
            other => Self::Unknown(other),
        }
    }

    pub fn to_byte(self) -> u8 {
        match self {
            Self::ProfileInquiry => 0x20,
            Self::ProfileInquiryReply => 0x21,
            Self::SetProfileOn => 0x22,
            Self::SetProfileOff => 0x23,
            Self::ProfileEnabledReport => 0x24,
            Self::ProfileDisabledReport => 0x25,
            Self::PeCapabilities => 0x30,
            Self::PeCapabilitiesReply => 0x31,
            Self::PeGetData => 0x34,
            Self::PeGetDataReply => 0x35,
            Self::PeSetData => 0x36,
            Self::PeSetDataReply => 0x37,
            Self::PeSubscribe => 0x38,
            Self::PeSubscribeReply => 0x39,
            Self::PeNotify => 0x3F,
            Self::Discovery => 0x70,
            Self::DiscoveryReply => 0x71,
            Self::EndpointInfo => 0x72,
            Self::EndpointInfoReply => 0x73,
            Self::InvalidateMuid => 0x7E,
            Self::Nak => 0x7F,
            Self::Unknown(b) => b,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceIdentity {
    pub manufacturer_id: [u8; 3],
    pub device_family: u16,
    pub device_model: u16,
    pub software_revision: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CiCapabilities {
    pub supports_profile_configuration: bool,
    pub supports_property_exchange: bool,
    pub supports_process_inquiry: bool,
    pub max_sysex_size: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CiSessionState {
    Idle,
    Discovering,
    Discovered,
    CapabilitiesNegotiated,
    ProfileConfigured,
    Active,
    Invalidated,
}

impl CiSessionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Discovering => "发现中",
            Self::Discovered => "已发现",
            Self::CapabilitiesNegotiated => "能力已协商",
            Self::ProfileConfigured => "Profile 已配置",
            Self::Active => "就绪激活",
            Self::Invalidated => "已失效",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CiPeerRecord {
    pub muid: Muid,
    pub identity: DeviceIdentity,
    pub capabilities: CiCapabilities,
    pub state: CiSessionState,
    pub last_seen_ms: u64,
    pub profiles: BTreeMap<ProfileId, ProfileState>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MuidConflictEvent {
    pub muid: Muid,
    pub timestamp_ms: u64,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticCode {
    MuidConflict,
    OutOfOrderChunk,
    DuplicateChunk,
    ChunkTimeout,
    HeaderValidationFailed,
    TotalChunksMismatch,
    UnknownPeer,
    InvalidStateTransition,
    PayloadTooLarge,
    ProfileChanged,
    PeerDiscovered,
    PeerInvalidated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub code: DiagnosticCode,
    pub severity: DiagnosticSeverity,
    pub timestamp_ms: u64,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PeCommand {
    Get,
    GetReply,
    Set,
    SetReply,
    Subscribe,
    SubscribeReply,
    Notify,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeChunk {
    pub request_id: u8,
    pub command: PeCommand,
    pub source_muid: Muid,
    pub destination_muid: Muid,
    pub total_chunks: u16,
    pub chunk_index: u16,
    pub header_json: Vec<u8>,
    pub body_bytes: Vec<u8>,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeAssembledMessage {
    pub request_id: u8,
    pub command: PeCommand,
    pub source_muid: Muid,
    pub destination_muid: Muid,
    pub header_text: String,
    pub body_bytes: Vec<u8>,
    pub total_chunks: u16,
    pub completed_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeTimeoutEvent {
    pub source_muid: Muid,
    pub request_id: u8,
    pub received_chunks: usize,
    pub total_chunks: u16,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PeTransferState {
    command: PeCommand,
    destination_muid: Muid,
    total_chunks: u16,
    expected_next_index: u16,
    header_text: String,
    started_at_ms: u64,
    last_chunk_at_ms: u64,
    chunks: BTreeMap<u16, Vec<u8>>,
}

pub fn validate_pe_header_json(raw: &[u8]) -> Result<String, Midi2SpecError> {
    let text = std::str::from_utf8(raw).map_err(|_| Midi2SpecError::HeaderValidationFailed {
        reason: "Header 不是合法 UTF-8 文本".to_string(),
    })?;
    let trimmed = text.trim();
    if !trimmed.starts_with('{') || !trimmed.ends_with('}') {
        return Err(Midi2SpecError::HeaderValidationFailed {
            reason: "Header 必须为 JSON 对象（以 { 开头并以 } 结尾）".to_string(),
        });
    }
    let mut brace_depth: i32 = 0;
    let mut in_string = false;
    let mut escaped = false;
    for ch in trimmed.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' => brace_depth += 1,
            '}' => {
                brace_depth -= 1;
                if brace_depth < 0 {
                    return Err(Midi2SpecError::HeaderValidationFailed {
                        reason: "Header JSON 花括号不匹配".to_string(),
                    });
                }
            }
            _ => {}
        }
    }
    if in_string {
        return Err(Midi2SpecError::HeaderValidationFailed {
            reason: "Header JSON 存在未闭合字符串".to_string(),
        });
    }
    if brace_depth != 0 {
        return Err(Midi2SpecError::HeaderValidationFailed {
            reason: "Header JSON 花括号未闭合".to_string(),
        });
    }
    Ok(trimmed.to_string())
}

pub fn split_pe_into_chunks(
    request_id: u8,
    command: PeCommand,
    source_muid: Muid,
    destination_muid: Muid,
    header_json: &[u8],
    body_bytes: &[u8],
    max_body_per_chunk: usize,
    timestamp_ms: u64,
) -> Result<Vec<PeChunk>, Midi2SpecError> {
    if max_body_per_chunk == 0 {
        return Err(Midi2SpecError::FieldOutOfRange {
            field: "max_body_per_chunk",
            value: 0,
            max: u32::MAX,
        });
    }
    validate_pe_header_json(header_json)?;
    if body_bytes.is_empty() {
        return Ok(vec![PeChunk {
            request_id,
            command,
            source_muid,
            destination_muid,
            total_chunks: 1,
            chunk_index: 1,
            header_json: header_json.to_vec(),
            body_bytes: Vec::new(),
            timestamp_ms,
        }]);
    }
    let count = body_bytes.len().div_ceil(max_body_per_chunk);
    let total_chunks = u16::try_from(count).map_err(|_| Midi2SpecError::PayloadTooLarge {
        size: body_bytes.len(),
        max: max_body_per_chunk.saturating_mul(usize::from(u16::MAX)),
    })?;
    let mut out = Vec::with_capacity(count);
    for (idx, slice) in body_bytes.chunks(max_body_per_chunk).enumerate() {
        let chunk_index = u16::try_from(idx + 1).map_err(|_| Midi2SpecError::PayloadTooLarge {
            size: body_bytes.len(),
            max: max_body_per_chunk.saturating_mul(usize::from(u16::MAX)),
        })?;
        out.push(PeChunk {
            request_id,
            command,
            source_muid,
            destination_muid,
            total_chunks,
            chunk_index,
            header_json: if idx == 0 {
                header_json.to_vec()
            } else {
                Vec::new()
            },
            body_bytes: slice.to_vec(),
            timestamp_ms,
        });
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct PeReassembler {
    timeout_ms: u64,
    max_body_bytes: usize,
    strict_order: bool,
    active: BTreeMap<(Muid, u8), PeTransferState>,
    completed_count: usize,
    out_of_order_count: usize,
    timeout_count: usize,
}

impl PeReassembler {
    pub fn new(timeout_ms: u64, max_body_bytes: usize, strict_order: bool) -> Self {
        Self {
            timeout_ms,
            max_body_bytes,
            strict_order,
            active: BTreeMap::new(),
            completed_count: 0,
            out_of_order_count: 0,
            timeout_count: 0,
        }
    }

    pub fn in_flight_count(&self) -> usize {
        self.active.len()
    }

    pub fn completed_count(&self) -> usize {
        self.completed_count
    }

    pub fn out_of_order_count(&self) -> usize {
        self.out_of_order_count
    }

    pub fn timeout_count(&self) -> usize {
        self.timeout_count
    }

    pub fn ingest(&mut self, chunk: PeChunk) -> Result<Option<PeAssembledMessage>, Midi2SpecError> {
        if chunk.total_chunks == 0
            || chunk.chunk_index == 0
            || chunk.chunk_index > chunk.total_chunks
        {
            return Err(Midi2SpecError::InvalidChunkRange {
                chunk_index: chunk.chunk_index,
                total_chunks: chunk.total_chunks,
            });
        }
        let key = (chunk.source_muid, chunk.request_id);
        if let Some(existing) = self.active.get(&key) {
            let elapsed = chunk.timestamp_ms.saturating_sub(existing.last_chunk_at_ms);
            if elapsed > self.timeout_ms {
                self.active.remove(&key);
                self.timeout_count += 1;
                return Err(Midi2SpecError::ChunkTimedOut {
                    request_id: chunk.request_id,
                    elapsed_ms: elapsed,
                    timeout_ms: self.timeout_ms,
                });
            }
            if existing.total_chunks != chunk.total_chunks {
                return Err(Midi2SpecError::MismatchedTotalChunks {
                    request_id: chunk.request_id,
                    expected: existing.total_chunks,
                    actual: chunk.total_chunks,
                });
            }
            if existing.chunks.contains_key(&chunk.chunk_index) {
                return Err(Midi2SpecError::DuplicateChunk {
                    request_id: chunk.request_id,
                    chunk_index: chunk.chunk_index,
                });
            }
            if chunk.chunk_index != existing.expected_next_index {
                self.out_of_order_count += 1;
                if self.strict_order {
                    return Err(Midi2SpecError::OutOfOrderChunk {
                        request_id: chunk.request_id,
                        expected: existing.expected_next_index,
                        actual: chunk.chunk_index,
                    });
                }
            }
            let current_size: usize = existing.chunks.values().map(Vec::len).sum();
            let next_size = current_size.saturating_add(chunk.body_bytes.len());
            if next_size > self.max_body_bytes {
                return Err(Midi2SpecError::PayloadTooLarge {
                    size: next_size,
                    max: self.max_body_bytes,
                });
            }
        } else {
            if chunk.chunk_index != 1 {
                self.out_of_order_count += 1;
                if self.strict_order {
                    return Err(Midi2SpecError::OutOfOrderChunk {
                        request_id: chunk.request_id,
                        expected: 1,
                        actual: chunk.chunk_index,
                    });
                }
            }
            if chunk.body_bytes.len() > self.max_body_bytes {
                return Err(Midi2SpecError::PayloadTooLarge {
                    size: chunk.body_bytes.len(),
                    max: self.max_body_bytes,
                });
            }
            let validated_header = if !chunk.header_json.is_empty() {
                validate_pe_header_json(&chunk.header_json)?
            } else {
                return Err(Midi2SpecError::HeaderValidationFailed {
                    reason: "首片缺少必需的 JSON Header".to_string(),
                });
            };
            self.active.insert(
                key,
                PeTransferState {
                    command: chunk.command,
                    destination_muid: chunk.destination_muid,
                    total_chunks: chunk.total_chunks,
                    expected_next_index: 1,
                    header_text: validated_header,
                    started_at_ms: chunk.timestamp_ms,
                    last_chunk_at_ms: chunk.timestamp_ms,
                    chunks: BTreeMap::new(),
                },
            );
        }

        let state = match self.active.get_mut(&key) {
            Some(s) => s,
            None => {
                return Err(Midi2SpecError::HeaderValidationFailed {
                    reason: "内部重组状态丢失".to_string(),
                });
            }
        };
        if state.header_text.is_empty() && !chunk.header_json.is_empty() {
            state.header_text = validate_pe_header_json(&chunk.header_json)?;
        }
        if chunk.timestamp_ms >= state.last_chunk_at_ms {
            state.last_chunk_at_ms = chunk.timestamp_ms;
        }
        state.chunks.insert(chunk.chunk_index, chunk.body_bytes);
        while state.chunks.contains_key(&state.expected_next_index) {
            state.expected_next_index += 1;
        }

        if state.chunks.len() == usize::from(state.total_chunks) {
            let finished = self.active.remove(&key);
            if let Some(done) = finished {
                let mut merged = Vec::new();
                for (_idx, part) in done.chunks {
                    merged.extend_from_slice(&part);
                }
                self.completed_count += 1;
                return Ok(Some(PeAssembledMessage {
                    request_id: chunk.request_id,
                    command: done.command,
                    source_muid: chunk.source_muid,
                    destination_muid: done.destination_muid,
                    header_text: done.header_text,
                    body_bytes: merged,
                    total_chunks: done.total_chunks,
                    completed_at_ms: done.last_chunk_at_ms.max(done.started_at_ms),
                }));
            }
        }
        Ok(None)
    }

    pub fn sweep_timeouts(&mut self, now_ms: u64) -> Vec<PeTimeoutEvent> {
        let mut expired_keys = Vec::new();
        let mut events = Vec::new();
        for (key, state) in &self.active {
            let elapsed = now_ms.saturating_sub(state.last_chunk_at_ms);
            if elapsed > self.timeout_ms {
                expired_keys.push(*key);
                events.push(PeTimeoutEvent {
                    source_muid: key.0,
                    request_id: key.1,
                    received_chunks: state.chunks.len(),
                    total_chunks: state.total_chunks,
                    elapsed_ms: elapsed,
                });
            }
        }
        for key in expired_keys {
            self.active.remove(&key);
            self.timeout_count += 1;
        }
        events
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeterministicSnapshot {
    pub local_muid: Muid,
    pub peer_count: usize,
    pub active_peer_muids: Vec<Muid>,
    pub enabled_profiles: BTreeMap<Muid, Vec<ProfileId>>,
    pub in_flight_pe_count: usize,
    pub completed_pe_count: usize,
    pub conflict_count: usize,
    pub out_of_order_count: usize,
    pub timeout_count: usize,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticReport {
    pub snapshot: DeterministicSnapshot,
    pub entries: Vec<DiagnosticEntry>,
}

impl DiagnosticReport {
    pub fn has_errors(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.severity == DiagnosticSeverity::Error)
    }

    pub fn summary_text(&self) -> String {
        format!(
            "本地 MUID=0x{:07X}，对端数={}，进行中分片={}，已完成属性交换={}，MUID 冲突={}，乱序分片={}，超时={}，诊断条目={}，校验和=0x{:016X}",
            self.snapshot.local_muid.value(),
            self.snapshot.peer_count,
            self.snapshot.in_flight_pe_count,
            self.snapshot.completed_pe_count,
            self.snapshot.conflict_count,
            self.snapshot.out_of_order_count,
            self.snapshot.timeout_count,
            self.entries.len(),
            self.snapshot.checksum
        )
    }
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *hash ^= u64::from(*b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

#[derive(Debug, Clone)]
pub struct CiEngine {
    local_muid: Muid,
    local_identity: DeviceIdentity,
    local_capabilities: CiCapabilities,
    session_state: CiSessionState,
    peers: BTreeMap<Muid, CiPeerRecord>,
    local_profiles: BTreeSet<ProfileId>,
    conflicts: Vec<MuidConflictEvent>,
    diagnostics: Vec<DiagnosticEntry>,
    reassembler: PeReassembler,
}

impl CiEngine {
    pub fn new(
        local_muid: Muid,
        local_identity: DeviceIdentity,
        local_capabilities: CiCapabilities,
        pe_timeout_ms: u64,
        pe_max_body_bytes: usize,
        pe_strict_order: bool,
    ) -> Self {
        Self {
            local_muid,
            local_identity,
            local_capabilities,
            session_state: CiSessionState::Idle,
            peers: BTreeMap::new(),
            local_profiles: BTreeSet::new(),
            conflicts: Vec::new(),
            diagnostics: Vec::new(),
            reassembler: PeReassembler::new(pe_timeout_ms, pe_max_body_bytes, pe_strict_order),
        }
    }

    pub fn local_muid(&self) -> Muid {
        self.local_muid
    }

    pub fn local_identity(&self) -> DeviceIdentity {
        self.local_identity
    }

    pub fn local_capabilities(&self) -> CiCapabilities {
        self.local_capabilities
    }

    pub fn session_state(&self) -> CiSessionState {
        self.session_state
    }

    pub fn peer(&self, muid: Muid) -> Option<&CiPeerRecord> {
        self.peers.get(&muid)
    }

    pub fn conflicts(&self) -> &[MuidConflictEvent] {
        &self.conflicts
    }

    pub fn diagnostics(&self) -> &[DiagnosticEntry] {
        &self.diagnostics
    }

    fn record_diag(
        &mut self,
        code: DiagnosticCode,
        severity: DiagnosticSeverity,
        timestamp_ms: u64,
        message: String,
    ) {
        self.diagnostics.push(DiagnosticEntry {
            code,
            severity,
            timestamp_ms,
            message,
        });
    }

    fn check_muid_conflict(
        &mut self,
        remote_muid: Muid,
        timestamp_ms: u64,
    ) -> Result<(), Midi2SpecError> {
        if remote_muid == self.local_muid {
            let detail = format!(
                "检测到远端与本地发生 MUID 冲突：0x{:07X}",
                remote_muid.value()
            );
            self.conflicts.push(MuidConflictEvent {
                muid: remote_muid,
                timestamp_ms,
                detail: detail.clone(),
            });
            self.record_diag(
                DiagnosticCode::MuidConflict,
                DiagnosticSeverity::Error,
                timestamp_ms,
                detail,
            );
            return Err(Midi2SpecError::MuidConflict {
                muid: remote_muid.value(),
            });
        }
        Ok(())
    }

    pub fn begin_discovery(&mut self) -> Result<(), Midi2SpecError> {
        match self.session_state {
            CiSessionState::Idle | CiSessionState::Invalidated => {
                self.session_state = CiSessionState::Discovering;
                Ok(())
            }
            other => {
                let err = Midi2SpecError::InvalidStateTransition {
                    from: other.as_str(),
                    event: "发起 Discovery",
                };
                self.record_diag(
                    DiagnosticCode::InvalidStateTransition,
                    DiagnosticSeverity::Warning,
                    0,
                    err.to_string(),
                );
                Err(err)
            }
        }
    }

    pub fn register_local_profile(&mut self, profile: ProfileId) {
        self.local_profiles.insert(profile);
    }

    pub fn handle_discovery_reply(
        &mut self,
        remote_muid: Muid,
        identity: DeviceIdentity,
        capabilities: CiCapabilities,
        timestamp_ms: u64,
    ) -> Result<(), Midi2SpecError> {
        self.check_muid_conflict(remote_muid, timestamp_ms)?;
        let record = CiPeerRecord {
            muid: remote_muid,
            identity,
            capabilities,
            state: CiSessionState::Discovered,
            last_seen_ms: timestamp_ms,
            profiles: BTreeMap::new(),
        };
        self.peers.insert(remote_muid, record);
        if self.session_state == CiSessionState::Discovering
            || self.session_state == CiSessionState::Idle
        {
            self.session_state = CiSessionState::Discovered;
        }
        self.record_diag(
            DiagnosticCode::PeerDiscovered,
            DiagnosticSeverity::Info,
            timestamp_ms,
            format!("已完成对端设备发现：MUID=0x{:07X}", remote_muid.value()),
        );
        Ok(())
    }

    pub fn handle_capabilities_reply(
        &mut self,
        remote_muid: Muid,
        capabilities: CiCapabilities,
        timestamp_ms: u64,
    ) -> Result<(), Midi2SpecError> {
        self.check_muid_conflict(remote_muid, timestamp_ms)?;
        let peer = match self.peers.get_mut(&remote_muid) {
            Some(p) => p,
            None => {
                let err = Midi2SpecError::UnknownPeer {
                    muid: remote_muid.value(),
                };
                self.record_diag(
                    DiagnosticCode::UnknownPeer,
                    DiagnosticSeverity::Error,
                    timestamp_ms,
                    err.to_string(),
                );
                return Err(err);
            }
        };
        peer.capabilities = capabilities;
        peer.state = CiSessionState::CapabilitiesNegotiated;
        peer.last_seen_ms = timestamp_ms;
        self.session_state = CiSessionState::CapabilitiesNegotiated;
        Ok(())
    }

    pub fn invalidate_muid(&mut self, muid: Muid, timestamp_ms: u64) {
        if let Some(peer) = self.peers.get_mut(&muid) {
            peer.state = CiSessionState::Invalidated;
            peer.last_seen_ms = timestamp_ms;
            self.record_diag(
                DiagnosticCode::PeerInvalidated,
                DiagnosticSeverity::Warning,
                timestamp_ms,
                format!("对端 MUID 已失效：0x{:07X}", muid.value()),
            );
        }
        if muid == self.local_muid {
            self.session_state = CiSessionState::Invalidated;
        }
    }

    pub fn set_peer_profile_enabled(
        &mut self,
        remote_muid: Muid,
        profile: ProfileId,
        enabled: bool,
        timestamp_ms: u64,
    ) -> Result<(), Midi2SpecError> {
        self.check_muid_conflict(remote_muid, timestamp_ms)?;
        if !self.local_profiles.contains(&profile) {
            return Err(Midi2SpecError::ProfileNotRegistered { profile: profile.0 });
        }
        let peer = match self.peers.get_mut(&remote_muid) {
            Some(p) => p,
            None => {
                let err = Midi2SpecError::UnknownPeer {
                    muid: remote_muid.value(),
                };
                self.record_diag(
                    DiagnosticCode::UnknownPeer,
                    DiagnosticSeverity::Error,
                    timestamp_ms,
                    err.to_string(),
                );
                return Err(err);
            }
        };
        let next_state = if enabled {
            ProfileState::Enabled
        } else {
            ProfileState::Disabled
        };
        peer.profiles.insert(profile, next_state);
        peer.state = if enabled {
            CiSessionState::Active
        } else {
            CiSessionState::ProfileConfigured
        };
        peer.last_seen_ms = timestamp_ms;
        self.session_state = peer.state;
        self.record_diag(
            DiagnosticCode::ProfileChanged,
            DiagnosticSeverity::Info,
            timestamp_ms,
            format!(
                "对端 0x{:07X} Profile {:02X?} 状态更新为 {}",
                remote_muid.value(),
                profile.0,
                if enabled { "已启用" } else { "已禁用" }
            ),
        );
        Ok(())
    }

    pub fn is_peer_profile_enabled(&self, remote_muid: Muid, profile: ProfileId) -> bool {
        self.peers
            .get(&remote_muid)
            .and_then(|p| p.profiles.get(&profile))
            .is_some_and(|st| *st == ProfileState::Enabled)
    }

    pub fn ingest_pe_chunk(
        &mut self,
        chunk: PeChunk,
    ) -> Result<Option<PeAssembledMessage>, Midi2SpecError> {
        let ts = chunk.timestamp_ms;
        let src = chunk.source_muid;
        self.check_muid_conflict(src, ts)?;
        match self.reassembler.ingest(chunk) {
            Ok(res) => Ok(res),
            Err(err) => {
                let code = match &err {
                    Midi2SpecError::OutOfOrderChunk { .. } => DiagnosticCode::OutOfOrderChunk,
                    Midi2SpecError::DuplicateChunk { .. } => DiagnosticCode::DuplicateChunk,
                    Midi2SpecError::ChunkTimedOut { .. } => DiagnosticCode::ChunkTimeout,
                    Midi2SpecError::HeaderValidationFailed { .. } => {
                        DiagnosticCode::HeaderValidationFailed
                    }
                    Midi2SpecError::MismatchedTotalChunks { .. } => {
                        DiagnosticCode::TotalChunksMismatch
                    }
                    Midi2SpecError::PayloadTooLarge { .. } => DiagnosticCode::PayloadTooLarge,
                    _ => DiagnosticCode::InvalidStateTransition,
                };
                self.record_diag(code, DiagnosticSeverity::Error, ts, err.to_string());
                Err(err)
            }
        }
    }

    pub fn sweep_pe_timeouts(&mut self, now_ms: u64) -> Vec<PeTimeoutEvent> {
        let events = self.reassembler.sweep_timeouts(now_ms);
        for ev in &events {
            self.record_diag(
                DiagnosticCode::ChunkTimeout,
                DiagnosticSeverity::Warning,
                now_ms,
                format!(
                    "对端 0x{:07X} 请求 {} 分片超时（已收 {}/{}，等待 {} 毫秒）",
                    ev.source_muid.value(),
                    ev.request_id,
                    ev.received_chunks,
                    ev.total_chunks,
                    ev.elapsed_ms
                ),
            );
        }
        events
    }

    pub fn snapshot(&self) -> DeterministicSnapshot {
        let active_peer_muids: Vec<Muid> = self
            .peers
            .iter()
            .filter(|(_, p)| p.state != CiSessionState::Invalidated)
            .map(|(m, _)| *m)
            .collect();
        let mut enabled_profiles: BTreeMap<Muid, Vec<ProfileId>> = BTreeMap::new();
        for (muid, peer) in &self.peers {
            let list: Vec<ProfileId> = peer
                .profiles
                .iter()
                .filter(|(_, st)| **st == ProfileState::Enabled)
                .map(|(pid, _)| *pid)
                .collect();
            if !list.is_empty() {
                enabled_profiles.insert(*muid, list);
            }
        }
        let mut hash = FNV_OFFSET_BASIS;
        fnv1a_update_u64(&mut hash, u64::from(self.local_muid.value()));
        fnv1a_update_u64(&mut hash, active_peer_muids.len() as u64);
        for m in &active_peer_muids {
            fnv1a_update_u64(&mut hash, u64::from(m.value()));
        }
        for (m, list) in &enabled_profiles {
            fnv1a_update_u64(&mut hash, u64::from(m.value()));
            for pid in list {
                fnv1a_update_bytes(&mut hash, &pid.0);
            }
        }
        fnv1a_update_u64(&mut hash, self.reassembler.in_flight_count() as u64);
        fnv1a_update_u64(&mut hash, self.reassembler.completed_count() as u64);
        fnv1a_update_u64(&mut hash, self.conflicts.len() as u64);
        fnv1a_update_u64(&mut hash, self.reassembler.out_of_order_count() as u64);
        fnv1a_update_u64(&mut hash, self.reassembler.timeout_count() as u64);

        DeterministicSnapshot {
            local_muid: self.local_muid,
            peer_count: active_peer_muids.len(),
            active_peer_muids,
            enabled_profiles,
            in_flight_pe_count: self.reassembler.in_flight_count(),
            completed_pe_count: self.reassembler.completed_count(),
            conflict_count: self.conflicts.len(),
            out_of_order_count: self.reassembler.out_of_order_count(),
            timeout_count: self.reassembler.timeout_count(),
            checksum: hash,
        }
    }

    pub fn diagnostic_report(&self) -> DiagnosticReport {
        DiagnosticReport {
            snapshot: self.snapshot(),
            entries: self.diagnostics.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
