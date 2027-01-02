use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmfSpecError {
    VlqOverflow {
        value: u32,
    },
    VlqTruncated {
        offset: usize,
    },
    VlqTooLong {
        offset: usize,
        bytes: usize,
    },
    VlqNonCanonical {
        offset: usize,
    },
    UnexpectedEndOfTrack {
        offset: usize,
    },
    InvalidHeader {
        reason: &'static str,
    },
    InvalidDivision {
        raw: u16,
    },
    InvalidFormat {
        raw: u16,
    },
    InvalidTrackChunk {
        track_index: usize,
        reason: &'static str,
    },
    InvalidStatusByte {
        status: u8,
        offset: usize,
    },
    RunningStatusUnavailable {
        offset: usize,
    },
    ChannelOutOfRange {
        channel: u8,
    },
    DataByteOutOfRange {
        byte: u8,
        offset: usize,
    },
    EventPayloadInvalid {
        reason: &'static str,
    },
    Type0TrackCountMismatch {
        count: usize,
    },
    EmptyTrackList,
    TickOverflow {
        base: u64,
        delta: u64,
    },
    MissingEndOfTrack {
        track_index: usize,
    },
    UnsupportedMetaEvent {
        meta_type: u8,
    },
}

impl fmt::Display for SmfSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VlqOverflow { value } => {
                write!(f, "变长数量超出标准 MIDI 上限：{value}")
            }
            Self::VlqTruncated { offset } => {
                write!(f, "偏移 {offset} 处变长数量字节被截断")
            }
            Self::VlqTooLong { offset, bytes } => {
                write!(f, "偏移 {offset} 处变长数量长度超限：{bytes} 字节")
            }
            Self::VlqNonCanonical { offset } => {
                write!(f, "偏移 {offset} 处变长数量存在非规范前导字节")
            }
            Self::UnexpectedEndOfTrack { offset } => {
                write!(f, "偏移 {offset} 处轨道数据意外结束")
            }
            Self::InvalidHeader { reason } => {
                write!(f, "无效的标准 MIDI 文件头：{reason}")
            }
            Self::InvalidDivision { raw } => {
                write!(f, "无效的时间分度值：0x{raw:04X}")
            }
            Self::InvalidFormat { raw } => {
                write!(f, "不支持的标准 MIDI 文件格式：{raw}")
            }
            Self::InvalidTrackChunk {
                track_index,
                reason,
            } => {
                write!(f, "第 {track_index} 轨数据块无效：{reason}")
            }
            Self::InvalidStatusByte { status, offset } => {
                write!(f, "偏移 {offset} 处状态字节无效：0x{status:02X}")
            }
            Self::RunningStatusUnavailable { offset } => {
                write!(f, "偏移 {offset} 处缺少可用的运行状态字节")
            }
            Self::ChannelOutOfRange { channel } => {
                write!(f, "MIDI 通道号越界：{channel}")
            }
            Self::DataByteOutOfRange { byte, offset } => {
                write!(f, "偏移 {offset} 处数据字节超出 7 位范围：0x{byte:02X}")
            }
            Self::EventPayloadInvalid { reason } => {
                write!(f, "MIDI 事件载荷无效：{reason}")
            }
            Self::Type0TrackCountMismatch { count } => {
                write!(f, "SMF Type 0 文件必须恰好包含 1 条轨道，当前为 {count} 条")
            }
            Self::EmptyTrackList => {
                write!(f, "轨道列表不能为空")
            }
            Self::TickOverflow { base, delta } => {
                write!(f, "累计刻度溢出：{base} + {delta}")
            }
            Self::MissingEndOfTrack { track_index } => {
                write!(f, "第 {track_index} 轨缺少轨道结束元事件")
            }
            Self::UnsupportedMetaEvent { meta_type } => {
                write!(f, "不支持的元事件类型：0x{meta_type:02X}")
            }
        }
    }
}

impl std::error::Error for SmfSpecError {}

const VLQ_MAX_VALUE: u32 = 0x0FFF_FFFF;
const VLQ_MAX_BYTES: usize = 4;
const HEADER_MAGIC: &[u8; 4] = b"MThd";
const TRACK_MAGIC: &[u8; 4] = b"MTrk";
const HEADER_LENGTH: u32 = 6;
const META_TRACK_NAME: u8 = 0x03;
const META_END_OF_TRACK: u8 = 0x2F;
const META_SET_TEMPO: u8 = 0x51;
const META_TIME_SIGNATURE: u8 = 0x58;

pub fn vlq_byte_len(value: u32) -> Result<usize, SmfSpecError> {
    if value > VLQ_MAX_VALUE {
        return Err(SmfSpecError::VlqOverflow { value });
    }
    if value <= 0x7F {
        Ok(1)
    } else if value <= 0x3FFF {
        Ok(2)
    } else if value <= 0x1F_FFFF {
        Ok(3)
    } else {
        Ok(4)
    }
}

pub fn encode_vlq(value: u32, out: &mut Vec<u8>) -> Result<usize, SmfSpecError> {
    let len = vlq_byte_len(value)?;
    let mut buf = [0u8; VLQ_MAX_BYTES];
    let mut idx = VLQ_MAX_BYTES;
    let mut rem = value;
    idx -= 1;
    buf[idx] = (rem & 0x7F) as u8;
    rem >>= 7;
    while rem > 0 {
        idx -= 1;
        buf[idx] = ((rem & 0x7F) as u8) | 0x80;
        rem >>= 7;
    }
    out.extend_from_slice(&buf[idx..VLQ_MAX_BYTES]);
    Ok(len)
}

