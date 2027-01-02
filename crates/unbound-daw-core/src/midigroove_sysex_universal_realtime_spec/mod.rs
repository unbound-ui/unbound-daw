use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const UNIVERSAL_REALTIME_ID: u8 = 0x7F;
const DATA_BYTE_MAX: u8 = 0x7F;
const BROADCAST_DEVICE_ID: u8 = 0x7F;
const MIN_FRAME_LEN: usize = 5;
const DEFAULT_MAX_PAYLOAD_LEN: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeviceIdKind {
    Individual(u8),
    Broadcast,
}

impl DeviceIdKind {
    pub fn to_byte(&self) -> u8 {
        match *self {
            Self::Individual(id) => id,
            Self::Broadcast => BROADCAST_DEVICE_ID,
        }
    }

    pub fn is_broadcast(&self) -> bool {
        matches!(self, Self::Broadcast)
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Individual(_) => "单设备寻址",
            Self::Broadcast => "全局广播",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RealtimeSubId1 {
    MidiTimeCode,
    MidiShowControl,
    NotationInformation,
    DeviceControl,
    RealTimeMtcCueing,
    MidiMachineControlCommands,
    MidiMachineControlResponses,
    MidiTuningStandard,
    ControllerDestinationSetting,
    KeyBasedInstrumentControl,
    ScalablePolyphonyMidiMip,
    MobilePhoneControl,
    Unknown(u8),
}

impl RealtimeSubId1 {
    pub fn from_byte(byte: u8) -> Result<Self, RealtimeSpecError> {
        if byte > DATA_BYTE_MAX {
            return Err(RealtimeSpecError::InvalidSubId1 { actual: byte });
        }
        let kind = match byte {
            0x01 => Self::MidiTimeCode,
            0x02 => Self::MidiShowControl,
            0x03 => Self::NotationInformation,
            0x04 => Self::DeviceControl,
            0x05 => Self::RealTimeMtcCueing,
            0x06 => Self::MidiMachineControlCommands,
            0x07 => Self::MidiMachineControlResponses,
            0x08 => Self::MidiTuningStandard,
            0x09 => Self::ControllerDestinationSetting,
            0x0A => Self::KeyBasedInstrumentControl,
            0x0B => Self::ScalablePolyphonyMidiMip,
            0x0C => Self::MobilePhoneControl,
            other => Self::Unknown(other),
        };
        Ok(kind)
    }

    pub fn to_byte(&self) -> u8 {
        match *self {
            Self::MidiTimeCode => 0x01,
            Self::MidiShowControl => 0x02,
            Self::NotationInformation => 0x03,
            Self::DeviceControl => 0x04,
            Self::RealTimeMtcCueing => 0x05,
            Self::MidiMachineControlCommands => 0x06,
            Self::MidiMachineControlResponses => 0x07,
            Self::MidiTuningStandard => 0x08,
            Self::ControllerDestinationSetting => 0x09,
            Self::KeyBasedInstrumentControl => 0x0A,
            Self::ScalablePolyphonyMidiMip => 0x0B,
            Self::MobilePhoneControl => 0x0C,
            Self::Unknown(other) => other,
        }
    }

    pub fn requires_sub_id_2(&self) -> bool {
        matches!(
            self,
            Self::MidiTimeCode
                | Self::NotationInformation
                | Self::DeviceControl
                | Self::RealTimeMtcCueing
                | Self::MidiTuningStandard
                | Self::ControllerDestinationSetting
                | Self::KeyBasedInstrumentControl
                | Self::ScalablePolyphonyMidiMip
                | Self::MobilePhoneControl
        )
    }

    pub fn is_known(&self) -> bool {
        !matches!(self, Self::Unknown(_))
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::MidiTimeCode => "MIDI 时间码",
            Self::MidiShowControl => "MIDI 演出控制",
            Self::NotationInformation => "乐谱信息",
            Self::DeviceControl => "设备控制",
            Self::RealTimeMtcCueing => "实时 MTC 提示",
            Self::MidiMachineControlCommands => "MMC 命令",
            Self::MidiMachineControlResponses => "MMC 响应",
            Self::MidiTuningStandard => "MIDI 调音标准",
            Self::ControllerDestinationSetting => "控制器目标设置",
            Self::KeyBasedInstrumentControl => "键位乐器控制",
            Self::ScalablePolyphonyMidiMip => "可扩展复音 MIP",
            Self::MobilePhoneControl => "移动设备控制",
            Self::Unknown(_) => "未知子标识",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubId2Category {
    Standard(&'static str),
    Reserved,
    NotApplicable,
}

pub fn classify_sub_id_2(sub_id_1: RealtimeSubId1, sub_id_2: Option<u8>) -> SubId2Category {
    let Some(code) = sub_id_2 else {
        return SubId2Category::NotApplicable;
    };
    let name = match (sub_id_1, code) {
        (RealtimeSubId1::MidiTimeCode, 0x01) => Some("完整时间码消息"),
        (RealtimeSubId1::MidiTimeCode, 0x02) => Some("用户位数据"),
        (RealtimeSubId1::NotationInformation, 0x01) => Some("小节号"),
        (RealtimeSubId1::NotationInformation, 0x02) => Some("即时拍号"),
        (RealtimeSubId1::NotationInformation, 0x42) => Some("延迟拍号"),
        (RealtimeSubId1::DeviceControl, 0x01) => Some("主音量"),
        (RealtimeSubId1::DeviceControl, 0x02) => Some("主声像平衡"),
        (RealtimeSubId1::DeviceControl, 0x03) => Some("主微调音高"),
        (RealtimeSubId1::DeviceControl, 0x04) => Some("主粗调音高"),
        (RealtimeSubId1::DeviceControl, 0x05) => Some("全局参数控制"),
        (RealtimeSubId1::MidiTuningStandard, 0x02) => Some("单音调音变更"),
        (RealtimeSubId1::MidiTuningStandard, 0x07) => Some("单字节八度音阶调音"),
        (RealtimeSubId1::MidiTuningStandard, 0x08) => Some("双字节八度音阶调音"),
        (RealtimeSubId1::ControllerDestinationSetting, 0x01) => Some("通道压力控制"),
        (RealtimeSubId1::ControllerDestinationSetting, 0x02) => Some("复音压力控制"),
        (RealtimeSubId1::ControllerDestinationSetting, 0x03) => Some("控制器映射"),
        (RealtimeSubId1::KeyBasedInstrumentControl, 0x01) => Some("基本键位控制"),
        _ => None,
    };
    match name {
        Some(label) => SubId2Category::Standard(label),
        None => SubId2Category::Reserved,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RealtimeSpecError {
    FrameTooShort { actual: usize, min_expected: usize },
    InvalidStartByte { actual: u8 },
    InvalidEndByte { actual: u8 },
    InvalidUniversalId { actual: u8 },
    InvalidDeviceId { actual: u8 },
    InvalidSubId1 { actual: u8 },
    InvalidSubId2 { actual: u8 },
    MissingSubId2 { sub_id_1: u8 },
    DisallowedSubId1 { sub_id_1: u8 },
    DataByteOutOfRange { index: usize, value: u8 },
    PayloadTooLarge { actual: usize, max_allowed: usize },
    UnexpectedEmptyPayload,
}

impl RealtimeSpecError {
    pub fn kind_key(&self) -> &'static str {
        match self {
            Self::FrameTooShort { .. } => "frame_too_short",
            Self::InvalidStartByte { .. } => "invalid_start_byte",
            Self::InvalidEndByte { .. } => "invalid_end_byte",
            Self::InvalidUniversalId { .. } => "invalid_universal_id",
            Self::InvalidDeviceId { .. } => "invalid_device_id",
            Self::InvalidSubId1 { .. } => "invalid_sub_id_1",
            Self::InvalidSubId2 { .. } => "invalid_sub_id_2",
            Self::MissingSubId2 { .. } => "missing_sub_id_2",
            Self::DisallowedSubId1 { .. } => "disallowed_sub_id_1",
            Self::DataByteOutOfRange { .. } => "data_byte_out_of_range",
            Self::PayloadTooLarge { .. } => "payload_too_large",
            Self::UnexpectedEmptyPayload => "unexpected_empty_payload",
        }
    }
}

impl fmt::Display for RealtimeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FrameTooShort {
                actual,
                min_expected,
            } => write!(
                f,
                "通用实时 SysEx 帧长度不足：实际 {actual} 字节，至少需要 {min_expected} 字节"
            ),
            Self::InvalidStartByte { actual } => {
                write!(f, "SysEx 起始字节非法：期望 0xF0，实际 0x{actual:02X}")
            }
            Self::InvalidEndByte { actual } => {
                write!(f, "SysEx 结束字节非法：期望 0xF7，实际 0x{actual:02X}")
            }
            Self::InvalidUniversalId { actual } => {
                write!(f, "通用实时厂商标识非法：期望 0x7F，实际 0x{actual:02X}")
            }
            Self::InvalidDeviceId { actual } => {
                write!(
                    f,
                    "设备 ID 超出 7 位数据字节范围：0x{actual:02X}（允许 0x00..=0x7F）"
                )
            }
            Self::InvalidSubId1 { actual } => {
                write!(
                    f,
                    "子 ID1 超出 7 位数据字节范围：0x{actual:02X}（允许 0x00..=0x7F）"
                )
            }
            Self::InvalidSubId2 { actual } => {
                write!(
                    f,
                    "子 ID2 超出 7 位数据字节范围：0x{actual:02X}（允许 0x00..=0x7F）"
                )
            }
            Self::MissingSubId2 { sub_id_1 } => {
                write!(f, "子 ID1 0x{sub_id_1:02X} 必须携带子 ID2 字节")
            }
            Self::DisallowedSubId1 { sub_id_1 } => {
                write!(f, "当前校验策略不允许子 ID1 0x{sub_id_1:02X}")
            }
            Self::DataByteOutOfRange { index, value } => {
                write!(
                    f,
                    "载荷第 {index} 字节超出 7 位数据范围：0x{value:02X}（允许 0x00..=0x7F）"
                )
            }
            Self::PayloadTooLarge {
                actual,
                max_allowed,
            } => write!(
                f,
                "载荷长度超出上限：实际 {actual} 字节，最大允许 {max_allowed} 字节"
            ),
            Self::UnexpectedEmptyPayload => {
                write!(f, "当前校验策略不允许空载荷")
            }
        }
    }
}

impl Error for RealtimeSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealtimeSysExMessage {
    pub device_id: DeviceIdKind,
    pub sub_id_1: RealtimeSubId1,
    pub sub_id_2: Option<u8>,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealtimeValidationSpec {
    pub max_payload_len: usize,
    pub allow_unknown_sub_id_1: bool,
    pub require_non_empty_payload: bool,
    pub allowed_sub_ids: BTreeSet<u8>,
}

impl Default for RealtimeValidationSpec {
    fn default() -> Self {
        Self {
            max_payload_len: DEFAULT_MAX_PAYLOAD_LEN,
            allow_unknown_sub_id_1: true,
            require_non_empty_payload: false,
            allowed_sub_ids: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RealtimeValidationSummary {
    pub total_frames: usize,
    pub valid_frames: usize,
    pub broadcast_frames: usize,
    pub counts_by_sub_id_1: BTreeMap<u8, usize>,
    pub error_counts: BTreeMap<String, usize>,
}

pub fn validate_device_id(byte: u8) -> Result<DeviceIdKind, RealtimeSpecError> {
    if byte > DATA_BYTE_MAX {
        return Err(RealtimeSpecError::InvalidDeviceId { actual: byte });
    }
    if byte == BROADCAST_DEVICE_ID {
        Ok(DeviceIdKind::Broadcast)
    } else {
        Ok(DeviceIdKind::Individual(byte))
    }
}

pub fn validate_7bit_data(bytes: &[u8]) -> Result<(), RealtimeSpecError> {
    for (index, &value) in bytes.iter().enumerate() {
        if value > DATA_BYTE_MAX {
            return Err(RealtimeSpecError::DataByteOutOfRange { index, value });
        }
    }
    Ok(())
}

fn check_policy(
    sub_id_1: RealtimeSubId1,
    sub_id_2: Option<u8>,
    payload: &[u8],
    spec: &RealtimeValidationSpec,
) -> Result<(), RealtimeSpecError> {
    let raw_sub_id_1 = sub_id_1.to_byte();
    if !spec.allow_unknown_sub_id_1 && !sub_id_1.is_known() {
        return Err(RealtimeSpecError::DisallowedSubId1 {
            sub_id_1: raw_sub_id_1,
        });
    }
    if !spec.allowed_sub_ids.is_empty() && !spec.allowed_sub_ids.contains(&raw_sub_id_1) {
        return Err(RealtimeSpecError::DisallowedSubId1 {
            sub_id_1: raw_sub_id_1,
        });
    }
    if sub_id_1.requires_sub_id_2() && sub_id_2.is_none() {
        return Err(RealtimeSpecError::MissingSubId2 {
            sub_id_1: raw_sub_id_1,
        });
    }
    if let Some(code) = sub_id_2
        && code > DATA_BYTE_MAX
    {
        return Err(RealtimeSpecError::InvalidSubId2 { actual: code });
    }
    if payload.len() > spec.max_payload_len {
        return Err(RealtimeSpecError::PayloadTooLarge {
            actual: payload.len(),
            max_allowed: spec.max_payload_len,
        });
    }
    if spec.require_non_empty_payload && payload.is_empty() {
        return Err(RealtimeSpecError::UnexpectedEmptyPayload);
    }
    validate_7bit_data(payload)
}

pub fn parse_realtime_sysex(
    frame: &[u8],
    spec: &RealtimeValidationSpec,
) -> Result<RealtimeSysExMessage, RealtimeSpecError> {
    if frame.len() < MIN_FRAME_LEN {
        return Err(RealtimeSpecError::FrameTooShort {
            actual: frame.len(),
            min_expected: MIN_FRAME_LEN,
        });
    }
    let first = frame[0];
    if first != SYSEX_START {
        return Err(RealtimeSpecError::InvalidStartByte { actual: first });
    }
    let last = frame[frame.len() - 1];
    if last != SYSEX_END {
        return Err(RealtimeSpecError::InvalidEndByte { actual: last });
    }
    let universal_id = frame[1];
    if universal_id != UNIVERSAL_REALTIME_ID {
        return Err(RealtimeSpecError::InvalidUniversalId {
            actual: universal_id,
        });
    }
    let device_id = validate_device_id(frame[2])?;
    let sub_id_1 = RealtimeSubId1::from_byte(frame[3])?;
    let body = &frame[4..frame.len() - 1];

    let (sub_id_2, payload) = if sub_id_1.requires_sub_id_2() {
        let Some((&second, rest)) = body.split_first() else {
            return Err(RealtimeSpecError::MissingSubId2 {
                sub_id_1: sub_id_1.to_byte(),
            });
        };
        if second > DATA_BYTE_MAX {
            return Err(RealtimeSpecError::InvalidSubId2 { actual: second });
        }
        (Some(second), rest)
    } else {
        (None, body)
    };

    check_policy(sub_id_1, sub_id_2, payload, spec)?;

    Ok(RealtimeSysExMessage {
        device_id,
        sub_id_1,
        sub_id_2,
        payload: payload.to_vec(),
    })
}

pub fn encode_realtime_sysex(
    msg: &RealtimeSysExMessage,
    spec: &RealtimeValidationSpec,
) -> Result<Vec<u8>, RealtimeSpecError> {
    let device_byte = msg.device_id.to_byte();
    validate_device_id(device_byte)?;
    let sub_id_1_byte = msg.sub_id_1.to_byte();
    if sub_id_1_byte > DATA_BYTE_MAX {
        return Err(RealtimeSpecError::InvalidSubId1 {
            actual: sub_id_1_byte,
        });
    }
    check_policy(msg.sub_id_1, msg.sub_id_2, &msg.payload, spec)?;

    let extra = usize::from(msg.sub_id_2.is_some());
    let mut out = Vec::with_capacity(5 + extra + msg.payload.len());
    out.push(SYSEX_START);
    out.push(UNIVERSAL_REALTIME_ID);
    out.push(device_byte);
    out.push(sub_id_1_byte);
    if let Some(sub_id_2) = msg.sub_id_2 {
        out.push(sub_id_2);
    }
    out.extend_from_slice(&msg.payload);
    out.push(SYSEX_END);
    Ok(out)
}

pub fn summarize_realtime_frames(
    frames: &[&[u8]],
    spec: &RealtimeValidationSpec,
) -> RealtimeValidationSummary {
    let mut summary = RealtimeValidationSummary {
        total_frames: frames.len(),
        ..RealtimeValidationSummary::default()
    };
    for frame in frames {
        match parse_realtime_sysex(frame, spec) {
            Ok(msg) => {
                summary.valid_frames += 1;
                if msg.device_id.is_broadcast() {
                    summary.broadcast_frames += 1;
                }
                let entry = summary
                    .counts_by_sub_id_1
                    .entry(msg.sub_id_1.to_byte())
                    .or_insert(0);
                *entry += 1;
            }
            Err(err) => {
                let entry = summary
                    .error_counts
                    .entry(err.kind_key().to_string())
                    .or_insert(0);
                *entry += 1;
            }
        }
    }
    summary
}

#[cfg(test)]
mod tests;
