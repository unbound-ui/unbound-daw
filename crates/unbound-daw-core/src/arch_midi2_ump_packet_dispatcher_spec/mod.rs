use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_GROUPS: u8 = 16;
const MAX_CHANNELS: u8 = 16;
const MAX_SEVEN_BIT: u8 = 0x7F;
const MAX_FOURTEEN_BIT: u16 = 0x3FFF;
const CENTER_SEVEN_BIT: u8 = 0x40;
const CENTER_FOURTEEN_BIT: u16 = 0x2000;
const CENTER_THIRTY_TWO_BIT: u32 = 0x8000_0000;
const MAX_DATA128_PAYLOAD_BYTES: u8 = 14;
const JR_WRAP_HALF_SPAN: u16 = 0x8000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum UmpMessageType {
    Utility,
    SystemRealTimeAndCommon,
    Midi1ChannelVoice,
    Data64,
    Midi2ChannelVoice,
    Data128,
}

impl UmpMessageType {
    pub fn from_raw(mt: u8) -> Result<Self, UmpError> {
        match mt {
            0x0 => Ok(Self::Utility),
            0x1 => Ok(Self::SystemRealTimeAndCommon),
            0x2 => Ok(Self::Midi1ChannelVoice),
            0x3 => Ok(Self::Data64),
            0x4 => Ok(Self::Midi2ChannelVoice),
            0x5 => Ok(Self::Data128),
            other => Err(UmpError::UnsupportedMessageType(other)),
        }
    }

    pub fn raw_value(self) -> u8 {
        match self {
            Self::Utility => 0x0,
            Self::SystemRealTimeAndCommon => 0x1,
            Self::Midi1ChannelVoice => 0x2,
            Self::Data64 => 0x3,
            Self::Midi2ChannelVoice => 0x4,
            Self::Data128 => 0x5,
        }
    }

    pub fn word_count(self) -> usize {
        match self {
            Self::Utility | Self::SystemRealTimeAndCommon | Self::Midi1ChannelVoice => 1,
            Self::Data64 | Self::Midi2ChannelVoice => 2,
            Self::Data128 => 4,
        }
    }
}

pub fn ump_word_count_from_mt(mt: u8) -> Result<usize, UmpError> {
    match mt {
        0x0 | 0x1 | 0x2 | 0x6 | 0x7 => Ok(1),
        0x3 | 0x4 | 0x8 | 0x9 | 0xA => Ok(2),
        0xB | 0xC => Ok(3),
        0x5 | 0xD | 0xE | 0xF => Ok(4),
        other => Err(UmpError::UnsupportedMessageType(other)),
    }
}

pub fn ump_word_count_from_header(word0: u32) -> usize {
    let mt = ((word0 >> 28) & 0x0F) as u8;
    match mt {
        0x0 | 0x1 | 0x2 | 0x6 | 0x7 => 1,
        0x3 | 0x4 | 0x8 | 0x9 | 0xA => 2,
        0xB | 0xC => 3,
        _ => 4,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UmpError {
    TruncatedPacket { expected: usize, actual: usize },
    UnsupportedMessageType(u8),
    InvalidUtilityStatus(u8),
    InvalidSystemStatus(u8),
    InvalidChannelVoiceStatus(u8),
    InvalidData128Status(u8),
    GroupOutOfRange(u8),
    ChannelOutOfRange(u8),
    SevenBitOutOfRange(u8),
    FourteenBitOutOfRange(u16),
    Data128ByteCountOutOfRange(u8),
    QueueCapacityExceeded { capacity: usize },
    OrphanJrTimestamp { timestamp_16: u16 },
    CannotDownscalePerNoteMessage,
}

impl fmt::Display for UmpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TruncatedPacket { expected, actual } => {
                write!(
                    f,
                    "通用数据包字长不足：期望 {expected} 字，实际仅剩 {actual} 字"
                )
            }
            Self::UnsupportedMessageType(mt) => {
                write!(f, "不支持的通用数据包报文类型编号：{mt:#04x}")
            }
            Self::InvalidUtilityStatus(status) => {
                write!(f, "无效的辅助工具报文状态码：{status:#04x}")
            }
            Self::InvalidSystemStatus(status) => {
                write!(f, "无效的系统公共或实时报文状态码：{status:#04x}")
            }
            Self::InvalidChannelVoiceStatus(status) => {
                write!(f, "无效的通道语音报文状态码：{status:#04x}")
            }
            Self::InvalidData128Status(status) => {
                write!(f, "无效的128位数据报文状态码：{status:#04x}")
            }
            Self::GroupOutOfRange(group) => {
                write!(f, "群组编号越界：{group}，合法范围为0至15")
            }
            Self::ChannelOutOfRange(channel) => {
                write!(f, "通道编号越界：{channel}，合法范围为0至15")
            }
            Self::SevenBitOutOfRange(value) => {
                write!(f, "7位数据值越界：{value}，合法范围为0至127")
            }
            Self::FourteenBitOutOfRange(value) => {
                write!(f, "14位数据值越界：{value}，合法范围为0至16383")
            }
            Self::Data128ByteCountOutOfRange(count) => {
                write!(f, "128位数据报文载荷字节数越界：{count}，合法范围为0至14")
            }
            Self::QueueCapacityExceeded { capacity } => {
                write!(f, "抖动消除时间戳排序队列已满：最大容量为 {capacity}")
            }
            Self::OrphanJrTimestamp { timestamp_16 } => {
                write!(
                    f,
                    "存在孤立的抖动消除时间戳报文：{timestamp_16}，后续缺少有效载荷报文"
                )
            }
            Self::CannotDownscalePerNoteMessage => {
                write!(
                    f,
                    "每音符高精度扩展报文无法直接向下缩放为传统7位通道语音报文"
                )
            }
        }
    }
}

impl std::error::Error for UmpError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UmpPacketView<'a> {
    message_type: UmpMessageType,
    words: &'a [u32],
}