pub fn encode_vlq_vec(value: u32) -> Result<Vec<u8>, SmfSpecError> {
    let mut out = Vec::with_capacity(VLQ_MAX_BYTES);
    encode_vlq(value, &mut out)?;
    Ok(out)
}

pub fn decode_vlq(input: &[u8], offset: usize) -> Result<(u32, usize), SmfSpecError> {
    let first = *input
        .get(offset)
        .ok_or(SmfSpecError::VlqTruncated { offset })?;
    if first == 0x80 {
        return Err(SmfSpecError::VlqNonCanonical { offset });
    }
    let mut value = 0u32;
    let mut count = 0usize;
    loop {
        let pos = offset + count;
        let byte = *input
            .get(pos)
            .ok_or(SmfSpecError::VlqTruncated { offset: pos })?;
        count += 1;
        if count > VLQ_MAX_BYTES {
            return Err(SmfSpecError::VlqTooLong {
                offset,
                bytes: count,
            });
        }
        value = (value << 7) | u32::from(byte & 0x7F);
        if (byte & 0x80) == 0 {
            return Ok((value, pos + 1));
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmfFormat {
    Type0,
    Type1,
}

impl SmfFormat {
    pub fn as_u16(self) -> u16 {
        match self {
            Self::Type0 => 0,
            Self::Type1 => 1,
        }
    }

    pub fn from_u16(raw: u16) -> Result<Self, SmfSpecError> {
        match raw {
            0 => Ok(Self::Type0),
            1 => Ok(Self::Type1),
            _ => Err(SmfSpecError::InvalidFormat { raw }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmfDivision {
    TicksPerQuarterNote(u16),
    SmpteFrames { fps: i8, ticks_per_frame: u8 },
}

impl SmfDivision {
    pub fn to_raw(self) -> Result<u16, SmfSpecError> {
        match self {
            Self::TicksPerQuarterNote(ppq) => {
                if ppq == 0 || ppq > 0x7FFF {
                    return Err(SmfSpecError::InvalidDivision { raw: ppq });
                }
                Ok(ppq)
            }
            Self::SmpteFrames {
                fps,
                ticks_per_frame,
            } => {
                if !matches!(fps, -24 | -25 | -29 | -30) || ticks_per_frame == 0 {
                    return Err(SmfSpecError::InvalidDivision {
                        raw: u16::from_be_bytes([fps as u8, ticks_per_frame]),
                    });
                }
                Ok(u16::from_be_bytes([fps as u8, ticks_per_frame]))
            }
        }
    }

    pub fn from_raw(raw: u16) -> Result<Self, SmfSpecError> {
        if (raw & 0x8000) == 0 {
            if raw == 0 {
                return Err(SmfSpecError::InvalidDivision { raw });
            }
            Ok(Self::TicksPerQuarterNote(raw))
        } else {
            let bytes = raw.to_be_bytes();
            let fps = bytes[0] as i8;
            let ticks_per_frame = bytes[1];
            if !matches!(fps, -24 | -25 | -29 | -30) || ticks_per_frame == 0 {
                return Err(SmfSpecError::InvalidDivision { raw });
            }
            Ok(Self::SmpteFrames {
                fps,
                ticks_per_frame,
            })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmfHeader {
    pub format: SmfFormat,
    pub track_count: u16,
    pub division: SmfDivision,
}

impl SmfHeader {
    pub fn validate(&self) -> Result<(), SmfSpecError> {
        let _ = self.division.to_raw()?;
        match self.format {
            SmfFormat::Type0 => {
                if self.track_count != 1 {
                    return Err(SmfSpecError::Type0TrackCountMismatch {
                        count: usize::from(self.track_count),
                    });
                }
            }
            SmfFormat::Type1 => {
                if self.track_count == 0 {
                    return Err(SmfSpecError::EmptyTrackList);
                }
            }
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<[u8; 14], SmfSpecError> {
        self.validate()?;
        let mut out = [0u8; 14];
        out[0..4].copy_from_slice(HEADER_MAGIC);
        out[4..8].copy_from_slice(&HEADER_LENGTH.to_be_bytes());
        out[8..10].copy_from_slice(&self.format.as_u16().to_be_bytes());
        out[10..12].copy_from_slice(&self.track_count.to_be_bytes());
        out[12..14].copy_from_slice(&self.division.to_raw()?.to_be_bytes());
        Ok(out)
    }

    pub fn decode(input: &[u8]) -> Result<Self, SmfSpecError> {
        if input.len() < 14 {
            return Err(SmfSpecError::InvalidHeader {
                reason: "头部字节长度不足 14 字节",
            });
        }
        if &input[0..4] != HEADER_MAGIC {
            return Err(SmfSpecError::InvalidHeader {
                reason: "缺少 MThd 文件标识",
            });
        }
        let len = u32::from_be_bytes([input[4], input[5], input[6], input[7]]);
        if len != HEADER_LENGTH {
            return Err(SmfSpecError::InvalidHeader {
                reason: "头部数据长度必须为 6 字节",
            });
        }
        let format_raw = u16::from_be_bytes([input[8], input[9]]);
        let track_count = u16::from_be_bytes([input[10], input[11]]);
        let division_raw = u16::from_be_bytes([input[12], input[13]]);
        let header = Self {
            format: SmfFormat::from_u16(format_raw)?,
            track_count,
            division: SmfDivision::from_raw(division_raw)?,
        };
        header.validate()?;
        Ok(header)
    }
}

fn check_channel(channel: u8) -> Result<(), SmfSpecError> {
    if channel > 15 {
        return Err(SmfSpecError::ChannelOutOfRange { channel });
    }
    Ok(())
}

fn check_data_byte(byte: u8, offset: usize) -> Result<(), SmfSpecError> {
    if byte > 0x7F {
        return Err(SmfSpecError::DataByteOutOfRange { byte, offset });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelMessage {
    NoteOff {
        channel: u8,
        key: u8,
        velocity: u8,
    },
    NoteOn {
        channel: u8,
        key: u8,
        velocity: u8,
    },
    PolyPressure {
        channel: u8,
        key: u8,
        pressure: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    ProgramChange {
        channel: u8,
        program: u8,
    },
    ChannelPressure {
        channel: u8,
        pressure: u8,
    },
    PitchBend {
        channel: u8,
        value: u16,
    },
}

impl ChannelMessage {
    pub fn channel(&self) -> u8 {
        match *self {
            Self::NoteOff { channel, .. }
            | Self::NoteOn { channel, .. }
            | Self::PolyPressure { channel, .. }
            | Self::ControlChange { channel, .. }
            | Self::ProgramChange { channel, .. }
            | Self::ChannelPressure { channel, .. }
            | Self::PitchBend { channel, .. } => channel,
        }
    }

    pub fn status_byte(&self) -> u8 {
        match *self {
            Self::NoteOff { channel, .. } => 0x80 | (channel & 0x0F),
            Self::NoteOn { channel, .. } => 0x90 | (channel & 0x0F),
            Self::PolyPressure { channel, .. } => 0xA0 | (channel & 0x0F),
            Self::ControlChange { channel, .. } => 0xB0 | (channel & 0x0F),
            Self::ProgramChange { channel, .. } => 0xC0 | (channel & 0x0F),
            Self::ChannelPressure { channel, .. } => 0xD0 | (channel & 0x0F),
            Self::PitchBend { channel, .. } => 0xE0 | (channel & 0x0F),
        }
    }

    pub fn validate(&self) -> Result<(), SmfSpecError> {
        match *self {
            Self::NoteOff {
                channel,
                key,
                velocity,
            } => {
                check_channel(channel)?;
                check_data_byte(key, 0)?;
                check_data_byte(velocity, 1)?;
            }
            Self::NoteOn {
                channel,
                key,
                velocity,
            } => {
                check_channel(channel)?;
                check_data_byte(key, 0)?;
                check_data_byte(velocity, 1)?;
            }
            Self::PolyPressure {
                channel,
                key,
                pressure,
            } => {
                check_channel(channel)?;
                check_data_byte(key, 0)?;
                check_data_byte(pressure, 1)?;
            }
            Self::ControlChange {
                channel,
                controller,
                value,
            } => {
                check_channel(channel)?;
                check_data_byte(controller, 0)?;
                check_data_byte(value, 1)?;
            }
            Self::ProgramChange { channel, program } => {
                check_channel(channel)?;
                check_data_byte(program, 0)?;
            }
            Self::ChannelPressure { channel, pressure } => {
                check_channel(channel)?;
                check_data_byte(pressure, 0)?;
            }
            Self::PitchBend { channel, value } => {
                check_channel(channel)?;
                if value > 0x3FFF {
                    return Err(SmfSpecError::EventPayloadInvalid {
                        reason: "弯音值超出 14 位有效范围",
                    });
                }
            }
        }
        Ok(())
    }

    pub fn data_bytes(&self) -> Vec<u8> {
        match *self {
            Self::NoteOff { key, velocity, .. } | Self::NoteOn { key, velocity, .. } => {
                vec![key, velocity]
            }
            Self::PolyPressure { key, pressure, .. } => vec![key, pressure],
            Self::ControlChange {
                controller, value, ..
            } => vec![controller, value],
            Self::ProgramChange { program, .. } => vec![program],
            Self::ChannelPressure { pressure, .. } => vec![pressure],
            Self::PitchBend { value, .. } => {
                let lsb = (value & 0x7F) as u8;
                let msb = ((value >> 7) & 0x7F) as u8;
                vec![lsb, msb]
            }
        }
    }

    pub fn decode(status: u8, input: &[u8], offset: usize) -> Result<(Self, usize), SmfSpecError> {
        let high = status & 0xF0;
        let channel = status & 0x0F;
        let need_two = matches!(high, 0x80 | 0x90 | 0xA0 | 0xB0 | 0xE0);
        let d0 = *input
            .get(offset)
            .ok_or(SmfSpecError::UnexpectedEndOfTrack { offset })?;
        check_data_byte(d0, offset)?;
        if !need_two {
            let msg = match high {
                0xC0 => Self::ProgramChange {
                    channel,
                    program: d0,
                },
                0xD0 => Self::ChannelPressure {
                    channel,
                    pressure: d0,
                },
                _ => {
                    return Err(SmfSpecError::InvalidStatusByte { status, offset });
                }
            };
            return Ok((msg, offset + 1));
        }
        let d1 = *input
            .get(offset + 1)
            .ok_or(SmfSpecError::UnexpectedEndOfTrack { offset: offset + 1 })?;
        check_data_byte(d1, offset + 1)?;
        let msg = match high {
            0x80 => Self::NoteOff {
                channel,
                key: d0,
                velocity: d1,
            },
            0x90 => Self::NoteOn {
                channel,
                key: d0,
                velocity: d1,
            },
            0xA0 => Self::PolyPressure {
                channel,
                key: d0,
                pressure: d1,
            },
            0xB0 => Self::ControlChange {
                channel,
                controller: d0,
                value: d1,
            },
            0xE0 => Self::PitchBend {
                channel,
                value: u16::from(d0) | (u16::from(d1) << 7),
            },
            _ => {
                return Err(SmfSpecError::InvalidStatusByte { status, offset });
            }
        };
        Ok((msg, offset + 2))
    }

    pub fn sort_priority(&self) -> u8 {
        match *self {
            Self::ProgramChange { .. } => 2,
            Self::ControlChange { .. } => 3,
            Self::NoteOff { .. } => 4,
            Self::NoteOn { velocity: 0, .. } => 4,
            Self::NoteOn { .. } => 5,
            Self::PolyPressure { .. } | Self::ChannelPressure { .. } | Self::PitchBend { .. } => 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaEvent {
    TrackName(String),
    SetTempo(u32),
    TimeSignature {
        numerator: u8,
        denominator_power: u8,
        clocks_per_click: u8,
        thirty_seconds_per_quarter: u8,
    },
    EndOfTrack,
    Raw {
        meta_type: u8,
        data: Vec<u8>,
    },
}

impl MetaEvent {
    pub fn meta_type(&self) -> u8 {
        match self {
            Self::TrackName(_) => META_TRACK_NAME,
            Self::SetTempo(_) => META_SET_TEMPO,
            Self::TimeSignature { .. } => META_TIME_SIGNATURE,
            Self::EndOfTrack => META_END_OF_TRACK,
            Self::Raw { meta_type, .. } => *meta_type,
        }
    }

    pub fn is_end_of_track(&self) -> bool {
        matches!(self, Self::EndOfTrack)
    }

    pub fn encode_body(&self) -> Result<Vec<u8>, SmfSpecError> {
        match self {
            Self::TrackName(name) => Ok(name.as_bytes().to_vec()),
            Self::SetTempo(mpq) => {
                if *mpq == 0 || *mpq > 0x00FF_FFFF {
                    return Err(SmfSpecError::EventPayloadInvalid {
                        reason: "速度微秒值超出 24 位有效范围",
                    });
                }
                let bytes = mpq.to_be_bytes();
                Ok(vec![bytes[1], bytes[2], bytes[3]])
            }
            Self::TimeSignature {
                numerator,
                denominator_power,
                clocks_per_click,
                thirty_seconds_per_quarter,
            } => {
                if *numerator == 0 || *clocks_per_click == 0 || *thirty_seconds_per_quarter == 0 {
                    return Err(SmfSpecError::EventPayloadInvalid {
                        reason: "拍号参数不能为零",
                    });
                }
                Ok(vec![
                    *numerator,
                    *denominator_power,
                    *clocks_per_click,
                    *thirty_seconds_per_quarter,
                ])
            }
            Self::EndOfTrack => Ok(Vec::new()),
            Self::Raw { meta_type, data } => {
                if *meta_type > 0x7F {
                    return Err(SmfSpecError::UnsupportedMetaEvent {
                        meta_type: *meta_type,
                    });
                }
                Ok(data.clone())
            }
        }
    }

    pub fn decode_body(meta_type: u8, data: &[u8]) -> Result<Self, SmfSpecError> {
        if meta_type > 0x7F {
            return Err(SmfSpecError::UnsupportedMetaEvent { meta_type });
        }
        match meta_type {
            META_TRACK_NAME => {
                let text = String::from_utf8(data.to_vec()).map_err(|_| {
                    SmfSpecError::EventPayloadInvalid {
                        reason: "轨道名称元事件不是有效的 UTF-8 文本",
                    }
                })?;
                Ok(Self::TrackName(text))
            }
            META_SET_TEMPO => {
                if data.len() != 3 {
                    return Err(SmfSpecError::EventPayloadInvalid {
                        reason: "速度元事件长度必须为 3 字节",
                    });
                }
                let mpq = u32::from_be_bytes([0, data[0], data[1], data[2]]);
                if mpq == 0 {
                    return Err(SmfSpecError::EventPayloadInvalid {
                        reason: "速度元事件微秒值不能为零",
                    });
                }
                Ok(Self::SetTempo(mpq))
            }
            META_TIME_SIGNATURE => {
                if data.len() != 4 {
                    return Err(SmfSpecError::EventPayloadInvalid {
                        reason: "拍号元事件长度必须为 4 字节",
                    });
                }
                if data[0] == 0 || data[2] == 0 || data[3] == 0 {
                    return Err(SmfSpecError::EventPayloadInvalid {
                        reason: "拍号元事件参数不能为零",
                    });
                }
                Ok(Self::TimeSignature {
                    numerator: data[0],
                    denominator_power: data[1],
                    clocks_per_click: data[2],
                    thirty_seconds_per_quarter: data[3],
                })
            }
            META_END_OF_TRACK => {
                if !data.is_empty() {
                    return Err(SmfSpecError::EventPayloadInvalid {
                        reason: "轨道结束元事件必须为空载荷",
                    });
                }
                Ok(Self::EndOfTrack)
            }
            _ => Ok(Self::Raw {
                meta_type,
                data: data.to_vec(),
            }),
        }
    }

    pub fn sort_priority(&self) -> u8 {
        match self {
            Self::TrackName(_) => 0,
            Self::SetTempo(_) | Self::TimeSignature { .. } => 1,
            Self::Raw { .. } => 7,
            Self::EndOfTrack => 9,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmfEventKind {
    Channel(ChannelMessage),
    SysEx { prefix: u8, payload: Vec<u8> },
    Meta(MetaEvent),
}

impl SmfEventKind {
    pub fn is_end_of_track(&self) -> bool {
        matches!(self, Self::Meta(meta) if meta.is_end_of_track())
    }

    pub fn channel(&self) -> Option<u8> {
        match self {
            Self::Channel(msg) => Some(msg.channel()),
            Self::SysEx { .. } | Self::Meta(_) => None,
        }
    }

    pub fn sort_priority(&self) -> u8 {
        match self {
            Self::Meta(meta) => meta.sort_priority(),
            Self::Channel(msg) => msg.sort_priority(),
            Self::SysEx { .. } => 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaEvent {
    pub delta_ticks: u32,
    pub kind: SmfEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AbsoluteEvent {
    pub abs_tick: u64,
    pub track_index: usize,
    pub sequence: usize,
    pub kind: SmfEventKind,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RunningStatusState {
    active_status: Option<u8>,
}

impl RunningStatusState {
    pub fn new() -> Self {
        Self {
            active_status: None,
        }
    }

    pub fn active(&self) -> Option<u8> {
        self.active_status
    }

    pub fn reset(&mut self) {
        self.active_status = None;
    }

    pub fn encode_channel(
        &mut self,
        msg: &ChannelMessage,
        enable_running_status: bool,
        out: &mut Vec<u8>,
    ) -> Result<bool, SmfSpecError> {
        msg.validate()?;
        let status = msg.status_byte();
        let omitted = if enable_running_status && self.active_status == Some(status) {
            true
        } else {
            out.push(status);
            false
        };
        if enable_running_status {
            self.active_status = Some(status);
        } else {
            self.active_status = None;
        }
        out.extend_from_slice(&msg.data_bytes());
        Ok(omitted)
    }

    pub fn record_non_channel(&mut self) {
        self.active_status = None;
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TrackCodecStats {
    pub encoded_events: usize,
    pub status_bytes_omitted: usize,
    pub vlq_bytes_total: usize,
    pub body_bytes_total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfTrack {
    pub events: Vec<DeltaEvent>,
}

impl SmfTrack {
    pub fn new(events: Vec<DeltaEvent>) -> Self {
        Self { events }
    }

    pub fn ensure_end_of_track(&mut self) {
        if !matches!(self.events.last(), Some(ev) if ev.kind.is_end_of_track()) {
            self.events.push(DeltaEvent {
                delta_ticks: 0,
                kind: SmfEventKind::Meta(MetaEvent::EndOfTrack),
            });
        }
    }

    pub fn total_ticks(&self) -> Result<u64, SmfSpecError> {
        let mut total = 0u64;
        for ev in &self.events {
            let delta = u64::from(ev.delta_ticks);
            total = total
                .checked_add(delta)
                .ok_or(SmfSpecError::TickOverflow { base: total, delta })?;
        }
        Ok(total)
    }

    pub fn to_absolute(&self, track_index: usize) -> Result<Vec<AbsoluteEvent>, SmfSpecError> {
        let mut abs_tick = 0u64;
        let mut out = Vec::with_capacity(self.events.len());
        for (sequence, ev) in self.events.iter().enumerate() {
            let delta = u64::from(ev.delta_ticks);
            abs_tick = abs_tick
                .checked_add(delta)
                .ok_or(SmfSpecError::TickOverflow {
                    base: abs_tick,
                    delta,
                })?;
            out.push(AbsoluteEvent {
                abs_tick,
                track_index,
                sequence,
                kind: ev.kind.clone(),
            });
        }
        Ok(out)
    }

    pub fn from_absolute(events: &[AbsoluteEvent]) -> Result<Self, SmfSpecError> {
        let mut sorted = events.to_vec();
        sorted.sort_by_key(|ev| {
            (
                ev.abs_tick,
                ev.kind.sort_priority(),
                ev.track_index,
                ev.sequence,
            )
        });
        let mut prev_tick = 0u64;
        let mut out = Vec::with_capacity(sorted.len());
        for ev in sorted {
            let raw_delta = ev.abs_tick.saturating_sub(prev_tick);
            let delta_ticks = u32::try_from(raw_delta)
                .map_err(|_| SmfSpecError::VlqOverflow { value: u32::MAX })?;
            if delta_ticks > VLQ_MAX_VALUE {
                return Err(SmfSpecError::VlqOverflow { value: delta_ticks });
            }
            prev_tick = ev.abs_tick;
            out.push(DeltaEvent {
                delta_ticks,
                kind: ev.kind,
            });
        }
        let mut track = Self { events: out };
        track.ensure_end_of_track();
        Ok(track)
    }

    pub fn encode_chunk(
        &self,
        enable_running_status: bool,
    ) -> Result<(Vec<u8>, TrackCodecStats), SmfSpecError> {
        if !matches!(self.events.last(), Some(ev) if ev.kind.is_end_of_track()) {
            return Err(SmfSpecError::MissingEndOfTrack { track_index: 0 });
        }
        let mut body = Vec::new();
        let mut running = RunningStatusState::new();
        let mut stats = TrackCodecStats::default();
        for ev in &self.events {
            let vlq_len = encode_vlq(ev.delta_ticks, &mut body)?;
            stats.vlq_bytes_total += vlq_len;
            match &ev.kind {
                SmfEventKind::Channel(msg) => {
                    if running.encode_channel(msg, enable_running_status, &mut body)? {
                        stats.status_bytes_omitted += 1;
                    }
                }
                SmfEventKind::SysEx { prefix, payload } => {
                    if *prefix != 0xF0 && *prefix != 0xF7 {
                        return Err(SmfSpecError::EventPayloadInvalid {
                            reason: "系统专属事件前缀必须为 0xF0 或 0xF7",
                        });
                    }
                    running.record_non_channel();
                    body.push(*prefix);
                    let len_u32 = u32::try_from(payload.len())
                        .map_err(|_| SmfSpecError::VlqOverflow { value: u32::MAX })?;
                    stats.vlq_bytes_total += encode_vlq(len_u32, &mut body)?;
                    body.extend_from_slice(payload);
                }
                SmfEventKind::Meta(meta) => {
                    running.record_non_channel();
                    let payload = meta.encode_body()?;
                    body.push(0xFF);
                    body.push(meta.meta_type());
                    let len_u32 = u32::try_from(payload.len())
                        .map_err(|_| SmfSpecError::VlqOverflow { value: u32::MAX })?;
                    stats.vlq_bytes_total += encode_vlq(len_u32, &mut body)?;
                    body.extend_from_slice(&payload);
                }
            }
            stats.encoded_events += 1;
        }
        stats.body_bytes_total = body.len();
        let body_len = u32::try_from(body.len()).map_err(|_| SmfSpecError::InvalidTrackChunk {
            track_index: 0,
            reason: "轨道数据长度超出 32 位上限",
        })?;
        let mut chunk = Vec::with_capacity(8 + body.len());
        chunk.extend_from_slice(TRACK_MAGIC);
        chunk.extend_from_slice(&body_len.to_be_bytes());
        chunk.extend_from_slice(&body);
        Ok((chunk, stats))
    }

    pub fn decode_chunk(
        input: &[u8],
        track_index: usize,
    ) -> Result<(Self, usize, TrackCodecStats), SmfSpecError> {
        if input.len() < 8 {
            return Err(SmfSpecError::InvalidTrackChunk {
                track_index,
                reason: "轨道块头部不足 8 字节",
            });
        }
        if &input[0..4] != TRACK_MAGIC {
            return Err(SmfSpecError::InvalidTrackChunk {
                track_index,
                reason: "缺少 MTrk 轨道块标识",
            });
        }
        let body_len = u32::from_be_bytes([input[4], input[5], input[6], input[7]]) as usize;
        let end = 8usize
            .checked_add(body_len)
            .ok_or(SmfSpecError::InvalidTrackChunk {
                track_index,
                reason: "轨道块长度计算溢出",
            })?;
        if input.len() < end {
            return Err(SmfSpecError::InvalidTrackChunk {
                track_index,
                reason: "轨道块实际字节数小于声明长度",
            });
        }
        let body = &input[8..end];
        let mut cursor = 0usize;
        let mut running_status: Option<u8> = None;
        let mut events = Vec::new();
        let mut stats = TrackCodecStats {
            encoded_events: 0,
            status_bytes_omitted: 0,
            vlq_bytes_total: 0,
            body_bytes_total: body.len(),
        };
        let mut saw_eot = false;
        while cursor < body.len() {
            let (delta_ticks, after_delta) = decode_vlq(body, cursor)?;
            stats.vlq_bytes_total += after_delta - cursor;
            cursor = after_delta;
            let lead = *body
                .get(cursor)
                .ok_or(SmfSpecError::UnexpectedEndOfTrack { offset: cursor })?;
            let kind = if lead == 0xFF {
                running_status = None;
                cursor += 1;
                let meta_type = *body
                    .get(cursor)
                    .ok_or(SmfSpecError::UnexpectedEndOfTrack { offset: cursor })?;
                cursor += 1;
                let (len, after_len) = decode_vlq(body, cursor)?;
                stats.vlq_bytes_total += after_len - cursor;
                cursor = after_len;
                let payload_end = cursor
                    .checked_add(len as usize)
                    .ok_or(SmfSpecError::UnexpectedEndOfTrack { offset: cursor })?;
                let payload = body
                    .get(cursor..payload_end)
                    .ok_or(SmfSpecError::UnexpectedEndOfTrack { offset: cursor })?;
                cursor = payload_end;
                let meta = MetaEvent::decode_body(meta_type, payload)?;
                if meta.is_end_of_track() {
                    saw_eot = true;
                }
                SmfEventKind::Meta(meta)
            } else if lead == 0xF0 || lead == 0xF7 {
                running_status = None;
                cursor += 1;
                let (len, after_len) = decode_vlq(body, cursor)?;
                stats.vlq_bytes_total += after_len - cursor;
                cursor = after_len;
                let payload_end = cursor
                    .checked_add(len as usize)
                    .ok_or(SmfSpecError::UnexpectedEndOfTrack { offset: cursor })?;
                let payload = body
                    .get(cursor..payload_end)
                    .ok_or(SmfSpecError::UnexpectedEndOfTrack { offset: cursor })?;
                cursor = payload_end;
                SmfEventKind::SysEx {
                    prefix: lead,
                    payload: payload.to_vec(),
                }
            } else if (0x80..=0xEF).contains(&lead) {
                running_status = Some(lead);
                cursor += 1;
                let (msg, next) = ChannelMessage::decode(lead, body, cursor)?;
                cursor = next;
                SmfEventKind::Channel(msg)
            } else if lead < 0x80 {
                let status = running_status
                    .ok_or(SmfSpecError::RunningStatusUnavailable { offset: cursor })?;
                stats.status_bytes_omitted += 1;
                let (msg, next) = ChannelMessage::decode(status, body, cursor)?;
                cursor = next;
                SmfEventKind::Channel(msg)
            } else {
                return Err(SmfSpecError::InvalidStatusByte {
                    status: lead,
                    offset: cursor,
                });
            };
            events.push(DeltaEvent { delta_ticks, kind });
            stats.encoded_events += 1;
        }
        if !saw_eot {
            return Err(SmfSpecError::MissingEndOfTrack { track_index });
        }
        Ok((Self { events }, end, stats))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfDocument {
    pub header: SmfHeader,
    pub tracks: Vec<SmfTrack>,
}

impl SmfDocument {
    pub fn validate(&self) -> Result<(), SmfSpecError> {
        self.header.validate()?;
        if self.tracks.is_empty() {
            return Err(SmfSpecError::EmptyTrackList);
        }
        if usize::from(self.header.track_count) != self.tracks.len() {
            return Err(SmfSpecError::InvalidHeader {
                reason: "文件头轨道数与实际轨道数量不一致",
            });
        }
        for (idx, track) in self.tracks.iter().enumerate() {
            if !matches!(track.events.last(), Some(ev) if ev.kind.is_end_of_track()) {
                return Err(SmfSpecError::MissingEndOfTrack { track_index: idx });
            }
        }
        Ok(())
    }

    pub fn encode(
        &self,
        enable_running_status: bool,
    ) -> Result<(Vec<u8>, Vec<TrackCodecStats>), SmfSpecError> {
        self.validate()?;
        let header_bytes = self.header.encode()?;
        let mut out = Vec::from(header_bytes);
        let mut stats_list = Vec::with_capacity(self.tracks.len());
        for track in &self.tracks {
            let (chunk, stats) = track.encode_chunk(enable_running_status)?;
            out.extend_from_slice(&chunk);
            stats_list.push(stats);
        }
        Ok((out, stats_list))
    }

    pub fn decode(input: &[u8]) -> Result<(Self, Vec<TrackCodecStats>), SmfSpecError> {
        let header = SmfHeader::decode(input)?;
        let mut cursor = 14usize;
        let expected_tracks = usize::from(header.track_count);
        let mut tracks = Vec::with_capacity(expected_tracks);
        let mut stats_list = Vec::with_capacity(expected_tracks);
        for track_index in 0..expected_tracks {
            let (track, consumed, stats) = SmfTrack::decode_chunk(&input[cursor..], track_index)?;
            cursor += consumed;
            tracks.push(track);
            stats_list.push(stats);
        }
        let doc = Self { header, tracks };
        doc.validate()?;
        Ok((doc, stats_list))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeOptions {
    pub preserve_track_names: bool,
    pub emit_running_status: bool,
    pub dedup_end_of_track: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MergeReport {
    pub source_tracks: usize,
    pub merged_events: usize,
    pub end_of_track_folded: usize,
    pub total_ticks: u64,
    pub status_bytes_omitted: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitPolicy {
    ByChannel,
    ByTrackName,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitTrackSummary {
    pub output_track_index: usize,
    pub channel: Option<u8>,
    pub track_name: Option<String>,
    pub event_count: usize,
    pub total_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitReport {
    pub output_tracks: usize,
    pub total_events: usize,
    pub summaries: Vec<SplitTrackSummary>,
}

pub fn merge_type1_to_type0(
    doc: &SmfDocument,
    options: &MergeOptions,
) -> Result<(SmfDocument, MergeReport), SmfSpecError> {
    doc.validate()?;
    let mut collected = Vec::new();
    let mut end_of_track_folded = 0usize;
    let mut max_tick = 0u64;
    for (track_index, track) in doc.tracks.iter().enumerate() {
        let abs_events = track.to_absolute(track_index)?;
        for ev in abs_events {
            if ev.abs_tick > max_tick {
                max_tick = ev.abs_tick;
            }
            if ev.kind.is_end_of_track() {
                if options.dedup_end_of_track {
                    end_of_track_folded += 1;
                    continue;
                }
            }
            if !options.preserve_track_names
                && matches!(ev.kind, SmfEventKind::Meta(MetaEvent::TrackName(_)))
            {
                continue;
            }
            collected.push(ev);
        }
    }
    if options.dedup_end_of_track {
        collected.push(AbsoluteEvent {
            abs_tick: max_tick,
            track_index: doc.tracks.len(),
            sequence: usize::MAX,
            kind: SmfEventKind::Meta(MetaEvent::EndOfTrack),
        });
    }
    let merged_track = SmfTrack::from_absolute(&collected)?;
    let total_ticks = merged_track.total_ticks()?;
    let (_, stats) = merged_track.encode_chunk(options.emit_running_status)?;
    let merged_doc = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Type0,
            track_count: 1,
            division: doc.header.division,
        },
        tracks: vec![merged_track],
    };
    merged_doc.validate()?;
    let report = MergeReport {
        source_tracks: doc.tracks.len(),
        merged_events: stats.encoded_events,
        end_of_track_folded,
        total_ticks,
        status_bytes_omitted: stats.status_bytes_omitted,
    };
    Ok((merged_doc, report))
}

pub fn split_type0_to_type1(
    doc: &SmfDocument,
    policy: SplitPolicy,
) -> Result<(SmfDocument, SplitReport), SmfSpecError> {
    doc.validate()?;
    if doc.header.format != SmfFormat::Type0 || doc.tracks.len() != 1 {
        return Err(SmfSpecError::Type0TrackCountMismatch {
            count: doc.tracks.len(),
        });
    }
    let abs_events = doc.tracks[0].to_absolute(0)?;
    match policy {
        SplitPolicy::ByChannel => {
            let mut conductor = Vec::new();
            let mut by_channel: BTreeMap<u8, Vec<AbsoluteEvent>> = BTreeMap::new();
            let mut seen_channels = BTreeSet::new();
            for ev in abs_events {
                if ev.kind.is_end_of_track() {
                    continue;
                }
                if let Some(ch) = ev.kind.channel() {
                    seen_channels.insert(ch);
                    by_channel.entry(ch).or_default().push(ev);
                } else {
                    conductor.push(ev);
                }
            }
            let mut tracks = Vec::with_capacity(1 + seen_channels.len());
            let mut summaries = Vec::with_capacity(1 + seen_channels.len());
            let conductor_track = SmfTrack::from_absolute(&conductor)?;
            let conductor_ticks = conductor_track.total_ticks()?;
            summaries.push(SplitTrackSummary {
                output_track_index: 0,
                channel: None,
                track_name: None,
                event_count: conductor_track.events.len(),
                total_ticks: conductor_ticks,
            });
            tracks.push(conductor_track);
            let mut total_events = summaries[0].event_count;
            for (ch, ch_events) in by_channel {
                let output_track_index = tracks.len();
                let track = SmfTrack::from_absolute(&ch_events)?;
                let total_ticks = track.total_ticks()?;
                let event_count = track.events.len();
                total_events += event_count;
                summaries.push(SplitTrackSummary {
                    output_track_index,
                    channel: Some(ch),
                    track_name: None,
                    event_count,
                    total_ticks,
                });
                tracks.push(track);
            }
            let track_count =
                u16::try_from(tracks.len()).map_err(|_| SmfSpecError::InvalidHeader {
                    reason: "拆分后轨道数量超出 16 位上限",
                })?;
            let out_doc = SmfDocument {
                header: SmfHeader {
                    format: SmfFormat::Type1,
                    track_count,
                    division: doc.header.division,
                },
                tracks,
            };
            out_doc.validate()?;
            let report = SplitReport {
                output_tracks: out_doc.tracks.len(),
                total_events,
                summaries,
            };
            Ok((out_doc, report))
        }
        SplitPolicy::ByTrackName => {
            let mut by_name: BTreeMap<String, Vec<AbsoluteEvent>> = BTreeMap::new();
            let mut current_name = String::from("主轨");
            for ev in abs_events {
                if ev.kind.is_end_of_track() {
                    continue;
                }
                if let SmfEventKind::Meta(MetaEvent::TrackName(ref name)) = ev.kind {
                    current_name = name.clone();
                }
                by_name.entry(current_name.clone()).or_default().push(ev);
            }
            if by_name.is_empty() {
                by_name.insert(current_name, Vec::new());
            }
            let mut tracks = Vec::with_capacity(by_name.len());
            let mut summaries = Vec::with_capacity(by_name.len());
            let mut total_events = 0usize;
            for (name, named_events) in by_name {
                let output_track_index = tracks.len();
                let track = SmfTrack::from_absolute(&named_events)?;
                let total_ticks = track.total_ticks()?;
                let event_count = track.events.len();
                total_events += event_count;
                summaries.push(SplitTrackSummary {
                    output_track_index,
                    channel: None,
                    track_name: Some(name),
                    event_count,
                    total_ticks,
                });
                tracks.push(track);
            }
            let track_count =
                u16::try_from(tracks.len()).map_err(|_| SmfSpecError::InvalidHeader {
                    reason: "拆分后轨道数量超出 16 位上限",
                })?;
            let out_doc = SmfDocument {
                header: SmfHeader {
                    format: SmfFormat::Type1,
                    track_count,
                    division: doc.header.division,
                },
                tracks,
            };
            out_doc.validate()?;
            let report = SplitReport {
                output_tracks: out_doc.tracks.len(),
                total_events,
                summaries,
            };
            Ok((out_doc, report))
        }
    }
}
