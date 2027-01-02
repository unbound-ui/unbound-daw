use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const AU_EVENT_SAMPLE_TIME_IMMEDIATE: i64 = -4_294_967_296;
const DEFAULT_MAX_FRAME_COUNT: u32 = 4_096;
const DEFAULT_MAX_PACKETS: usize = 4_096;
const DEFAULT_MAX_WORDS_PER_PACKET: usize = 64;
const HARD_MAX_WORDS_PER_PACKET: usize = 64;
const DEFAULT_MAX_TOTAL_WORDS: usize = 16_384;
const MAX_UMP_GROUP: u8 = 15;
const SYSEX7_MAX_DATA_BYTES: u8 = 6;
const SYSEX8_MAX_DATA_BYTES: u8 = 13;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiProtocolId {
    Midi1_0,
    Midi2_0,
    Unknown(u32),
}

impl MidiProtocolId {
    pub fn from_raw(raw: u32) -> Result<Self, AuV3MidiError> {
        match raw {
            1 => Ok(Self::Midi1_0),
            2 => Ok(Self::Midi2_0),
            other => Err(AuV3MidiError::UnknownProtocol { raw: other }),
        }
    }

    pub fn raw(self) -> u32 {
        match self {
            Self::Midi1_0 => 1,
            Self::Midi2_0 => 2,
            Self::Unknown(value) => value,
        }
    }