impl<'a> UmpPacketView<'a> {
    pub fn parse(words: &'a [u32]) -> Result<Self, UmpError> {
        if words.is_empty() {
            return Err(UmpError::TruncatedPacket {
                expected: 1,
                actual: 0,
            });
        }
        let mt_raw = ((words[0] >> 28) & 0x0F) as u8;
        let message_type = UmpMessageType::from_raw(mt_raw)?;
        let expected = message_type.word_count();
        if words.len() < expected {
            return Err(UmpError::TruncatedPacket {
                expected,
                actual: words.len(),
            });
        }
        Ok(Self {
            message_type,
            words: &words[..expected],
        })
    }

    pub fn message_type(&self) -> UmpMessageType {
        self.message_type
    }

    pub fn words(&self) -> &'a [u32] {
        self.words
    }

    pub fn group(&self) -> Option<u8> {
        match self.message_type {
            UmpMessageType::Utility => None,
            _ => Some(((self.words[0] >> 24) & 0x0F) as u8),
        }
    }

    pub fn decode(&self) -> Result<UmpDecodedMessage<'a>, UmpError> {
        match self.message_type {
            UmpMessageType::Utility => {
                Ok(UmpDecodedMessage::Utility(decode_utility(self.words[0])?))
            }
            UmpMessageType::SystemRealTimeAndCommon => {
                Ok(UmpDecodedMessage::System(decode_system(self.words[0])?))
            }
            UmpMessageType::Midi1ChannelVoice => Ok(UmpDecodedMessage::Midi1ChannelVoice(
                decode_midi1_channel_voice(self.words[0])?,
            )),
            UmpMessageType::Data64 => Ok(UmpDecodedMessage::Data64(decode_data64(self.words)?)),
            UmpMessageType::Midi2ChannelVoice => Ok(UmpDecodedMessage::Midi2ChannelVoice(
                decode_midi2_channel_voice(self.words[0], self.words[1])?,
            )),
            UmpMessageType::Data128 => Ok(UmpDecodedMessage::Data128(decode_data128(self.words)?)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UtilityMessage {
    Noop,
    JrClock { timestamp_16: u16 },
    JrTimestamp { timestamp_16: u16 },
    DeltaClockstampTpqn { ticks_per_quarter_note: u16 },
    DeltaClockstamp { ticks_20: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemMessage {
    pub group: u8,
    pub status: u8,
    pub data1: u8,
    pub data2: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Midi1VoiceKind {
    NoteOff { note: u8, velocity_7: u8 },
    NoteOn { note: u8, velocity_7: u8 },
    PolyPressure { note: u8, pressure_7: u8 },
    ControlChange { controller: u8, value_7: u8 },
    ProgramChange { program: u8 },
    ChannelPressure { pressure_7: u8 },
    PitchBend { value_14: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Midi1ChannelVoiceMessage {
    pub group: u8,
    pub channel: u8,
    pub kind: Midi1VoiceKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Midi2VoiceKind {
    RegisteredPerNoteController {
        note: u8,
        index: u8,
        value_32: u32,
    },
    AssignablePerNoteController {
        note: u8,
        index: u8,
        value_32: u32,
    },
    RegisteredController {
        bank: u8,
        index: u8,
        value_32: u32,
    },
    AssignableController {
        bank: u8,
        index: u8,
        value_32: u32,
    },
    RelativeRegisteredController {
        bank: u8,
        index: u8,
        value_32: u32,
    },
    RelativeAssignableController {
        bank: u8,
        index: u8,
        value_32: u32,
    },
    PerNotePitchBend {
        note: u8,
        value_32: u32,
    },
    NoteOff {
        note: u8,
        attribute_type: u8,
        velocity_16: u16,
        attribute_data: u16,
    },
    NoteOn {
        note: u8,
        attribute_type: u8,
        velocity_16: u16,
        attribute_data: u16,
    },
    PolyPressure {
        note: u8,
        pressure_32: u32,
    },
    ControlChange {
        controller: u8,
        value_32: u32,
    },
    ProgramChange {
        option_flags: u8,
        program: u8,
        bank_msb: u8,
        bank_lsb: u8,
    },
    ChannelPressure {
        pressure_32: u32,
    },
    PitchBend {
        value_32: u32,
    },
    PerNoteManagement {
        note: u8,
        detach_controllers: bool,
        reset_controllers: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Midi2ChannelVoiceMessage {
    pub group: u8,
    pub channel: u8,
    pub kind: Midi2VoiceKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Data64Message<'a> {
    pub group: u8,
    pub status: u8,
    pub byte_count: u8,
    pub raw_words: &'a [u32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Data128Status {
    SysEx8Complete,
    SysEx8Start,
    SysEx8Continue,
    SysEx8End,
    MixedDataSetHeader,
    MixedDataSetPayload,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Data128Message<'a> {
    pub group: u8,
    pub status: Data128Status,
    pub byte_count: u8,
    pub stream_id: u8,
    pub raw_words: &'a [u32],
}

impl<'a> Data128Message<'a> {
    pub fn extract_payload(&self) -> Vec<u8> {
        let count = usize::from(self.byte_count);
        let mut out = Vec::with_capacity(count);
        let mut all_bytes = [0u8; 14];
        all_bytes[0] = (self.raw_words[0] & 0xFF) as u8;
        let w1 = self.raw_words[1].to_be_bytes();
        let w2 = self.raw_words[2].to_be_bytes();
        let w3 = self.raw_words[3].to_be_bytes();
        all_bytes[1] = w1[0];
        all_bytes[2] = w1[1];
        all_bytes[3] = w1[2];
        all_bytes[4] = w1[3];
        all_bytes[5] = w2[0];
        all_bytes[6] = w2[1];
        all_bytes[7] = w2[2];
        all_bytes[8] = w2[3];
        all_bytes[9] = w3[0];
        all_bytes[10] = w3[1];
        all_bytes[11] = w3[2];
        all_bytes[12] = w3[3];
        all_bytes[13] = ((self.raw_words[0] >> 8) & 0xFF) as u8;
        let usable = count.min(13);
        if usable > 0 {
            out.extend_from_slice(&all_bytes[..usable]);
        }
        if count == 14 {
            out.push(all_bytes[13]);
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UmpDecodedMessage<'a> {
    Utility(UtilityMessage),
    System(SystemMessage),
    Midi1ChannelVoice(Midi1ChannelVoiceMessage),
    Data64(Data64Message<'a>),
    Midi2ChannelVoice(Midi2ChannelVoiceMessage),
    Data128(Data128Message<'a>),
}

pub struct UmpStreamDecoder<'a> {
    words: &'a [u32],
    cursor: usize,
}

impl<'a> UmpStreamDecoder<'a> {
    pub fn new(words: &'a [u32]) -> Self {
        Self { words, cursor: 0 }
    }

    pub fn remaining_words(&self) -> usize {
        self.words.len().saturating_sub(self.cursor)
    }

    pub fn next_packet(&mut self) -> Result<Option<UmpPacketView<'a>>, UmpError> {
        if self.cursor >= self.words.len() {
            return Ok(None);
        }
        let slice = &self.words[self.cursor..];
        let view = UmpPacketView::parse(slice)?;
        self.cursor += view.words().len();
        Ok(Some(view))
    }
}

fn validate_seven_bit(value: u8) -> Result<u8, UmpError> {
    if value > MAX_SEVEN_BIT {
        Err(UmpError::SevenBitOutOfRange(value))
    } else {
        Ok(value)
    }
}

fn decode_utility(word0: u32) -> Result<UtilityMessage, UmpError> {
    let status = ((word0 >> 20) & 0x0F) as u8;
    let data16 = (word0 & 0xFFFF) as u16;
    match status {
        0x0 => Ok(UtilityMessage::Noop),
        0x1 => Ok(UtilityMessage::JrClock {
            timestamp_16: data16,
        }),
        0x2 => Ok(UtilityMessage::JrTimestamp {
            timestamp_16: data16,
        }),
        0x3 => Ok(UtilityMessage::DeltaClockstampTpqn {
            ticks_per_quarter_note: data16,
        }),
        0x4 => Ok(UtilityMessage::DeltaClockstamp {
            ticks_20: word0 & 0x000F_FFFF,
        }),
        other => Err(UmpError::InvalidUtilityStatus(other)),
    }
}

fn decode_system(word0: u32) -> Result<SystemMessage, UmpError> {
    let group = ((word0 >> 24) & 0x0F) as u8;
    let status = ((word0 >> 16) & 0xFF) as u8;
    let data1 = validate_seven_bit(((word0 >> 8) & 0xFF) as u8)?;
    let data2 = validate_seven_bit((word0 & 0xFF) as u8)?;
    let valid_status = matches!(
        status,
        0xF1 | 0xF2 | 0xF3 | 0xF6 | 0xF8 | 0xFA | 0xFB | 0xFC | 0xFE | 0xFF
    );
    if !valid_status {
        return Err(UmpError::InvalidSystemStatus(status));
    }
    Ok(SystemMessage {
        group,
        status,
        data1,
        data2,
    })
}

fn decode_midi1_channel_voice(word0: u32) -> Result<Midi1ChannelVoiceMessage, UmpError> {
    let group = ((word0 >> 24) & 0x0F) as u8;
    let status_nibble = ((word0 >> 20) & 0x0F) as u8;
    let channel = ((word0 >> 16) & 0x0F) as u8;
    let data1 = validate_seven_bit(((word0 >> 8) & 0xFF) as u8)?;
    let data2 = validate_seven_bit((word0 & 0xFF) as u8)?;
    let kind = match status_nibble {
        0x8 => Midi1VoiceKind::NoteOff {
            note: data1,
            velocity_7: data2,
        },
        0x9 => Midi1VoiceKind::NoteOn {
            note: data1,
            velocity_7: data2,
        },
        0xA => Midi1VoiceKind::PolyPressure {
            note: data1,
            pressure_7: data2,
        },
        0xB => Midi1VoiceKind::ControlChange {
            controller: data1,
            value_7: data2,
        },
        0xC => Midi1VoiceKind::ProgramChange { program: data1 },
        0xD => Midi1VoiceKind::ChannelPressure { pressure_7: data1 },
        0xE => {
            let value_14 = (u16::from(data2) << 7) | u16::from(data1);
            Midi1VoiceKind::PitchBend { value_14 }
        }
        other => return Err(UmpError::InvalidChannelVoiceStatus(other)),
    };
    Ok(Midi1ChannelVoiceMessage {
        group,
        channel,
        kind,
    })
}

fn decode_data64<'a>(words: &'a [u32]) -> Result<Data64Message<'a>, UmpError> {
    let group = ((words[0] >> 24) & 0x0F) as u8;
    let status = ((words[0] >> 20) & 0x0F) as u8;
    let byte_count = ((words[0] >> 16) & 0x0F) as u8;
    if byte_count > 6 {
        return Err(UmpError::Data128ByteCountOutOfRange(byte_count));
    }
    Ok(Data64Message {
        group,
        status,
        byte_count,
        raw_words: words,
    })
}

fn decode_midi2_channel_voice(
    word0: u32,
    word1: u32,
) -> Result<Midi2ChannelVoiceMessage, UmpError> {
    let group = ((word0 >> 24) & 0x0F) as u8;
    let status_nibble = ((word0 >> 20) & 0x0F) as u8;
    let channel = ((word0 >> 16) & 0x0F) as u8;
    let index_or_note = ((word0 >> 8) & 0xFF) as u8;
    let byte4 = (word0 & 0xFF) as u8;
    let kind = match status_nibble {
        0x0 => Midi2VoiceKind::RegisteredPerNoteController {
            note: validate_seven_bit(index_or_note)?,
            index: byte4,
            value_32: word1,
        },
        0x1 => Midi2VoiceKind::AssignablePerNoteController {
            note: validate_seven_bit(index_or_note)?,
            index: byte4,
            value_32: word1,
        },
        0x2 => Midi2VoiceKind::RegisteredController {
            bank: validate_seven_bit(index_or_note)?,
            index: validate_seven_bit(byte4)?,
            value_32: word1,
        },
        0x3 => Midi2VoiceKind::AssignableController {
            bank: validate_seven_bit(index_or_note)?,
            index: validate_seven_bit(byte4)?,
            value_32: word1,
        },
        0x4 => Midi2VoiceKind::RelativeRegisteredController {
            bank: validate_seven_bit(index_or_note)?,
            index: validate_seven_bit(byte4)?,
            value_32: word1,
        },
        0x5 => Midi2VoiceKind::RelativeAssignableController {
            bank: validate_seven_bit(index_or_note)?,
            index: validate_seven_bit(byte4)?,
            value_32: word1,
        },
        0x6 => Midi2VoiceKind::PerNotePitchBend {
            note: validate_seven_bit(index_or_note)?,
            value_32: word1,
        },
        0x8 => Midi2VoiceKind::NoteOff {
            note: validate_seven_bit(index_or_note)?,
            attribute_type: byte4,
            velocity_16: ((word1 >> 16) & 0xFFFF) as u16,
            attribute_data: (word1 & 0xFFFF) as u16,
        },
        0x9 => Midi2VoiceKind::NoteOn {
            note: validate_seven_bit(index_or_note)?,
            attribute_type: byte4,
            velocity_16: ((word1 >> 16) & 0xFFFF) as u16,
            attribute_data: (word1 & 0xFFFF) as u16,
        },
        0xA => Midi2VoiceKind::PolyPressure {
            note: validate_seven_bit(index_or_note)?,
            pressure_32: word1,
        },
        0xB => Midi2VoiceKind::ControlChange {
            controller: validate_seven_bit(index_or_note)?,
            value_32: word1,
        },
        0xC => Midi2VoiceKind::ProgramChange {
            option_flags: byte4,
            program: validate_seven_bit(((word1 >> 24) & 0xFF) as u8)?,
            bank_msb: validate_seven_bit(((word1 >> 8) & 0xFF) as u8)?,
            bank_lsb: validate_seven_bit((word1 & 0xFF) as u8)?,
        },
        0xD => Midi2VoiceKind::ChannelPressure { pressure_32: word1 },
        0xE => Midi2VoiceKind::PitchBend { value_32: word1 },
        0xF => Midi2VoiceKind::PerNoteManagement {
            note: validate_seven_bit(index_or_note)?,
            detach_controllers: (byte4 & 0x02) != 0,
            reset_controllers: (byte4 & 0x01) != 0,
        },
        other => return Err(UmpError::InvalidChannelVoiceStatus(other)),
    };
    Ok(Midi2ChannelVoiceMessage {
        group,
        channel,
        kind,
    })
}

fn decode_data128<'a>(words: &'a [u32]) -> Result<Data128Message<'a>, UmpError> {
    let group = ((words[0] >> 24) & 0x0F) as u8;
    let status_nibble = ((words[0] >> 20) & 0x0F) as u8;
    let byte_count = ((words[0] >> 16) & 0x0F) as u8;
    let stream_id = ((words[0] >> 8) & 0xFF) as u8;
    let status = match status_nibble {
        0x0 => Data128Status::SysEx8Complete,
        0x1 => Data128Status::SysEx8Start,
        0x2 => Data128Status::SysEx8Continue,
        0x3 => Data128Status::SysEx8End,
        0x8 => Data128Status::MixedDataSetHeader,
        0x9 => Data128Status::MixedDataSetPayload,
        other => return Err(UmpError::InvalidData128Status(other)),
    };
    if byte_count > MAX_DATA128_PAYLOAD_BYTES {
        return Err(UmpError::Data128ByteCountOutOfRange(byte_count));
    }
    Ok(Data128Message {
        group,
        status,
        byte_count,
        stream_id,
        raw_words: words,
    })
}

pub fn scale_u7_to_u16(value: u8) -> Result<u16, UmpError> {
    let v = validate_seven_bit(value)?;
    let shifted = u16::from(v) << 9;
    if v <= CENTER_SEVEN_BIT {
        Ok(shifted)
    } else {
        let repeat = u16::from(v & 0x3F);
        Ok(shifted | (repeat << 3) | (repeat >> 3))
    }
}

pub fn scale_u16_to_u7(value: u16) -> u8 {
    (value >> 9) as u8
}

pub fn scale_u7_to_u32(value: u8) -> Result<u32, UmpError> {
    let v = validate_seven_bit(value)?;
    let shifted = u32::from(v) << 25;
    if v <= CENTER_SEVEN_BIT {
        Ok(shifted)
    } else {
        let repeat = u32::from(v & 0x3F);
        Ok(shifted
            | (repeat << 19)
            | (repeat << 13)
            | (repeat << 7)
            | (repeat << 1)
            | (repeat >> 5))
    }
}

pub fn scale_u32_to_u7(value: u32) -> u8 {
    (value >> 25) as u8
}

pub fn scale_u14_to_u32(value: u16) -> Result<u32, UmpError> {
    if value > MAX_FOURTEEN_BIT {
        return Err(UmpError::FourteenBitOutOfRange(value));
    }
    let shifted = u32::from(value) << 18;
    if value <= CENTER_FOURTEEN_BIT {
        Ok(shifted)
    } else {
        let repeat = u32::from(value & 0x1FFF);
        Ok(shifted | (repeat << 5) | (repeat >> 8))
    }
}

pub fn scale_u32_to_u14(value: u32) -> u16 {
    (value >> 18) as u16
}

pub fn upscale_midi1_to_midi2(
    msg: Midi1ChannelVoiceMessage,
) -> Result<Midi2ChannelVoiceMessage, UmpError> {
    let kind = match msg.kind {
        Midi1VoiceKind::NoteOff { note, velocity_7 } => Midi2VoiceKind::NoteOff {
            note: validate_seven_bit(note)?,
            attribute_type: 0,
            velocity_16: scale_u7_to_u16(velocity_7)?,
            attribute_data: 0,
        },
        Midi1VoiceKind::NoteOn { note, velocity_7 } => {
            if velocity_7 == 0 {
                Midi2VoiceKind::NoteOff {
                    note: validate_seven_bit(note)?,
                    attribute_type: 0,
                    velocity_16: 0,
                    attribute_data: 0,
                }
            } else {
                Midi2VoiceKind::NoteOn {
                    note: validate_seven_bit(note)?,
                    attribute_type: 0,
                    velocity_16: scale_u7_to_u16(velocity_7)?,
                    attribute_data: 0,
                }
            }
        }
        Midi1VoiceKind::PolyPressure { note, pressure_7 } => Midi2VoiceKind::PolyPressure {
            note: validate_seven_bit(note)?,
            pressure_32: scale_u7_to_u32(pressure_7)?,
        },
        Midi1VoiceKind::ControlChange {
            controller,
            value_7,
        } => Midi2VoiceKind::ControlChange {
            controller: validate_seven_bit(controller)?,
            value_32: scale_u7_to_u32(value_7)?,
        },
        Midi1VoiceKind::ProgramChange { program } => Midi2VoiceKind::ProgramChange {
            option_flags: 0,
            program: validate_seven_bit(program)?,
            bank_msb: 0,
            bank_lsb: 0,
        },
        Midi1VoiceKind::ChannelPressure { pressure_7 } => Midi2VoiceKind::ChannelPressure {
            pressure_32: scale_u7_to_u32(pressure_7)?,
        },
        Midi1VoiceKind::PitchBend { value_14 } => Midi2VoiceKind::PitchBend {
            value_32: scale_u14_to_u32(value_14)?,
        },
    };
    Ok(Midi2ChannelVoiceMessage {
        group: msg.group,
        channel: msg.channel,
        kind,
    })
}

pub fn downscale_midi2_to_midi1(
    msg: Midi2ChannelVoiceMessage,
) -> Result<Midi1ChannelVoiceMessage, UmpError> {
    let kind = match msg.kind {
        Midi2VoiceKind::NoteOff {
            note, velocity_16, ..
        } => Midi1VoiceKind::NoteOff {
            note,
            velocity_7: scale_u16_to_u7(velocity_16),
        },
        Midi2VoiceKind::NoteOn {
            note, velocity_16, ..
        } => {
            let scaled = scale_u16_to_u7(velocity_16);
            let velocity_7 = if velocity_16 > 0 && scaled == 0 {
                1
            } else {
                scaled
            };
            Midi1VoiceKind::NoteOn { note, velocity_7 }
        }
        Midi2VoiceKind::PolyPressure { note, pressure_32 } => Midi1VoiceKind::PolyPressure {
            note,
            pressure_7: scale_u32_to_u7(pressure_32),
        },
        Midi2VoiceKind::ControlChange {
            controller,
            value_32,
        } => Midi1VoiceKind::ControlChange {
            controller,
            value_7: scale_u32_to_u7(value_32),
        },
        Midi2VoiceKind::ProgramChange { program, .. } => Midi1VoiceKind::ProgramChange { program },
        Midi2VoiceKind::ChannelPressure { pressure_32 } => Midi1VoiceKind::ChannelPressure {
            pressure_7: scale_u32_to_u7(pressure_32),
        },
        Midi2VoiceKind::PitchBend { value_32 } => Midi1VoiceKind::PitchBend {
            value_14: scale_u32_to_u14(value_32),
        },
        Midi2VoiceKind::RegisteredPerNoteController { .. }
        | Midi2VoiceKind::AssignablePerNoteController { .. }
        | Midi2VoiceKind::RegisteredController { .. }
        | Midi2VoiceKind::AssignableController { .. }
        | Midi2VoiceKind::RelativeRegisteredController { .. }
        | Midi2VoiceKind::RelativeAssignableController { .. }
        | Midi2VoiceKind::PerNotePitchBend { .. }
        | Midi2VoiceKind::PerNoteManagement { .. } => {
            return Err(UmpError::CannotDownscalePerNoteMessage);
        }
    };
    Ok(Midi1ChannelVoiceMessage {
        group: msg.group,
        channel: msg.channel,
        kind,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EndpointKey {
    group: u8,
    channel: u8,
}

impl EndpointKey {
    pub fn new(group: u8, channel: u8) -> Result<Self, UmpError> {
        if group >= MAX_GROUPS {
            return Err(UmpError::GroupOutOfRange(group));
        }
        if channel >= MAX_CHANNELS {
            return Err(UmpError::ChannelOutOfRange(channel));
        }
        Ok(Self { group, channel })
    }

    pub fn group(self) -> u8 {
        self.group
    }

    pub fn channel(self) -> u8 {
        self.channel
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RouteTargetId(u32);

impl RouteTargetId {
    pub fn new(id: u32) -> Self {
        Self(id)
    }

    pub fn raw(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GroupRoutingTable {
    exact_routes: BTreeMap<EndpointKey, BTreeSet<RouteTargetId>>,
    group_broadcast_routes: BTreeMap<u8, BTreeSet<RouteTargetId>>,
    muted_groups: BTreeSet<u8>,
    muted_endpoints: BTreeSet<EndpointKey>,
}

impl GroupRoutingTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bind_endpoint(
        &mut self,
        endpoint: EndpointKey,
        target: RouteTargetId,
    ) -> Result<(), UmpError> {
        self.exact_routes
            .entry(endpoint)
            .or_default()
            .insert(target);
        Ok(())
    }

    pub fn unbind_endpoint(&mut self, endpoint: EndpointKey, target: RouteTargetId) -> bool {
        if let Some(targets) = self.exact_routes.get_mut(&endpoint) {
            let removed = targets.remove(&target);
            if targets.is_empty() {
                self.exact_routes.remove(&endpoint);
            }
            removed
        } else {
            false
        }
    }

    pub fn bind_group_broadcast(
        &mut self,
        group: u8,
        target: RouteTargetId,
    ) -> Result<(), UmpError> {
        if group >= MAX_GROUPS {
            return Err(UmpError::GroupOutOfRange(group));
        }
        self.group_broadcast_routes
            .entry(group)
            .or_default()
            .insert(target);
        Ok(())
    }

    pub fn set_group_muted(&mut self, group: u8, muted: bool) -> Result<(), UmpError> {
        if group >= MAX_GROUPS {
            return Err(UmpError::GroupOutOfRange(group));
        }
        if muted {
            self.muted_groups.insert(group);
        } else {
            self.muted_groups.remove(&group);
        }
        Ok(())
    }

    pub fn set_endpoint_muted(&mut self, endpoint: EndpointKey, muted: bool) {
        if muted {
            self.muted_endpoints.insert(endpoint);
        } else {
            self.muted_endpoints.remove(&endpoint);
        }
    }

    pub fn resolve_targets(&self, endpoint: EndpointKey) -> Vec<RouteTargetId> {
        if self.muted_groups.contains(&endpoint.group()) || self.muted_endpoints.contains(&endpoint)
        {
            return Vec::new();
        }
        let mut merged = BTreeSet::new();
        if let Some(targets) = self.exact_routes.get(&endpoint) {
            for target in targets {
                merged.insert(*target);
            }
        }
        if let Some(targets) = self.group_broadcast_routes.get(&endpoint.group()) {
            for target in targets {
                merged.insert(*target);
            }
        }
        merged.into_iter().collect()
    }

    pub fn resolve_group_targets(&self, group: u8) -> Result<Vec<RouteTargetId>, UmpError> {
        if group >= MAX_GROUPS {
            return Err(UmpError::GroupOutOfRange(group));
        }
        if self.muted_groups.contains(&group) {
            return Ok(Vec::new());
        }
        let mut merged = BTreeSet::new();
        if let Some(targets) = self.group_broadcast_routes.get(&group) {
            for target in targets {
                merged.insert(*target);
            }
        }
        for (endpoint, targets) in &self.exact_routes {
            if endpoint.group() == group && !self.muted_endpoints.contains(endpoint) {
                for target in targets {
                    merged.insert(*target);
                }
            }
        }
        Ok(merged.into_iter().collect())
    }

    pub fn active_endpoint_count(&self) -> usize {
        self.exact_routes.len()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PerNoteKey {
    group: u8,
    channel: u8,
    note: u8,
}

impl PerNoteKey {
    pub fn new(group: u8, channel: u8, note: u8) -> Result<Self, UmpError> {
        if group >= MAX_GROUPS {
            return Err(UmpError::GroupOutOfRange(group));
        }
        if channel >= MAX_CHANNELS {
            return Err(UmpError::ChannelOutOfRange(channel));
        }
        let validated_note = validate_seven_bit(note)?;
        Ok(Self {
            group,
            channel,
            note: validated_note,
        })
    }

    pub fn group(self) -> u8 {
        self.group
    }

    pub fn channel(self) -> u8 {
        self.channel
    }

    pub fn note(self) -> u8 {
        self.note
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PerNoteState {
    pub active: bool,
    pub velocity_16: u16,
    pub pitch_bend_32: u32,
    pub poly_pressure_32: u32,
    pub attribute_type: u8,
    pub attribute_data: u16,
    pub detached_controllers: bool,
    pub registered_controllers: BTreeMap<u8, u32>,
    pub assignable_controllers: BTreeMap<u8, u32>,
}

impl Default for PerNoteState {
    fn default() -> Self {
        Self {
            active: false,
            velocity_16: 0,
            pitch_bend_32: CENTER_THIRTY_TWO_BIT,
            poly_pressure_32: 0,
            attribute_type: 0,
            attribute_data: 0,
            detached_controllers: false,
            registered_controllers: BTreeMap::new(),
            assignable_controllers: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JrClockTracker {
    epoch_high: u64,
    last_raw_16: Option<u16>,
    latest_tick: u64,
}

impl JrClockTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn observe_raw_16(&mut self, raw_16: u16) -> u64 {
        if let Some(prev) = self.last_raw_16 {
            let forward_delta = raw_16.wrapping_sub(prev);
            if forward_delta < JR_WRAP_HALF_SPAN {
                if raw_16 < prev {
                    self.epoch_high = self.epoch_high.saturating_add(1);
                }
                let absolute = (self.epoch_high << 16) | u64::from(raw_16);
                self.last_raw_16 = Some(raw_16);
                if absolute > self.latest_tick {
                    self.latest_tick = absolute;
                }
                absolute
            } else if raw_16 > prev && self.epoch_high > 0 {
                ((self.epoch_high - 1) << 16) | u64::from(raw_16)
            } else {
                (self.epoch_high << 16) | u64::from(raw_16)
            }
        } else {
            self.last_raw_16 = Some(raw_16);
            self.latest_tick = u64::from(raw_16);
            self.latest_tick
        }
    }

    pub fn latest_tick(&self) -> u64 {
        self.latest_tick
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnedUmpPayload {
    System(SystemMessage),
    Midi1ChannelVoice(Midi1ChannelVoiceMessage),
    Midi2ChannelVoice(Midi2ChannelVoiceMessage),
    Data128 {
        group: u8,
        status: Data128Status,
        stream_id: u8,
        payload: Vec<u8>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DispatchedUmpEvent {
    pub jr_tick: u64,
    pub sequence_no: u64,
    pub targets: Vec<RouteTargetId>,
    pub payload: OwnedUmpPayload,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JrEventQueue {
    capacity: usize,
    entries: BTreeMap<(u64, u64), DispatchedUmpEvent>,
}

impl JrEventQueue {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            entries: BTreeMap::new(),
        }
    }

    pub fn push(&mut self, event: DispatchedUmpEvent) -> Result<(), UmpError> {
        if self.entries.len() >= self.capacity {
            return Err(UmpError::QueueCapacityExceeded {
                capacity: self.capacity,
            });
        }
        let key = (event.jr_tick, event.sequence_no);
        self.entries.insert(key, event);
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn pop_next(&mut self) -> Option<DispatchedUmpEvent> {
        let first_key = self.entries.keys().next().copied()?;
        self.entries.remove(&first_key)
    }

    pub fn drain_until(&mut self, max_tick: u64) -> Vec<DispatchedUmpEvent> {
        let ready_keys: Vec<(u64, u64)> = self
            .entries
            .keys()
            .copied()
            .take_while(|(tick, _)| *tick <= max_tick)
            .collect();
        let mut drained = Vec::with_capacity(ready_keys.len());
        for key in ready_keys {
            if let Some(event) = self.entries.remove(&key) {
                drained.push(event);
            }
        }
        drained
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MalformedPacketStats {
    pub truncated_packets: u64,
    pub invalid_message_type: u64,
    pub invalid_status_byte: u64,
    pub out_of_range_field: u64,
    pub orphan_jr_timestamp: u64,
    pub dropped_queue_full: u64,
}

impl MalformedPacketStats {
    pub fn total_errors(&self) -> u64 {
        self.truncated_packets
            + self.invalid_message_type
            + self.invalid_status_byte
            + self.out_of_range_field
            + self.orphan_jr_timestamp
            + self.dropped_queue_full
    }

    fn record(&mut self, error: &UmpError) {
        match error {
            UmpError::TruncatedPacket { .. } => self.truncated_packets += 1,
            UmpError::UnsupportedMessageType(_) => self.invalid_message_type += 1,
            UmpError::InvalidUtilityStatus(_)
            | UmpError::InvalidSystemStatus(_)
            | UmpError::InvalidChannelVoiceStatus(_)
            | UmpError::InvalidData128Status(_) => self.invalid_status_byte += 1,
            UmpError::GroupOutOfRange(_)
            | UmpError::ChannelOutOfRange(_)
            | UmpError::SevenBitOutOfRange(_)
            | UmpError::FourteenBitOutOfRange(_)
            | UmpError::Data128ByteCountOutOfRange(_) => self.out_of_range_field += 1,
            UmpError::OrphanJrTimestamp { .. } => self.orphan_jr_timestamp += 1,
            UmpError::QueueCapacityExceeded { .. } => self.dropped_queue_full += 1,
            UmpError::CannotDownscalePerNoteMessage => {}
        }
    }
}

#[derive(Clone, Debug)]
pub struct UmpPacketDispatcher {
    routing_table: GroupRoutingTable,
    clock_tracker: JrClockTracker,
    queue: JrEventQueue,
    per_note_states: BTreeMap<PerNoteKey, PerNoteState>,
    stats: MalformedPacketStats,
    auto_upscale_midi1: bool,
    pending_jr_timestamp: Option<u16>,
    next_sequence_no: u64,
}

impl UmpPacketDispatcher {
    pub fn new(queue_capacity: usize, auto_upscale_midi1: bool) -> Self {
        Self {
            routing_table: GroupRoutingTable::new(),
            clock_tracker: JrClockTracker::new(),
            queue: JrEventQueue::new(queue_capacity),
            per_note_states: BTreeMap::new(),
            stats: MalformedPacketStats::default(),
            auto_upscale_midi1,
            pending_jr_timestamp: None,
            next_sequence_no: 0,
        }
    }

    pub fn routing_table_mut(&mut self) -> &mut GroupRoutingTable {
        &mut self.routing_table
    }

    pub fn routing_table(&self) -> &GroupRoutingTable {
        &self.routing_table
    }

    pub fn per_note_state(&self, key: PerNoteKey) -> Option<&PerNoteState> {
        self.per_note_states.get(&key)
    }

    pub fn stats(&self) -> &MalformedPacketStats {
        &self.stats
    }

    pub fn queued_len(&self) -> usize {
        self.queue.len()
    }

    pub fn drain_ready_events(&mut self, max_tick: u64) -> Vec<DispatchedUmpEvent> {
        self.queue.drain_until(max_tick)
    }

    pub fn pop_next_event(&mut self) -> Option<DispatchedUmpEvent> {
        self.queue.pop_next()
    }

    pub fn ingest_words(&mut self, words: &[u32]) -> Result<usize, UmpError> {
        let mut decoder = UmpStreamDecoder::new(words);
        let mut dispatched_count = 0usize;
        while let Some(view) = match decoder.next_packet() {
            Ok(opt) => opt,
            Err(err) => {
                self.stats.record(&err);
                return Err(err);
            }
        } {
            let decoded = match view.decode() {
                Ok(msg) => msg,
                Err(err) => {
                    self.stats.record(&err);
                    return Err(err);
                }
            };
            match decoded {
                UmpDecodedMessage::Utility(utility) => {
                    self.handle_utility(utility)?;
                }
                UmpDecodedMessage::System(sys) => {
                    let jr_tick = self.consume_event_tick();
                    let targets = self.routing_table.resolve_group_targets(sys.group)?;
                    self.enqueue_event(jr_tick, targets, OwnedUmpPayload::System(sys))?;
                    dispatched_count += 1;
                }
                UmpDecodedMessage::Midi1ChannelVoice(m1) => {
                    let jr_tick = self.consume_event_tick();
                    let endpoint = EndpointKey::new(m1.group, m1.channel)?;
                    let targets = self.routing_table.resolve_targets(endpoint);
                    if self.auto_upscale_midi1 {
                        let m2 = upscale_midi1_to_midi2(m1)?;
                        self.apply_midi2_per_note_state(m2)?;
                        self.enqueue_event(
                            jr_tick,
                            targets,
                            OwnedUmpPayload::Midi2ChannelVoice(m2),
                        )?;
                    } else {
                        self.enqueue_event(
                            jr_tick,
                            targets,
                            OwnedUmpPayload::Midi1ChannelVoice(m1),
                        )?;
                    }
                    dispatched_count += 1;
                }
                UmpDecodedMessage::Midi2ChannelVoice(m2) => {
                    let jr_tick = self.consume_event_tick();
                    let endpoint = EndpointKey::new(m2.group, m2.channel)?;
                    let targets = self.routing_table.resolve_targets(endpoint);
                    self.apply_midi2_per_note_state(m2)?;
                    self.enqueue_event(jr_tick, targets, OwnedUmpPayload::Midi2ChannelVoice(m2))?;
                    dispatched_count += 1;
                }
                UmpDecodedMessage::Data128(d128) => {
                    let jr_tick = self.consume_event_tick();
                    let targets = self.routing_table.resolve_group_targets(d128.group)?;
                    let payload = OwnedUmpPayload::Data128 {
                        group: d128.group,
                        status: d128.status,
                        stream_id: d128.stream_id,
                        payload: d128.extract_payload(),
                    };
                    self.enqueue_event(jr_tick, targets, payload)?;
                    dispatched_count += 1;
                }
                UmpDecodedMessage::Data64(_) => {
                    let _ = self.consume_event_tick();
                }
            }
        }
        if let Some(timestamp_16) = self.pending_jr_timestamp.take() {
            let err = UmpError::OrphanJrTimestamp { timestamp_16 };
            self.stats.record(&err);
            return Err(err);
        }
        Ok(dispatched_count)
    }

    fn handle_utility(&mut self, utility: UtilityMessage) -> Result<(), UmpError> {
        match utility {
            UtilityMessage::Noop
            | UtilityMessage::DeltaClockstampTpqn { .. }
            | UtilityMessage::DeltaClockstamp { .. } => Ok(()),
            UtilityMessage::JrClock { timestamp_16 } => {
                self.clock_tracker.observe_raw_16(timestamp_16);
                Ok(())
            }
            UtilityMessage::JrTimestamp { timestamp_16 } => {
                if let Some(prev) = self.pending_jr_timestamp.replace(timestamp_16) {
                    let err = UmpError::OrphanJrTimestamp { timestamp_16: prev };
                    self.stats.record(&err);
                    return Err(err);
                }
                Ok(())
            }
        }
    }

    fn consume_event_tick(&mut self) -> u64 {
        if let Some(raw_16) = self.pending_jr_timestamp.take() {
            self.clock_tracker.observe_raw_16(raw_16)
        } else {
            self.clock_tracker.latest_tick()
        }
    }

    fn enqueue_event(
        &mut self,
        jr_tick: u64,
        targets: Vec<RouteTargetId>,
        payload: OwnedUmpPayload,
    ) -> Result<(), UmpError> {
        let sequence_no = self.next_sequence_no;
        self.next_sequence_no = self.next_sequence_no.saturating_add(1);
        let event = DispatchedUmpEvent {
            jr_tick,
            sequence_no,
            targets,
            payload,
        };
        if let Err(err) = self.queue.push(event) {
            self.stats.record(&err);
            return Err(err);
        }
        Ok(())
    }

    fn apply_midi2_per_note_state(
        &mut self,
        msg: Midi2ChannelVoiceMessage,
    ) -> Result<(), UmpError> {
        match msg.kind {
            Midi2VoiceKind::NoteOn {
                note,
                attribute_type,
                velocity_16,
                attribute_data,
            } => {
                let key = PerNoteKey::new(msg.group, msg.channel, note)?;
                let state = self.per_note_states.entry(key).or_default();
                state.active = true;
                state.velocity_16 = velocity_16;
                state.attribute_type = attribute_type;
                state.attribute_data = attribute_data;
                state.detached_controllers = false;
            }
            Midi2VoiceKind::NoteOff {
                note,
                attribute_type,
                velocity_16,
                attribute_data,
            } => {
                let key = PerNoteKey::new(msg.group, msg.channel, note)?;
                let state = self.per_note_states.entry(key).or_default();
                state.active = false;
                state.velocity_16 = velocity_16;
                state.attribute_type = attribute_type;
                state.attribute_data = attribute_data;
            }
            Midi2VoiceKind::PerNotePitchBend { note, value_32 } => {
                let key = PerNoteKey::new(msg.group, msg.channel, note)?;
                let state = self.per_note_states.entry(key).or_default();
                if !state.detached_controllers {
                    state.pitch_bend_32 = value_32;
                }
            }
            Midi2VoiceKind::PolyPressure { note, pressure_32 } => {
                let key = PerNoteKey::new(msg.group, msg.channel, note)?;
                let state = self.per_note_states.entry(key).or_default();
                state.poly_pressure_32 = pressure_32;
            }
            Midi2VoiceKind::RegisteredPerNoteController {
                note,
                index,
                value_32,
            } => {
                let key = PerNoteKey::new(msg.group, msg.channel, note)?;
                let state = self.per_note_states.entry(key).or_default();
                if !state.detached_controllers {
                    state.registered_controllers.insert(index, value_32);
                }
            }
            Midi2VoiceKind::AssignablePerNoteController {
                note,
                index,
                value_32,
            } => {
                let key = PerNoteKey::new(msg.group, msg.channel, note)?;
                let state = self.per_note_states.entry(key).or_default();
                if !state.detached_controllers {
                    state.assignable_controllers.insert(index, value_32);
                }
            }
            Midi2VoiceKind::PerNoteManagement {
                note,
                detach_controllers,
                reset_controllers,
            } => {
                let key = PerNoteKey::new(msg.group, msg.channel, note)?;
                let state = self.per_note_states.entry(key).or_default();
                if detach_controllers {
                    state.detached_controllers = true;
                }
                if reset_controllers {
                    state.pitch_bend_32 = CENTER_THIRTY_TWO_BIT;
                    state.registered_controllers.clear();
                    state.assignable_controllers.clear();
                }
            }
            Midi2VoiceKind::RegisteredController { .. }
            | Midi2VoiceKind::AssignableController { .. }
            | Midi2VoiceKind::RelativeRegisteredController { .. }
            | Midi2VoiceKind::RelativeAssignableController { .. }
            | Midi2VoiceKind::ControlChange { .. }
            | Midi2VoiceKind::ProgramChange { .. }
            | Midi2VoiceKind::ChannelPressure { .. }
            | Midi2VoiceKind::PitchBend { .. } => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