    pub fn allows_midi2_channel_voice(self) -> bool {
        matches!(self, Self::Midi2_0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UmpMessageType {
    Utility,
    System,
    Midi1ChannelVoice,
    Data64,
    Midi2ChannelVoice,
    Data128,
    Reserved32(u8),
    Reserved64(u8),
    Reserved96(u8),
    FlexData,
    Reserved128(u8),
    Stream,
}

impl UmpMessageType {
    pub fn from_type_nibble(nibble: u8) -> Self {
        match nibble & 0x0F {
            0x0 => Self::Utility,
            0x1 => Self::System,
            0x2 => Self::Midi1ChannelVoice,
            0x3 => Self::Data64,
            0x4 => Self::Midi2ChannelVoice,
            0x5 => Self::Data128,
            0x6 => Self::Reserved32(0x6),
            0x7 => Self::Reserved32(0x7),
            0x8 => Self::Reserved64(0x8),
            0x9 => Self::Reserved64(0x9),
            0xA => Self::Reserved64(0xA),
            0xB => Self::Reserved96(0xB),
            0xC => Self::Reserved96(0xC),
            0xD => Self::FlexData,
            0xE => Self::Reserved128(0xE),
            _ => Self::Stream,
        }
    }

    pub fn from_word(word0: u32) -> Self {
        Self::from_type_nibble(((word0 >> 28) & 0x0F) as u8)
    }

    pub fn type_nibble(self) -> u8 {
        match self {
            Self::Utility => 0x0,
            Self::System => 0x1,
            Self::Midi1ChannelVoice => 0x2,
            Self::Data64 => 0x3,
            Self::Midi2ChannelVoice => 0x4,
            Self::Data128 => 0x5,
            Self::Reserved32(value) => value,
            Self::Reserved64(value) => value,
            Self::Reserved96(value) => value,
            Self::FlexData => 0xD,
            Self::Reserved128(value) => value,
            Self::Stream => 0xF,
        }
    }

    pub fn word_count(self) -> usize {
        match self {
            Self::Utility | Self::System | Self::Midi1ChannelVoice | Self::Reserved32(_) => 1,
            Self::Data64 | Self::Midi2ChannelVoice | Self::Reserved64(_) => 2,
            Self::Reserved96(_) => 3,
            Self::Data128 | Self::FlexData | Self::Reserved128(_) | Self::Stream => 4,
        }
    }

    pub fn is_reserved(self) -> bool {
        matches!(
            self,
            Self::Reserved32(_) | Self::Reserved64(_) | Self::Reserved96(_) | Self::Reserved128(_)
        )
    }

    pub fn has_group_nibble(self) -> bool {
        matches!(
            self,
            Self::Utility
                | Self::System
                | Self::Midi1ChannelVoice
                | Self::Data64
                | Self::Midi2ChannelVoice
                | Self::Data128
                | Self::FlexData
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuV3MidiLimits {
    pub max_frame_count: u32,
    pub max_packets: usize,
    pub max_words_per_packet: usize,
    pub max_total_words: usize,
    pub allow_immediate_timestamp: bool,
    pub require_strict_monotonic: bool,
    pub allow_reserved_message_types: bool,
    pub enforce_sysex_framing: bool,
    pub enforce_protocol_match: bool,
    pub enabled_groups: Option<BTreeSet<u8>>,
}

impl Default for AuV3MidiLimits {
    fn default() -> Self {
        Self {
            max_frame_count: DEFAULT_MAX_FRAME_COUNT,
            max_packets: DEFAULT_MAX_PACKETS,
            max_words_per_packet: DEFAULT_MAX_WORDS_PER_PACKET,
            max_total_words: DEFAULT_MAX_TOTAL_WORDS,
            allow_immediate_timestamp: true,
            require_strict_monotonic: false,
            allow_reserved_message_types: false,
            enforce_sysex_framing: true,
            enforce_protocol_match: true,
            enabled_groups: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiEventPacketSpec {
    pub timestamp: i64,
    pub words: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiEventListSpec {
    pub protocol: MidiProtocolId,
    pub packets: Vec<MidiEventPacketSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketSummary {
    pub packet_index: usize,
    pub timestamp: i64,
    pub message_count: usize,
    pub word_count: usize,
    pub is_immediate: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub protocol: MidiProtocolId,
    pub total_packets: usize,
    pub total_words: usize,
    pub total_messages: usize,
    pub immediate_packets: usize,
    pub min_sample_offset: Option<i64>,
    pub max_sample_offset: Option<i64>,
    pub message_type_counts: BTreeMap<u8, usize>,
    pub group_counts: BTreeMap<u8, usize>,
    pub packet_summaries: Vec<PacketSummary>,
    pub sysex7_completed_count: usize,
    pub sysex8_completed_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuV3MidiError {
    InvalidMaxFrameCount {
        value: u32,
    },
    InvalidPacketLimit {
        value: usize,
    },
    InvalidWordsPerPacketLimit {
        value: usize,
    },
    InvalidTotalWordsLimit {
        value: usize,
    },
    InvalidGroupId {
        group: u8,
    },
    UnknownProtocol {
        raw: u32,
    },
    PacketCountExceeded {
        actual: usize,
        max: usize,
    },
    EmptyPacketWords {
        packet_index: usize,
    },
    PacketWordsExceeded {
        packet_index: usize,
        actual: usize,
        max: usize,
    },
    TotalWordsExceeded {
        actual: usize,
        max: usize,
    },
    ImmediateTimestampDisallowed {
        packet_index: usize,
    },
    ImmediateAfterSampled {
        packet_index: usize,
        previous: i64,
    },
    TimestampOutOfRange {
        packet_index: usize,
        timestamp: i64,
        frame_count: u32,
    },
    TimestampNonMonotonic {
        packet_index: usize,
        previous: i64,
        current: i64,
        strict: bool,
    },
    TruncatedUmpMessage {
        packet_index: usize,
        word_offset: usize,
        message_type: u8,
        required: usize,
        remaining: usize,
    },
    ReservedMessageType {
        packet_index: usize,
        word_offset: usize,
        message_type: u8,
    },
    ProtocolMismatch {
        packet_index: usize,
        word_offset: usize,
        protocol: u32,
        message_type: u8,
    },
    GroupNotAllowed {
        packet_index: usize,
        word_offset: usize,
        group: u8,
    },
    InvalidMidi1DataByte {
        packet_index: usize,
        word_offset: usize,
        byte_value: u8,
    },
    InvalidSysEx7PayloadLength {
        packet_index: usize,
        word_offset: usize,
        status: u8,
        byte_count: u8,
    },
    InvalidSysEx8PayloadLength {
        packet_index: usize,
        word_offset: usize,
        status: u8,
        byte_count: u8,
    },
    UnexpectedSysExContinuation {
        packet_index: usize,
        word_offset: usize,
        group: u8,
        status: u8,
        is_sysex8: bool,
    },
    UnclosedSysExSequence {
        group: u8,
        is_sysex8: bool,
    },
    InvalidChannelValue {
        channel: u8,
    },
    InvalidNoteValue {
        note: u8,
    },
    InvalidVelocityValue {
        velocity: u8,
    },
}

impl fmt::Display for AuV3MidiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMaxFrameCount { value } => {
                write!(f, "渲染块最大采样帧数无效：{value}，必须大于 0")
            }
            Self::InvalidPacketLimit { value } => {
                write!(f, "事件包数量上限无效：{value}，必须大于 0")
            }
            Self::InvalidWordsPerPacketLimit { value } => {
                write!(
                    f,
                    "单包字数上限无效：{value}，必须在 1 到 {HARD_MAX_WORDS_PER_PACKET} 之间"
                )
            }
            Self::InvalidTotalWordsLimit { value } => {
                write!(f, "总字数上限无效：{value}，必须大于 0")
            }
            Self::InvalidGroupId { group } => {
                write!(
                    f,
                    "UMP 组编号越界：{group}，合法范围为 0 到 {MAX_UMP_GROUP}"
                )
            }
            Self::UnknownProtocol { raw } => {
                write!(
                    f,
                    "未知的 MIDI 协议标识：{raw}，仅支持 1（MIDI 1.0）或 2（MIDI 2.0）"
                )
            }
            Self::PacketCountExceeded { actual, max } => {
                write!(f, "事件包总数超出上限：实际 {actual}，上限 {max}")
            }
            Self::EmptyPacketWords { packet_index } => {
                write!(
                    f,
                    "第 {packet_index} 个事件包数据为空，至少需要 1 个 32 位字"
                )
            }
            Self::PacketWordsExceeded {
                packet_index,
                actual,
                max,
            } => {
                write!(
                    f,
                    "第 {packet_index} 个事件包字数超出上限：实际 {actual}，上限 {max}"
                )
            }
            Self::TotalWordsExceeded { actual, max } => {
                write!(f, "事件列表总字数超出上限：实际 {actual}，上限 {max}")
            }
            Self::ImmediateTimestampDisallowed { packet_index } => {
                write!(
                    f,
                    "第 {packet_index} 个事件包使用了立即时间戳，但当前策略禁止"
                )
            }
            Self::ImmediateAfterSampled {
                packet_index,
                previous,
            } => {
                write!(
                    f,
                    "第 {packet_index} 个事件包在采样偏移 {previous} 之后出现立即时间戳，违反单调顺序"
                )
            }
            Self::TimestampOutOfRange {
                packet_index,
                timestamp,
                frame_count,
            } => {
                write!(
                    f,
                    "第 {packet_index} 个事件包采样偏移越界：{timestamp}，合法范围为 0 到 {}",
                    i64::from(*frame_count).saturating_sub(1)
                )
            }
            Self::TimestampNonMonotonic {
                packet_index,
                previous,
                current,
                strict,
            } => {
                if *strict {
                    write!(
                        f,
                        "第 {packet_index} 个事件包采样偏移未严格递增：前值 {previous}，当前值 {current}"
                    )
                } else {
                    write!(
                        f,
                        "第 {packet_index} 个事件包采样偏移出现回退：前值 {previous}，当前值 {current}"
                    )
                }
            }
            Self::TruncatedUmpMessage {
                packet_index,
                word_offset,
                message_type,
                required,
                remaining,
            } => {
                write!(
                    f,
                    "第 {packet_index} 个事件包偏移 {word_offset} 处 UMP 消息被截断：类型 0x{message_type:X} 需要 {required} 字，仅剩 {remaining} 字"
                )
            }
            Self::ReservedMessageType {
                packet_index,
                word_offset,
                message_type,
            } => {
                write!(
                    f,
                    "第 {packet_index} 个事件包偏移 {word_offset} 处出现保留的 UMP 消息类型：0x{message_type:X}"
                )
            }
            Self::ProtocolMismatch {
                packet_index,
                word_offset,
                protocol,
                message_type,
            } => {
                write!(
                    f,
                    "第 {packet_index} 个事件包偏移 {word_offset} 处协议不匹配：协议 {protocol} 不允许消息类型 0x{message_type:X}"
                )
            }
            Self::GroupNotAllowed {
                packet_index,
                word_offset,
                group,
            } => {
                write!(
                    f,
                    "第 {packet_index} 个事件包偏移 {word_offset} 处 UMP 组编号 {group} 未被允许"
                )
            }
            Self::InvalidMidi1DataByte {
                packet_index,
                word_offset,
                byte_value,
            } => {
                write!(
                    f,
                    "第 {packet_index} 个事件包偏移 {word_offset} 处 MIDI 1.0 数据字节非法：0x{byte_value:02X}，最高位必须为 0"
                )
            }
            Self::InvalidSysEx7PayloadLength {
                packet_index,
                word_offset,
                status,
                byte_count,
            } => {
                write!(
                    f,
                    "第 {packet_index} 个事件包偏移 {word_offset} 处 SysEx7 载荷无效：状态 {status}，字节数 {byte_count}"
                )
            }
            Self::InvalidSysEx8PayloadLength {
                packet_index,
                word_offset,
                status,
                byte_count,
            } => {
                write!(
                    f,
                    "第 {packet_index} 个事件包偏移 {word_offset} 处 SysEx8 载荷无效：状态 {status}，字节数 {byte_count}"
                )
            }
            Self::UnexpectedSysExContinuation {
                packet_index,
                word_offset,
                group,
                status,
                is_sysex8,
            } => {
                let kind = if *is_sysex8 { "SysEx8" } else { "SysEx7" };
                write!(
                    f,
                    "第 {packet_index} 个事件包偏移 {word_offset} 处 {kind} 分片顺序异常：组 {group}，状态 {status}"
                )
            }
            Self::UnclosedSysExSequence { group, is_sysex8 } => {
                let kind = if *is_sysex8 { "SysEx8" } else { "SysEx7" };
                write!(f, "事件列表结束时组 {group} 上存在未闭合的 {kind} 序列")
            }
            Self::InvalidChannelValue { channel } => {
                write!(f, "MIDI 通道编号越界：{channel}，合法范围为 0 到 15")
            }
            Self::InvalidNoteValue { note } => {
                write!(f, "MIDI 音符编号越界：{note}，合法范围为 0 到 127")
            }
            Self::InvalidVelocityValue { velocity } => {
                write!(f, "MIDI 力度值越界：{velocity}，合法范围为 0 到 127")
            }
        }
    }
}

impl std::error::Error for AuV3MidiError {}

pub fn au_event_sample_time_immediate() -> i64 {
    AU_EVENT_SAMPLE_TIME_IMMEDIATE
}

pub fn is_immediate_timestamp(timestamp: i64) -> bool {
    timestamp == AU_EVENT_SAMPLE_TIME_IMMEDIATE
}

pub fn ump_word_count_for_type(message_type: u8) -> Option<usize> {
    if message_type > 0x0F {
        return None;
    }
    Some(UmpMessageType::from_type_nibble(message_type).word_count())
}

pub fn encode_midi1_note_on(
    group: u8,
    channel: u8,
    note: u8,
    velocity: u8,
) -> Result<u32, AuV3MidiError> {
    if group > MAX_UMP_GROUP {
        return Err(AuV3MidiError::InvalidGroupId { group });
    }
    if channel > 15 {
        return Err(AuV3MidiError::InvalidChannelValue { channel });
    }
    if note > 127 {
        return Err(AuV3MidiError::InvalidNoteValue { note });
    }
    if velocity > 127 {
        return Err(AuV3MidiError::InvalidVelocityValue { velocity });
    }
    Ok((0x2_u32 << 28)
        | (u32::from(group) << 24)
        | (0x90_u32 << 16)
        | (u32::from(channel) << 16)
        | (u32::from(note) << 8)
        | u32::from(velocity))
}

pub fn encode_midi2_note_on(
    group: u8,
    channel: u8,
    note: u8,
    velocity_u16: u16,
) -> Result<[u32; 2], AuV3MidiError> {
    if group > MAX_UMP_GROUP {
        return Err(AuV3MidiError::InvalidGroupId { group });
    }
    if channel > 15 {
        return Err(AuV3MidiError::InvalidChannelValue { channel });
    }
    if note > 127 {
        return Err(AuV3MidiError::InvalidNoteValue { note });
    }
    let word0 = (0x4_u32 << 28)
        | (u32::from(group) << 24)
        | (0x90_u32 << 16)
        | (u32::from(channel) << 16)
        | (u32::from(note) << 8);
    let word1 = u32::from(velocity_u16) << 16;
    Ok([word0, word1])
}

pub fn validate_limits(limits: &AuV3MidiLimits) -> Result<(), AuV3MidiError> {
    if limits.max_frame_count == 0 {
        return Err(AuV3MidiError::InvalidMaxFrameCount {
            value: limits.max_frame_count,
        });
    }
    if limits.max_packets == 0 {
        return Err(AuV3MidiError::InvalidPacketLimit {
            value: limits.max_packets,
        });
    }
    if limits.max_words_per_packet == 0 || limits.max_words_per_packet > HARD_MAX_WORDS_PER_PACKET {
        return Err(AuV3MidiError::InvalidWordsPerPacketLimit {
            value: limits.max_words_per_packet,
        });
    }
    if limits.max_total_words == 0 {
        return Err(AuV3MidiError::InvalidTotalWordsLimit {
            value: limits.max_total_words,
        });
    }
    if let Some(groups) = &limits.enabled_groups {
        for &group in groups {
            if group > MAX_UMP_GROUP {
                return Err(AuV3MidiError::InvalidGroupId { group });
            }
        }
    }
    Ok(())
}

pub fn validate_event_list(
    list: &MidiEventListSpec,
    limits: &AuV3MidiLimits,
) -> Result<ValidationReport, AuV3MidiError> {
    validate_limits(limits)?;

    match list.protocol {
        MidiProtocolId::Midi1_0 | MidiProtocolId::Midi2_0 => {}
        MidiProtocolId::Unknown(raw) => return Err(AuV3MidiError::UnknownProtocol { raw }),
    }

    if list.packets.len() > limits.max_packets {
        return Err(AuV3MidiError::PacketCountExceeded {
            actual: list.packets.len(),
            max: limits.max_packets,
        });
    }

    let mut total_words: usize = 0;
    let mut total_messages: usize = 0;
    let mut immediate_packets: usize = 0;
    let mut previous_sampled: Option<i64> = None;
    let mut min_sample_offset: Option<i64> = None;
    let mut max_sample_offset: Option<i64> = None;
    let mut message_type_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut group_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut packet_summaries: Vec<PacketSummary> = Vec::with_capacity(list.packets.len());
    let mut open_sysex7: BTreeSet<u8> = BTreeSet::new();
    let mut open_sysex8: BTreeSet<u8> = BTreeSet::new();
    let mut sysex7_completed_count: usize = 0;
    let mut sysex8_completed_count: usize = 0;

    let max_frame_i64 = i64::from(limits.max_frame_count);

    for (packet_index, packet) in list.packets.iter().enumerate() {
        let is_immediate = is_immediate_timestamp(packet.timestamp);
        if is_immediate {
            if !limits.allow_immediate_timestamp {
                return Err(AuV3MidiError::ImmediateTimestampDisallowed { packet_index });
            }
            if let Some(previous) = previous_sampled {
                return Err(AuV3MidiError::ImmediateAfterSampled {
                    packet_index,
                    previous,
                });
            }
            immediate_packets = immediate_packets.saturating_add(1);
        } else {
            if packet.timestamp < 0 || packet.timestamp >= max_frame_i64 {
                return Err(AuV3MidiError::TimestampOutOfRange {
                    packet_index,
                    timestamp: packet.timestamp,
                    frame_count: limits.max_frame_count,
                });
            }
            if let Some(previous) = previous_sampled {
                let ordered = if limits.require_strict_monotonic {
                    packet.timestamp > previous
                } else {
                    packet.timestamp >= previous
                };
                if !ordered {
                    return Err(AuV3MidiError::TimestampNonMonotonic {
                        packet_index,
                        previous,
                        current: packet.timestamp,
                        strict: limits.require_strict_monotonic,
                    });
                }
            }
            previous_sampled = Some(packet.timestamp);
            min_sample_offset = match min_sample_offset {
                Some(current_min) if current_min <= packet.timestamp => Some(current_min),
                _ => Some(packet.timestamp),
            };
            max_sample_offset = match max_sample_offset {
                Some(current_max) if current_max >= packet.timestamp => Some(current_max),
                _ => Some(packet.timestamp),
            };
        }

        if packet.words.is_empty() {
            return Err(AuV3MidiError::EmptyPacketWords { packet_index });
        }
        if packet.words.len() > limits.max_words_per_packet {
            return Err(AuV3MidiError::PacketWordsExceeded {
                packet_index,
                actual: packet.words.len(),
                max: limits.max_words_per_packet,
            });
        }
        total_words = total_words.saturating_add(packet.words.len());
        if total_words > limits.max_total_words {
            return Err(AuV3MidiError::TotalWordsExceeded {
                actual: total_words,
                max: limits.max_total_words,
            });
        }

        let mut word_offset: usize = 0;
        let mut packet_messages: usize = 0;

        while word_offset < packet.words.len() {
            let word0 = packet.words[word_offset];
            let msg_type = UmpMessageType::from_word(word0);
            let type_nibble = msg_type.type_nibble();
            let required = msg_type.word_count();
            let remaining = packet.words.len().saturating_sub(word_offset);

            if remaining < required {
                return Err(AuV3MidiError::TruncatedUmpMessage {
                    packet_index,
                    word_offset,
                    message_type: type_nibble,
                    required,
                    remaining,
                });
            }

            if msg_type.is_reserved() && !limits.allow_reserved_message_types {
                return Err(AuV3MidiError::ReservedMessageType {
                    packet_index,
                    word_offset,
                    message_type: type_nibble,
                });
            }

            if limits.enforce_protocol_match
                && msg_type == UmpMessageType::Midi2ChannelVoice
                && !list.protocol.allows_midi2_channel_voice()
            {
                return Err(AuV3MidiError::ProtocolMismatch {
                    packet_index,
                    word_offset,
                    protocol: list.protocol.raw(),
                    message_type: type_nibble,
                });
            }

            if msg_type.has_group_nibble() {
                let group = ((word0 >> 24) & 0x0F) as u8;
                if let Some(allowed) = &limits.enabled_groups
                    && !allowed.contains(&group)
                {
                    return Err(AuV3MidiError::GroupNotAllowed {
                        packet_index,
                        word_offset,
                        group,
                    });
                }
                let entry = group_counts.entry(group).or_insert(0);
                *entry = entry.saturating_add(1);

                match msg_type {
                    UmpMessageType::Midi1ChannelVoice => {
                        validate_midi1_data_bytes(packet_index, word_offset, word0)?;
                    }
                    UmpMessageType::Data64 => {
                        let status = ((word0 >> 20) & 0x0F) as u8;
                        let byte_count = ((word0 >> 16) & 0x0F) as u8;
                        if status > 3 || byte_count > SYSEX7_MAX_DATA_BYTES {
                            return Err(AuV3MidiError::InvalidSysEx7PayloadLength {
                                packet_index,
                                word_offset,
                                status,
                                byte_count,
                            });
                        }
                        if limits.enforce_sysex_framing {
                            let completed = update_sysex_state(
                                &mut open_sysex7,
                                packet_index,
                                word_offset,
                                group,
                                status,
                                false,
                            )?;
                            if completed {
                                sysex7_completed_count = sysex7_completed_count.saturating_add(1);
                            }
                        }
                    }
                    UmpMessageType::Data128 => {
                        let status = ((word0 >> 20) & 0x0F) as u8;
                        let byte_count = ((word0 >> 16) & 0x0F) as u8;
                        if status <= 3 {
                            if byte_count > SYSEX8_MAX_DATA_BYTES {
                                return Err(AuV3MidiError::InvalidSysEx8PayloadLength {
                                    packet_index,
                                    word_offset,
                                    status,
                                    byte_count,
                                });
                            }
                            if limits.enforce_sysex_framing {
                                let completed = update_sysex_state(
                                    &mut open_sysex8,
                                    packet_index,
                                    word_offset,
                                    group,
                                    status,
                                    true,
                                )?;
                                if completed {
                                    sysex8_completed_count =
                                        sysex8_completed_count.saturating_add(1);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }

            let count_entry = message_type_counts.entry(type_nibble).or_insert(0);
            *count_entry = count_entry.saturating_add(1);
            packet_messages = packet_messages.saturating_add(1);
            total_messages = total_messages.saturating_add(1);
            word_offset = word_offset.saturating_add(required);
        }

        packet_summaries.push(PacketSummary {
            packet_index,
            timestamp: packet.timestamp,
            message_count: packet_messages,
            word_count: packet.words.len(),
            is_immediate,
        });
    }

    if limits.enforce_sysex_framing {
        if let Some(&group) = open_sysex7.iter().next() {
            return Err(AuV3MidiError::UnclosedSysExSequence {
                group,
                is_sysex8: false,
            });
        }
        if let Some(&group) = open_sysex8.iter().next() {
            return Err(AuV3MidiError::UnclosedSysExSequence {
                group,
                is_sysex8: true,
            });
        }
    }

    Ok(ValidationReport {
        protocol: list.protocol,
        total_packets: list.packets.len(),
        total_words,
        total_messages,
        immediate_packets,
        min_sample_offset,
        max_sample_offset,
        message_type_counts,
        group_counts,
        packet_summaries,
        sysex7_completed_count,
        sysex8_completed_count,
    })
}

fn validate_midi1_data_bytes(
    packet_index: usize,
    word_offset: usize,
    word0: u32,
) -> Result<(), AuV3MidiError> {
    let status = ((word0 >> 16) & 0xFF) as u8;
    let data1 = ((word0 >> 8) & 0xFF) as u8;
    let data2 = (word0 & 0xFF) as u8;
    if data1 > 0x7F {
        return Err(AuV3MidiError::InvalidMidi1DataByte {
            packet_index,
            word_offset,
            byte_value: data1,
        });
    }
    let has_two_data_bytes = !matches!(status & 0xF0, 0xC0 | 0xD0);
    if has_two_data_bytes && data2 > 0x7F {
        return Err(AuV3MidiError::InvalidMidi1DataByte {
            packet_index,
            word_offset,
            byte_value: data2,
        });
    }
    Ok(())
}

fn update_sysex_state(
    open_groups: &mut BTreeSet<u8>,
    packet_index: usize,
    word_offset: usize,
    group: u8,
    status: u8,
    is_sysex8: bool,
) -> Result<bool, AuV3MidiError> {
    match status {
        0 => {
            if open_groups.contains(&group) {
                return Err(AuV3MidiError::UnexpectedSysExContinuation {
                    packet_index,
                    word_offset,
                    group,
                    status,
                    is_sysex8,
                });
            }
            Ok(true)
        }
        1 => {
            if !open_groups.insert(group) {
                return Err(AuV3MidiError::UnexpectedSysExContinuation {
                    packet_index,
                    word_offset,
                    group,
                    status,
                    is_sysex8,
                });
            }
            Ok(false)
        }
        2 => {
            if !open_groups.contains(&group) {
                return Err(AuV3MidiError::UnexpectedSysExContinuation {
                    packet_index,
                    word_offset,
                    group,
                    status,
                    is_sysex8,
                });
            }
            Ok(false)
        }
        3 => {
            if !open_groups.remove(&group) {
                return Err(AuV3MidiError::UnexpectedSysExContinuation {
                    packet_index,
                    word_offset,
                    group,
                    status,
                    is_sysex8,
                });
            }
            Ok(true)
        }
        _ => Err(AuV3MidiError::UnexpectedSysExContinuation {
            packet_index,
            word_offset,
            group,
            status,
            is_sysex8,
        }),
    }
}

#[cfg(test)]
mod tests;
