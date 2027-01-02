use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const UNIVERSAL_REAL_TIME_ID: u8 = 0x7F;
const MSC_SUB_ID_1: u8 = 0x02;
const MSC_ALL_CALL_DEVICE_ID: u8 = 0x7F;
const MSC_GROUP_MIN: u8 = 0x70;
const MSC_GROUP_MAX: u8 = 0x7E;
const MSC_INDIVIDUAL_MAX: u8 = 0x6F;
const MSC_PAYLOAD_SEPARATOR: u8 = 0x00;
const MSC_MIN_FRAME_LEN: usize = 7;
const MSC_DEFAULT_MAX_SYSEX_LEN: usize = 256;
const MSC_DEFAULT_MAX_CUE_LEN: usize = 32;
const MSC_DEFAULT_MAX_CUE_SEGMENTS: usize = 6;
const MSC_DEFAULT_MAX_AUDIT_EVENTS: usize = 512;
const MSC_MIN_REAL_TIME_STATUS: u8 = 0xF8;
const MSC_MAX_DATA_BYTE: u8 = 0x7F;

const FNV_OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01B3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MscError {
    FrameTooShort {
        actual: usize,
        minimum: usize,
    },
    MissingSysExStart {
        byte: u8,
    },
    MissingSysExEnd {
        byte: u8,
    },
    UnexpectedStatusByte {
        index: usize,
        byte: u8,
    },
    InvalidUniversalId {
        byte: u8,
    },
    InvalidSubId {
        byte: u8,
    },
    InvalidDeviceId {
        byte: u8,
    },
    UnknownCommandFormat {
        byte: u8,
    },
    UnknownCommand {
        byte: u8,
    },
    InvalidCueByte {
        index: usize,
        byte: u8,
    },
    InvalidCueFormat {
        value: String,
    },
    CueTooLong {
        actual: usize,
        maximum: usize,
    },
    TooManyCueSegments {
        actual: usize,
        maximum: usize,
    },
    TooManyAddressSeparators {
        actual: usize,
    },
    InvalidAddressHierarchy {
        detail: String,
    },
    InvalidTimeCodeLength {
        actual: usize,
    },
    InvalidTimeCodeField {
        field: String,
        value: u8,
        maximum: u8,
    },
    InvalidDropFrame {
        minute: u8,
        second: u8,
        frame: u8,
    },
    InvalidDataByte {
        field: String,
        byte: u8,
    },
    InvalidPayloadLength {
        command: String,
        actual: usize,
    },
    TrailingBytes {
        count: usize,
    },
    BufferOverflow {
        maximum: usize,
    },
    StreamInterrupted {
        byte: u8,
    },
    CueNotFound {
        address: String,
    },
    CueListNotFound {
        list_key: String,
    },
    DuplicateCue {
        address: String,
    },
    InvalidStateTransition {
        from: String,
        command: String,
    },
    ClockAlreadyRunning,
    ClockNotRunning,
    InvalidCueDuration {
        detail: String,
    },
    MacroOutOfRange {
        value: u8,
    },
    ControlValueOutOfRange {
        field: String,
        value: u16,
    },
    GroupOutOfRange {
        group: u8,
    },
    UnsupportedCommandForPayload {
        command: String,
    },
    EmptyCueList,
    InvalidSnapshot {
        detail: String,
    },
}

impl fmt::Display for MscError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FrameTooShort { actual, minimum } => {
                write!(
                    f,
                    "消息长度不足：实际 {actual} 字节，至少需要 {minimum} 字节"
                )
            }
            Self::MissingSysExStart { byte } => {
                write!(f, "缺少系统独占起始字节 0xF0，实际为 0x{byte:02X}")
            }
            Self::MissingSysExEnd { byte } => {
                write!(f, "缺少系统独占结束字节 0xF7，实际为 0x{byte:02X}")
            }
            Self::UnexpectedStatusByte { index, byte } => {
                write!(f, "负载位置 {index} 出现非法状态字节 0x{byte:02X}")
            }
            Self::InvalidUniversalId { byte } => {
                write!(f, "通用实时标识字节无效：期望 0x7F，实际为 0x{byte:02X}")
            }
            Self::InvalidSubId { byte } => {
                write!(f, "演出控制子标识字节无效：期望 0x02，实际为 0x{byte:02X}")
            }
            Self::InvalidDeviceId { byte } => {
                write!(f, "设备标识字节超出范围：0x{byte:02X}")
            }
            Self::UnknownCommandFormat { byte } => {
                write!(f, "未知的命令格式字节：0x{byte:02X}")
            }
            Self::UnknownCommand { byte } => {
                write!(f, "未知的演出控制指令字节：0x{byte:02X}")
            }
            Self::InvalidCueByte { index, byte } => {
                write!(f, "提示号位置 {index} 包含非法字节 0x{byte:02X}")
            }
            Self::InvalidCueFormat { value } => {
                write!(f, "提示号格式非法：{value}")
            }
            Self::CueTooLong { actual, maximum } => {
                write!(f, "提示号长度超限：实际 {actual}，上限 {maximum}")
            }
            Self::TooManyCueSegments { actual, maximum } => {
                write!(f, "提示号分级段数超限：实际 {actual}，上限 {maximum}")
            }
            Self::TooManyAddressSeparators { actual } => {
                write!(f, "地址分隔符 0x00 数量超限：实际 {actual}，最多允许 2 个")
            }
            Self::InvalidAddressHierarchy { detail } => {
                write!(f, "提示地址层级无效：{detail}")
            }
            Self::InvalidTimeCodeLength { actual } => {
                write!(f, "时间码长度无效：期望 5 字节，实际 {actual} 字节")
            }
            Self::InvalidTimeCodeField {
                field,
                value,
                maximum,
            } => {
                write!(f, "时间码字段 {field} 越界：当前 {value}，上限 {maximum}")
            }
            Self::InvalidDropFrame {
                minute,
                second,
                frame,
            } => {
                write!(
                    f,
                    "丢帧时间码非法：分 {minute:02} 秒 {second:02} 帧 {frame:02} 在整分处必须跳过 00 与 01 帧"
                )
            }
            Self::InvalidDataByte { field, byte } => {
                write!(f, "字段 {field} 包含非七位数据字节：0x{byte:02X}")
            }
            Self::InvalidPayloadLength { command, actual } => {
                write!(f, "指令 {command} 的负载长度无效：{actual} 字节")
            }
            Self::TrailingBytes { count } => {
                write!(f, "消息尾部存在 {count} 个多余字节")
            }
            Self::BufferOverflow { maximum } => {
                write!(f, "流解码缓冲区溢出：超过上限 {maximum} 字节")
            }
            Self::StreamInterrupted { byte } => {
                write!(f, "系统独占帧被状态字节 0x{byte:02X} 中断")
            }
            Self::CueNotFound { address } => {
                write!(f, "未找到指定提示：{address}")
            }
            Self::CueListNotFound { list_key } => {
                write!(f, "未找到指定提示列表：{list_key}")
            }
            Self::DuplicateCue { address } => {
                write!(f, "提示地址重复：{address}")
            }
            Self::InvalidStateTransition { from, command } => {
                write!(f, "当前状态 {from} 不允许执行指令 {command}")
            }
            Self::ClockAlreadyRunning => write!(f, "演出时钟已在运行"),
            Self::ClockNotRunning => write!(f, "演出时钟当前未运行"),
            Self::InvalidCueDuration { detail } => {
                write!(f, "提示时长参数无效：{detail}")
            }
            Self::MacroOutOfRange { value } => {
                write!(f, "宏编号超出范围：当前 {value}，上限 127")
            }
            Self::ControlValueOutOfRange { field, value } => {
                write!(
                    f,
                    "控制参数 {field} 超出十四位范围：当前 {value}，上限 16383"
                )
            }
            Self::GroupOutOfRange { group } => {
                write!(f, "分组编号超出范围：当前 {group}，允许范围 1 至 15")
            }
            Self::UnsupportedCommandForPayload { command } => {
                write!(f, "指令 {command} 与当前负载类型不匹配")
            }
            Self::EmptyCueList => write!(f, "提示列表为空"),
            Self::InvalidSnapshot { detail } => {
                write!(f, "快照数据无效：{detail}")
            }
        }
    }
}

impl Error for MscError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MscDeviceId {
    Individual(u8),
    Group(u8),
    AllCall,
}

impl MscDeviceId {
    pub fn from_byte(byte: u8) -> Result<Self, MscError> {
        if byte == MSC_ALL_CALL_DEVICE_ID {
            Ok(Self::AllCall)
        } else if (MSC_GROUP_MIN..=MSC_GROUP_MAX).contains(&byte) {
            Ok(Self::Group(byte - MSC_GROUP_MIN + 1))
        } else if byte <= MSC_INDIVIDUAL_MAX {
            Ok(Self::Individual(byte))
        } else {
            Err(MscError::InvalidDeviceId { byte })
        }
    }

    pub fn to_byte(self) -> u8 {
        match self {
            Self::Individual(id) => id & MSC_INDIVIDUAL_MAX.max(0x7F),
            Self::Group(group) => MSC_GROUP_MIN.saturating_add(group.saturating_sub(1)),
            Self::AllCall => MSC_ALL_CALL_DEVICE_ID,
        }
    }

    pub fn validate(self) -> Result<(), MscError> {
        match self {
            Self::Individual(id) if id <= MSC_INDIVIDUAL_MAX => Ok(()),
            Self::Individual(id) => Err(MscError::InvalidDeviceId { byte: id }),
            Self::Group(group) if (1..=15).contains(&group) => Ok(()),
            Self::Group(group) => Err(MscError::GroupOutOfRange { group }),
            Self::AllCall => Ok(()),
        }
    }

    pub fn is_all_call(self) -> bool {
        matches!(self, Self::AllCall)
    }

    pub fn is_group(self) -> bool {
        matches!(self, Self::Group(_))
    }

    pub fn is_individual(self) -> bool {
        matches!(self, Self::Individual(_))
    }

    pub fn group_number(self) -> Option<u8> {
        match self {
            Self::Group(g) => Some(g),
            _ => None,
        }
    }

    pub fn matches_target(self, target_id: u8, subscribed_groups: &BTreeSet<u8>) -> bool {
        match self {
            Self::AllCall => true,
            Self::Individual(id) => id == target_id,
            Self::Group(g) => subscribed_groups.contains(&g),
        }
    }
}

impl fmt::Display for MscDeviceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Individual(id) => write!(f, "设备#{id}"),
            Self::Group(g) => write!(f, "分组#{g}"),
            Self::AllCall => write!(f, "全体广播"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MscFormatCategory {
    Lighting,
    Sound,
    Machinery,
    Video,
    Projection,
    ProcessControl,
    Pyro,
    AllTypes,
}

impl fmt::Display for MscFormatCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Lighting => "灯光",
            Self::Sound => "音频",
            Self::Machinery => "舞台机械",
            Self::Video => "视频",
            Self::Projection => "投影",
            Self::ProcessControl => "工艺控制",
            Self::Pyro => "烟火特效",
            Self::AllTypes => "全部类型",
        };
        write!(f, "{name}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MscCommandFormat {
    LightingGeneral,
    MovingLights,
    ColourChangers,
    Strobes,
    Lasers,
    Chasers,
    SoundGeneral,
    Music,
    CdPlayers,
    EpromPlayback,
    AudioTapeMachines,
    Intercoms,
    Amplifiers,
    AudioEffectsDevices,
    Equalizers,
    MachineryGeneral,
    Lifts,
    Turntables,
    Trusses,
    Robots,
    Animation,
    Floats,
    Breakaways,
    Barges,
    VideoGeneral,
    VideoTapeMachines,
    VideoCassetteMachines,
    VideoDiscPlayers,
    VideoSwitchers,
    VideoEffects,
    VideoCharacterUnits,
    VideoStillStores,
    VideoMonitors,
    ProjectionGeneral,
    FilmProjectors,
    SlideProjectors,
    VideoProjectors,
    Dissolvers,
    ShutterControls,
    ProcessControlGeneral,
    HydraulicOil,
    H2o,
    Co2,
    CompressedAir,
    NaturalGas,
    Fog,
    Smoke,
    CrackedHaze,
    PyroGeneral,
    Fireworks,
    Explosions,
    Flame,
    SmokePots,
    AllTypes,
}

impl MscCommandFormat {
    pub fn from_byte(byte: u8) -> Result<Self, MscError> {
        match byte {
            0x01 => Ok(Self::LightingGeneral),
            0x02 => Ok(Self::MovingLights),
            0x03 => Ok(Self::ColourChangers),
            0x04 => Ok(Self::Strobes),
            0x05 => Ok(Self::Lasers),
            0x06 => Ok(Self::Chasers),
            0x10 => Ok(Self::SoundGeneral),
            0x11 => Ok(Self::Music),
            0x12 => Ok(Self::CdPlayers),
            0x13 => Ok(Self::EpromPlayback),
            0x14 => Ok(Self::AudioTapeMachines),
            0x15 => Ok(Self::Intercoms),
            0x16 => Ok(Self::Amplifiers),
            0x17 => Ok(Self::AudioEffectsDevices),
            0x18 => Ok(Self::Equalizers),
            0x20 => Ok(Self::MachineryGeneral),
            0x21 => Ok(Self::Lifts),
            0x22 => Ok(Self::Turntables),
            0x23 => Ok(Self::Trusses),
            0x24 => Ok(Self::Robots),
            0x25 => Ok(Self::Animation),
            0x26 => Ok(Self::Floats),
            0x27 => Ok(Self::Breakaways),
            0x28 => Ok(Self::Barges),
            0x30 => Ok(Self::VideoGeneral),
            0x31 => Ok(Self::VideoTapeMachines),
            0x32 => Ok(Self::VideoCassetteMachines),
            0x33 => Ok(Self::VideoDiscPlayers),
            0x34 => Ok(Self::VideoSwitchers),
            0x35 => Ok(Self::VideoEffects),
            0x36 => Ok(Self::VideoCharacterUnits),
            0x37 => Ok(Self::VideoStillStores),
            0x38 => Ok(Self::VideoMonitors),
            0x40 => Ok(Self::ProjectionGeneral),
            0x41 => Ok(Self::FilmProjectors),
            0x42 => Ok(Self::SlideProjectors),
            0x43 => Ok(Self::VideoProjectors),
            0x44 => Ok(Self::Dissolvers),
            0x45 => Ok(Self::ShutterControls),
            0x50 => Ok(Self::ProcessControlGeneral),
            0x51 => Ok(Self::HydraulicOil),
            0x52 => Ok(Self::H2o),
            0x53 => Ok(Self::Co2),
            0x54 => Ok(Self::CompressedAir),
            0x55 => Ok(Self::NaturalGas),
            0x56 => Ok(Self::Fog),
            0x57 => Ok(Self::Smoke),
            0x58 => Ok(Self::CrackedHaze),
            0x60 => Ok(Self::PyroGeneral),
            0x61 => Ok(Self::Fireworks),
            0x62 => Ok(Self::Explosions),
            0x63 => Ok(Self::Flame),
            0x64 => Ok(Self::SmokePots),
            0x7F => Ok(Self::AllTypes),
            _ => Err(MscError::UnknownCommandFormat { byte }),
        }
    }

    pub fn to_byte(self) -> u8 {
        match self {
            Self::LightingGeneral => 0x01,
            Self::MovingLights => 0x02,
            Self::ColourChangers => 0x03,
            Self::Strobes => 0x04,
            Self::Lasers => 0x05,
            Self::Chasers => 0x06,
            Self::SoundGeneral => 0x10,
            Self::Music => 0x11,
            Self::CdPlayers => 0x12,
            Self::EpromPlayback => 0x13,
            Self::AudioTapeMachines => 0x14,
            Self::Intercoms => 0x15,
            Self::Amplifiers => 0x16,
            Self::AudioEffectsDevices => 0x17,
            Self::Equalizers => 0x18,
            Self::MachineryGeneral => 0x20,
            Self::Lifts => 0x21,
            Self::Turntables => 0x22,
            Self::Trusses => 0x23,
            Self::Robots => 0x24,
            Self::Animation => 0x25,
            Self::Floats => 0x26,
            Self::Breakaways => 0x27,
            Self::Barges => 0x28,
            Self::VideoGeneral => 0x30,
            Self::VideoTapeMachines => 0x31,
            Self::VideoCassetteMachines => 0x32,
            Self::VideoDiscPlayers => 0x33,
            Self::VideoSwitchers => 0x34,
            Self::VideoEffects => 0x35,
            Self::VideoCharacterUnits => 0x36,
            Self::VideoStillStores => 0x37,
            Self::VideoMonitors => 0x38,
            Self::ProjectionGeneral => 0x40,
            Self::FilmProjectors => 0x41,
            Self::SlideProjectors => 0x42,
            Self::VideoProjectors => 0x43,
            Self::Dissolvers => 0x44,
            Self::ShutterControls => 0x45,
            Self::ProcessControlGeneral => 0x50,
            Self::HydraulicOil => 0x51,
            Self::H2o => 0x52,
            Self::Co2 => 0x53,
            Self::CompressedAir => 0x54,
            Self::NaturalGas => 0x55,
            Self::Fog => 0x56,
            Self::Smoke => 0x57,
            Self::CrackedHaze => 0x58,
            Self::PyroGeneral => 0x60,
            Self::Fireworks => 0x61,
            Self::Explosions => 0x62,
            Self::Flame => 0x63,
            Self::SmokePots => 0x64,
            Self::AllTypes => 0x7F,
        }
    }

    pub fn category(self) -> MscFormatCategory {
        match self.to_byte() {
            0x01..=0x06 => MscFormatCategory::Lighting,
            0x10..=0x18 => MscFormatCategory::Sound,
            0x20..=0x28 => MscFormatCategory::Machinery,
            0x30..=0x38 => MscFormatCategory::Video,
            0x40..=0x45 => MscFormatCategory::Projection,
            0x50..=0x58 => MscFormatCategory::ProcessControl,
            0x60..=0x64 => MscFormatCategory::Pyro,
            _ => MscFormatCategory::AllTypes,
        }
    }

    pub fn is_category_general(self) -> bool {
        matches!(
            self,
            Self::LightingGeneral
                | Self::SoundGeneral
                | Self::MachineryGeneral
                | Self::VideoGeneral
                | Self::ProjectionGeneral
                | Self::ProcessControlGeneral
                | Self::PyroGeneral
                | Self::AllTypes
        )
    }

    pub fn matches_target(self, target: Self) -> bool {
        if self == Self::AllTypes || target == Self::AllTypes || self == target {
            return true;
        }
        self.is_category_general() && self.category() == target.category()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MscCommand {
    Go,
    Stop,
    Resume,
    TimedGo,
    Load,
    Set,
    Fire,
    AllOff,
    Restore,
    Reset,
    GoOff,
    GoJamClock,
    StandbyPlus,
    StandbyMinus,
    SequencePlus,
    SequenceMinus,
    StartClock,
    StopClock,
    ZeroClock,
    SetClock,
    MtcChaseOn,
    MtcChaseOff,
    OpenCueList,
    CloseCueList,
    OpenCuePath,
    CloseCuePath,
}

impl MscCommand {
    pub fn from_byte(byte: u8) -> Result<Self, MscError> {
        match byte {
            0x01 => Ok(Self::Go),
            0x02 => Ok(Self::Stop),
            0x03 => Ok(Self::Resume),
            0x04 => Ok(Self::TimedGo),
            0x05 => Ok(Self::Load),
            0x06 => Ok(Self::Set),
            0x07 => Ok(Self::Fire),
            0x08 => Ok(Self::AllOff),
            0x09 => Ok(Self::Restore),
            0x0A => Ok(Self::Reset),
            0x0B => Ok(Self::GoOff),
            0x10 => Ok(Self::GoJamClock),
            0x11 => Ok(Self::StandbyPlus),
            0x12 => Ok(Self::StandbyMinus),
            0x13 => Ok(Self::SequencePlus),
            0x14 => Ok(Self::SequenceMinus),
            0x15 => Ok(Self::StartClock),
            0x16 => Ok(Self::StopClock),
            0x17 => Ok(Self::ZeroClock),
            0x18 => Ok(Self::SetClock),
            0x19 => Ok(Self::MtcChaseOn),
            0x1A => Ok(Self::MtcChaseOff),
            0x1B => Ok(Self::OpenCueList),
            0x1C => Ok(Self::CloseCueList),
            0x1D => Ok(Self::OpenCuePath),
            0x1E => Ok(Self::CloseCuePath),
            _ => Err(MscError::UnknownCommand { byte }),
        }
    }

    pub fn to_byte(self) -> u8 {
        match self {
            Self::Go => 0x01,
            Self::Stop => 0x02,
            Self::Resume => 0x03,
            Self::TimedGo => 0x04,
            Self::Load => 0x05,
            Self::Set => 0x06,
            Self::Fire => 0x07,
            Self::AllOff => 0x08,
            Self::Restore => 0x09,
            Self::Reset => 0x0A,
            Self::GoOff => 0x0B,
            Self::GoJamClock => 0x10,
            Self::StandbyPlus => 0x11,
            Self::StandbyMinus => 0x12,
            Self::SequencePlus => 0x13,
            Self::SequenceMinus => 0x14,
            Self::StartClock => 0x15,
            Self::StopClock => 0x16,
            Self::ZeroClock => 0x17,
            Self::SetClock => 0x18,
            Self::MtcChaseOn => 0x19,
            Self::MtcChaseOff => 0x1A,
            Self::OpenCueList => 0x1B,
            Self::CloseCueList => 0x1C,
            Self::OpenCuePath => 0x1D,
            Self::CloseCuePath => 0x1E,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Go => "执行",
            Self::Stop => "停止",
            Self::Resume => "恢复",
            Self::TimedGo => "定时执行",
            Self::Load => "预加载",
            Self::Set => "设定参数",
            Self::Fire => "触发宏",
            Self::AllOff => "全部关闭",
            Self::Restore => "还原状态",
            Self::Reset => "复位",
            Self::GoOff => "执行退出",
            Self::GoJamClock => "同步时钟执行",
            Self::StandbyPlus => "待机前进",
            Self::StandbyMinus => "待机后退",
            Self::SequencePlus => "序列前进",
            Self::SequenceMinus => "序列后退",
            Self::StartClock => "启动时钟",
            Self::StopClock => "停止时钟",
            Self::ZeroClock => "时钟归零",
            Self::SetClock => "设定时钟",
            Self::MtcChaseOn => "开启时间码追随",
            Self::MtcChaseOff => "关闭时间码追随",
            Self::OpenCueList => "打开提示列表",
            Self::CloseCueList => "关闭提示列表",
            Self::OpenCuePath => "打开提示路径",
            Self::CloseCuePath => "关闭提示路径",
        }
    }

    pub fn is_transport_command(self) -> bool {
        matches!(
            self,
            Self::Go
                | Self::Stop
                | Self::Resume
                | Self::TimedGo
                | Self::Load
                | Self::Reset
                | Self::GoOff
                | Self::AllOff
                | Self::Restore
        )
    }

    pub fn is_clock_command(self) -> bool {
        matches!(
            self,
            Self::GoJamClock
                | Self::StartClock
                | Self::StopClock
                | Self::ZeroClock
                | Self::SetClock
                | Self::MtcChaseOn
                | Self::MtcChaseOff
        )
    }

    pub fn is_standby_command(self) -> bool {
        matches!(
            self,
            Self::StandbyPlus | Self::StandbyMinus | Self::SequencePlus | Self::SequenceMinus
        )
    }

    pub fn is_cue_list_management(self) -> bool {
        matches!(
            self,
            Self::OpenCueList | Self::CloseCueList | Self::OpenCuePath | Self::CloseCuePath
        )
    }

    pub fn supports_cue_address(self) -> bool {
        matches!(
            self,
            Self::Go
                | Self::Stop
                | Self::Resume
                | Self::TimedGo
                | Self::Load
                | Self::GoOff
                | Self::GoJamClock
                | Self::StandbyPlus
                | Self::StandbyMinus
                | Self::SequencePlus
                | Self::SequenceMinus
                | Self::StartClock
                | Self::StopClock
                | Self::ZeroClock
                | Self::SetClock
                | Self::MtcChaseOn
                | Self::MtcChaseOff
                | Self::OpenCueList
                | Self::CloseCueList
                | Self::OpenCuePath
                | Self::CloseCuePath
        )
    }

    pub fn requires_no_payload(self) -> bool {
        matches!(self, Self::AllOff | Self::Restore | Self::Reset)
    }
}

impl fmt::Display for MscCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MscFrameRate {
    Fps24,
    Fps25,
    Fps30Drop,
    Fps30NonDrop,
}

impl MscFrameRate {
    pub fn from_type_bits(bits: u8) -> Self {
        match bits & 0x03 {
            0 => Self::Fps24,
            1 => Self::Fps25,
            2 => Self::Fps30Drop,
            _ => Self::Fps30NonDrop,
        }
    }

    pub fn to_type_bits(self) -> u8 {
        match self {
            Self::Fps24 => 0,
            Self::Fps25 => 1,
            Self::Fps30Drop => 2,
            Self::Fps30NonDrop => 3,
        }
    }

    pub fn max_frame(self) -> u8 {
        match self {
            Self::Fps24 => 23,
            Self::Fps25 => 24,
            Self::Fps30Drop | Self::Fps30NonDrop => 29,
        }
    }

    pub fn nominal_fps(self) -> u64 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps30Drop | Self::Fps30NonDrop => 30,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MscTimeCode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub subframes: u8,
    pub frame_rate: MscFrameRate,
}

impl MscTimeCode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        subframes: u8,
        frame_rate: MscFrameRate,
    ) -> Result<Self, MscError> {
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            subframes,
            frame_rate,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn zero(frame_rate: MscFrameRate) -> Self {
        Self {
            hours: 0,
            minutes: 0,
            seconds: 0,
            frames: 0,
            subframes: 0,
            frame_rate,
        }
    }

    pub fn validate(&self) -> Result<(), MscError> {
        if self.hours > 23 {
            return Err(MscError::InvalidTimeCodeField {
                field: "小时".to_string(),
                value: self.hours,
                maximum: 23,
            });
        }
        if self.minutes > 59 {
            return Err(MscError::InvalidTimeCodeField {
                field: "分钟".to_string(),
                value: self.minutes,
                maximum: 59,
            });
        }
        if self.seconds > 59 {
            return Err(MscError::InvalidTimeCodeField {
                field: "秒".to_string(),
                value: self.seconds,
                maximum: 59,
            });
        }
        let max_frame = self.frame_rate.max_frame();
        if self.frames > max_frame {
            return Err(MscError::InvalidTimeCodeField {
                field: "帧".to_string(),
                value: self.frames,
                maximum: max_frame,
            });
        }
        if self.subframes > 99 {
            return Err(MscError::InvalidTimeCodeField {
                field: "子帧".to_string(),
                value: self.subframes,
                maximum: 99,
            });
        }
        if self.frame_rate == MscFrameRate::Fps30Drop
            && self.seconds == 0
            && self.minutes % 10 != 0
            && self.frames < 2
        {
            return Err(MscError::InvalidDropFrame {
                minute: self.minutes,
                second: self.seconds,
                frame: self.frames,
            });
        }
        Ok(())
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, MscError> {
        if bytes.len() != 5 {
            return Err(MscError::InvalidTimeCodeLength {
                actual: bytes.len(),
            });
        }
        for (idx, &b) in bytes.iter().enumerate() {
            if b > MSC_MAX_DATA_BYTE {
                return Err(MscError::InvalidDataByte {
                    field: format!("时间码[{idx}]"),
                    byte: b,
                });
            }
        }
        let frame_rate = MscFrameRate::from_type_bits((bytes[0] >> 5) & 0x03);
        let hours = bytes[0] & 0x1F;
        let minutes = bytes[1];
        let seconds = bytes[2];
        let frames = bytes[3];
        let subframes = bytes[4];
        Self::new(hours, minutes, seconds, frames, subframes, frame_rate)
    }

    pub fn to_bytes(&self) -> Result<[u8; 5], MscError> {
        self.validate()?;
        let hr_byte = ((self.frame_rate.to_type_bits() & 0x03) << 5) | (self.hours & 0x1F);
        Ok([
            hr_byte,
            self.minutes,
            self.seconds,
            self.frames,
            self.subframes,
        ])
    }

    pub fn to_total_frames(&self) -> u64 {
        let fps = self.frame_rate.nominal_fps();
        let total_secs =
            u64::from(self.hours) * 3600 + u64::from(self.minutes) * 60 + u64::from(self.seconds);
        let mut total = total_secs * fps + u64::from(self.frames);
        if self.frame_rate == MscFrameRate::Fps30Drop {
            let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
            let dropped = 2 * (total_minutes - total_minutes / 10);
            total = total.saturating_sub(dropped);
        }
        total
    }

    pub fn to_millis(&self) -> u64 {
        let base_ms =
            (u64::from(self.hours) * 3600 + u64::from(self.minutes) * 60 + u64::from(self.seconds))
                * 1000;
        let fps = self.frame_rate.nominal_fps();
        let frame_ms = (u64::from(self.frames) * 1000) / fps;
        let sub_ms = (u64::from(self.subframes) * 10) / fps;
        base_ms + frame_ms + sub_ms
    }

    pub fn from_millis(ms: u64, frame_rate: MscFrameRate) -> Self {
        let total_secs = ms / 1000;
        let rem_ms = ms % 1000;
        let hours = ((total_secs / 3600) % 24) as u8;
        let minutes = ((total_secs % 3600) / 60) as u8;
        let seconds = (total_secs % 60) as u8;
        let fps = frame_rate.nominal_fps();
        let mut frames = ((rem_ms * fps) / 1000).min(u64::from(frame_rate.max_frame())) as u8;
        let subframes = (((rem_ms * fps) % 1000) / 10).min(99) as u8;
        if frame_rate == MscFrameRate::Fps30Drop && seconds == 0 && minutes % 10 != 0 && frames < 2
        {
            frames = 2;
        }
        Self {
            hours,
            minutes,
            seconds,
            frames,
            subframes,
            frame_rate,
        }
    }
}

impl fmt::Display for MscTimeCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sep = if self.frame_rate == MscFrameRate::Fps30Drop {
            ';'
        } else {
            ':'
        };
        write!(
            f,
            "{:02}:{:02}:{:02}{sep}{:02}.{:02}",
            self.hours, self.minutes, self.seconds, self.frames, self.subframes
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MscCueNumber {
    raw: String,
    segments: Vec<u32>,
}

impl MscCueNumber {
    pub fn parse(raw: &str) -> Result<Self, MscError> {
        Self::parse_bytes(raw.as_bytes())
    }

    pub fn parse_bytes(bytes: &[u8]) -> Result<Self, MscError> {
        if bytes.is_empty() {
            return Err(MscError::InvalidCueFormat {
                value: String::new(),
            });
        }
        if bytes.len() > MSC_DEFAULT_MAX_CUE_LEN {
            return Err(MscError::CueTooLong {
                actual: bytes.len(),
                maximum: MSC_DEFAULT_MAX_CUE_LEN,
            });
        }
        for (idx, &b) in bytes.iter().enumerate() {
            if !b.is_ascii_digit() && b != b'.' {
                return Err(MscError::InvalidCueByte {
                    index: idx,
                    byte: b,
                });
            }
        }
        let raw = std::str::from_utf8(bytes)
            .map_err(|_| MscError::InvalidCueFormat {
                value: "非有效字符序列".to_string(),
            })?
            .to_string();
        if raw.starts_with('.') || raw.ends_with('.') || raw.contains("..") {
            return Err(MscError::InvalidCueFormat { value: raw });
        }
        let mut segments = Vec::new();
        for part in raw.split('.') {
            if part.is_empty() {
                return Err(MscError::InvalidCueFormat { value: raw });
            }
            let num = part
                .parse::<u32>()
                .map_err(|_| MscError::InvalidCueFormat { value: raw.clone() })?;
            segments.push(num);
        }
        if segments.len() > MSC_DEFAULT_MAX_CUE_SEGMENTS {
            return Err(MscError::TooManyCueSegments {
                actual: segments.len(),
                maximum: MSC_DEFAULT_MAX_CUE_SEGMENTS,
            });
        }
        Ok(Self { raw, segments })
    }

    pub fn as_str(&self) -> &str {
        &self.raw
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.raw.as_bytes()
    }

    pub fn segments(&self) -> &[u32] {
        &self.segments
    }

    pub fn depth(&self) -> usize {
        self.segments.len()
    }

    pub fn major(&self) -> u32 {
        self.segments.first().copied().unwrap_or(0)
    }

    pub fn is_sub_cue(&self) -> bool {
        self.segments.len() > 1
    }

    pub fn parent(&self) -> Option<Self> {
        if self.segments.len() <= 1 {
            return None;
        }
        let parent_segments = self.segments[..self.segments.len() - 1].to_vec();
        let raw = parent_segments
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(".");
        Some(Self {
            raw,
            segments: parent_segments,
        })
    }
}

impl Ord for MscCueNumber {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let common = self.segments.len().min(other.segments.len());
        for i in 0..common {
            match self.segments[i].cmp(&other.segments[i]) {
                std::cmp::Ordering::Equal => {}
                ord => return ord,
            }
        }
        self.segments
            .len()
            .cmp(&other.segments.len())
            .then_with(|| self.raw.cmp(&other.raw))
    }
}

impl PartialOrd for MscCueNumber {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for MscCueNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.raw)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct MscCueAddress {
    pub cue_number: Option<MscCueNumber>,
    pub cue_list: Option<MscCueNumber>,
    pub cue_path: Option<MscCueNumber>,
}

impl MscCueAddress {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn with_cue(cue_number: MscCueNumber) -> Self {
        Self {
            cue_number: Some(cue_number),
            cue_list: None,
            cue_path: None,
        }
    }

    pub fn with_cue_and_list(cue_number: MscCueNumber, cue_list: MscCueNumber) -> Self {
        Self {
            cue_number: Some(cue_number),
            cue_list: Some(cue_list),
            cue_path: None,
        }
    }

    pub fn full(cue_number: MscCueNumber, cue_list: MscCueNumber, cue_path: MscCueNumber) -> Self {
        Self {
            cue_number: Some(cue_number),
            cue_list: Some(cue_list),
            cue_path: Some(cue_path),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.cue_number.is_none() && self.cue_list.is_none() && self.cue_path.is_none()
    }

    pub fn validate(&self) -> Result<(), MscError> {
        if self.cue_list.is_some() && self.cue_number.is_none() {
            return Err(MscError::InvalidAddressHierarchy {
                detail: "指定提示列表时必须同时提供提示号".to_string(),
            });
        }
        if self.cue_path.is_some() && self.cue_list.is_none() {
            return Err(MscError::InvalidAddressHierarchy {
                detail: "指定提示路径时必须同时提供提示列表".to_string(),
            });
        }
        Ok(())
    }

    pub fn decode_bytes(bytes: &[u8]) -> Result<Self, MscError> {
        if bytes.is_empty() {
            return Ok(Self::empty());
        }
        let mut parts: Vec<&[u8]> = Vec::new();
        let mut start = 0usize;
        let mut separators = 0usize;
        for (idx, &b) in bytes.iter().enumerate() {
            if b == MSC_PAYLOAD_SEPARATOR {
                separators += 1;
                if separators > 2 {
                    return Err(MscError::TooManyAddressSeparators { actual: separators });
                }
                parts.push(&bytes[start..idx]);
                start = idx + 1;
            }
        }
        parts.push(&bytes[start..]);
        let cue_number = match parts.first() {
            Some(slice) if !slice.is_empty() => Some(MscCueNumber::parse_bytes(slice)?),
            _ => {
                return Err(MscError::InvalidAddressHierarchy {
                    detail: "提示号段不能为空".to_string(),
                });
            }
        };
        let cue_list = match parts.get(1) {
            Some(slice) if !slice.is_empty() => Some(MscCueNumber::parse_bytes(slice)?),
            Some(_) => {
                return Err(MscError::InvalidAddressHierarchy {
                    detail: "提示列表段不能为空".to_string(),
                });
            }
            None => None,
        };
        let cue_path = match parts.get(2) {
            Some(slice) if !slice.is_empty() => Some(MscCueNumber::parse_bytes(slice)?),
            Some(_) => {
                return Err(MscError::InvalidAddressHierarchy {
                    detail: "提示路径段不能为空".to_string(),
                });
            }
            None => None,
        };
        let address = Self {
            cue_number,
            cue_list,
            cue_path,
        };
        address.validate()?;
        Ok(address)
    }

    pub fn encode_bytes(&self, out: &mut Vec<u8>) -> Result<(), MscError> {
        self.validate()?;
        if let Some(cue) = &self.cue_number {
            out.extend_from_slice(cue.as_bytes());
        }
        if let Some(list) = &self.cue_list {
            out.push(MSC_PAYLOAD_SEPARATOR);
            out.extend_from_slice(list.as_bytes());
        }
        if let Some(path) = &self.cue_path {
            out.push(MSC_PAYLOAD_SEPARATOR);
            out.extend_from_slice(path.as_bytes());
        }
        Ok(())
    }

    pub fn list_key(&self) -> MscListKey {
        MscListKey {
            cue_list: self.cue_list.clone(),
            cue_path: self.cue_path.clone(),
        }
    }
}

impl fmt::Display for MscCueAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.cue_number, &self.cue_list, &self.cue_path) {
            (None, None, None) => write!(f, "当前提示"),
            (Some(c), None, None) => write!(f, "Q:{c}"),
            (Some(c), Some(l), None) => write!(f, "Q:{c}/L:{l}"),
            (Some(c), Some(l), Some(p)) => write!(f, "Q:{c}/L:{l}/P:{p}"),
            _ => write!(f, "无效地址"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct MscListKey {
    pub cue_list: Option<MscCueNumber>,
    pub cue_path: Option<MscCueNumber>,
}

impl MscListKey {
    pub fn primary() -> Self {
        Self {
            cue_list: None,
            cue_path: None,
        }
    }

    pub fn with_list(cue_list: MscCueNumber) -> Self {
        Self {
            cue_list: Some(cue_list),
            cue_path: None,
        }
    }

    pub fn with_list_and_path(cue_list: MscCueNumber, cue_path: MscCueNumber) -> Self {
        Self {
            cue_list: Some(cue_list),
            cue_path: Some(cue_path),
        }
    }
}

impl fmt::Display for MscListKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.cue_list, &self.cue_path) {
            (None, None) => write!(f, "默认列表"),
            (Some(l), None) => write!(f, "列表:{l}"),
            (Some(l), Some(p)) => write!(f, "列表:{l}/路径:{p}"),
            (None, Some(p)) => write!(f, "路径:{p}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MscCommandPayload {
    Empty,
    CueAddress(MscCueAddress),
    TimedGo {
        time_code: MscTimeCode,
        address: MscCueAddress,
    },
    Set {
        control_number: u16,
        control_value: u16,
        time_code: Option<MscTimeCode>,
    },
    Fire {
        macro_number: u8,
    },
    Clock {
        time_code: Option<MscTimeCode>,
        address: MscCueAddress,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MscMessage {
    pub device_id: MscDeviceId,
    pub command_format: MscCommandFormat,
    pub command: MscCommand,
    pub payload: MscCommandPayload,
}

impl MscMessage {
    pub fn new(
        device_id: MscDeviceId,
        command_format: MscCommandFormat,
        command: MscCommand,
        payload: MscCommandPayload,
    ) -> Result<Self, MscError> {
        let msg = Self {
            device_id,
            command_format,
            command,
            payload,
        };
        msg.validate()?;
        Ok(msg)
    }

    pub fn validate(&self) -> Result<(), MscError> {
        self.device_id.validate()?;
        match (&self.command, &self.payload) {
            (
                MscCommand::AllOff | MscCommand::Restore | MscCommand::Reset,
                MscCommandPayload::Empty,
            ) => Ok(()),
            (MscCommand::TimedGo, MscCommandPayload::TimedGo { time_code, address }) => {
                time_code.validate()?;
                address.validate()
            }
            (
                MscCommand::Set,
                MscCommandPayload::Set {
                    control_number,
                    control_value,
                    time_code,
                },
            ) => {
                if *control_number > 0x3FFF {
                    return Err(MscError::ControlValueOutOfRange {
                        field: "控制编号".to_string(),
                        value: *control_number,
                    });
                }
                if *control_value > 0x3FFF {
                    return Err(MscError::ControlValueOutOfRange {
                        field: "控制值".to_string(),
                        value: *control_value,
                    });
                }
                if let Some(tc) = time_code {
                    tc.validate()?;
                }
                Ok(())
            }
            (MscCommand::Fire, MscCommandPayload::Fire { macro_number }) => {
                if *macro_number > MSC_MAX_DATA_BYTE {
                    return Err(MscError::MacroOutOfRange {
                        value: *macro_number,
                    });
                }
                Ok(())
            }
            (
                MscCommand::SetClock | MscCommand::GoJamClock,
                MscCommandPayload::Clock { time_code, address },
            ) => {
                if let Some(tc) = time_code {
                    tc.validate()?;
                }
                address.validate()
            }
            (cmd, MscCommandPayload::CueAddress(addr)) if cmd.supports_cue_address() => {
                addr.validate()
            }
            (cmd, MscCommandPayload::Empty) if cmd.supports_cue_address() => Ok(()),
            (cmd, _) => Err(MscError::UnsupportedCommandForPayload {
                command: cmd.label_zh().to_string(),
            }),
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, MscError> {
        self.validate()?;
        let mut out = Vec::with_capacity(24);
        out.push(SYSEX_START);
        out.push(UNIVERSAL_REAL_TIME_ID);
        out.push(self.device_id.to_byte());
        out.push(MSC_SUB_ID_1);
        out.push(self.command_format.to_byte());
        out.push(self.command.to_byte());
        match &self.payload {
            MscCommandPayload::Empty => {}
            MscCommandPayload::CueAddress(addr) => {
                addr.encode_bytes(&mut out)?;
            }
            MscCommandPayload::TimedGo { time_code, address } => {
                out.extend_from_slice(&time_code.to_bytes()?);
                address.encode_bytes(&mut out)?;
            }
            MscCommandPayload::Set {
                control_number,
                control_value,
                time_code,
            } => {
                out.push((control_number & 0x7F) as u8);
                out.push(((control_number >> 7) & 0x7F) as u8);
                out.push((control_value & 0x7F) as u8);
                out.push(((control_value >> 7) & 0x7F) as u8);
                if let Some(tc) = time_code {
                    out.extend_from_slice(&tc.to_bytes()?);
                }
            }
            MscCommandPayload::Fire { macro_number } => {
                out.push(*macro_number);
            }
            MscCommandPayload::Clock { time_code, address } => {
                if let Some(tc) = time_code {
                    out.extend_from_slice(&tc.to_bytes()?);
                }
                address.encode_bytes(&mut out)?;
            }
        }
        out.push(SYSEX_END);
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, MscError> {
        if bytes.len() < MSC_MIN_FRAME_LEN {
            return Err(MscError::FrameTooShort {
                actual: bytes.len(),
                minimum: MSC_MIN_FRAME_LEN,
            });
        }
        if bytes[0] != SYSEX_START {
            return Err(MscError::MissingSysExStart { byte: bytes[0] });
        }
        let last = bytes[bytes.len() - 1];
        if last != SYSEX_END {
            return Err(MscError::MissingSysExEnd { byte: last });
        }
        for (idx, &b) in bytes[1..bytes.len() - 1].iter().enumerate() {
            if b >= 0x80 {
                return Err(MscError::UnexpectedStatusByte {
                    index: idx + 1,
                    byte: b,
                });
            }
        }
        if bytes[1] != UNIVERSAL_REAL_TIME_ID {
            return Err(MscError::InvalidUniversalId { byte: bytes[1] });
        }
        let device_id = MscDeviceId::from_byte(bytes[2])?;
        if bytes[3] != MSC_SUB_ID_1 {
            return Err(MscError::InvalidSubId { byte: bytes[3] });
        }
        let command_format = MscCommandFormat::from_byte(bytes[4])?;
        let command = MscCommand::from_byte(bytes[5])?;
        let body = &bytes[6..bytes.len() - 1];
        let payload = decode_command_payload(command, body)?;
        Ok(Self {
            device_id,
            command_format,
            command,
            payload,
        })
    }

    pub fn target_address(&self) -> Option<&MscCueAddress> {
        match &self.payload {
            MscCommandPayload::CueAddress(addr) => Some(addr),
            MscCommandPayload::TimedGo { address, .. } => Some(address),
            MscCommandPayload::Clock { address, .. } => Some(address),
            _ => None,
        }
    }
}

fn decode_command_payload(command: MscCommand, body: &[u8]) -> Result<MscCommandPayload, MscError> {
    if command.requires_no_payload() {
        if !body.is_empty() {
            return Err(MscError::TrailingBytes { count: body.len() });
        }
        return Ok(MscCommandPayload::Empty);
    }
    match command {
        MscCommand::TimedGo => {
            if body.len() < 5 {
                return Err(MscError::InvalidTimeCodeLength { actual: body.len() });
            }
            let time_code = MscTimeCode::from_bytes(&body[..5])?;
            let address = MscCueAddress::decode_bytes(&body[5..])?;
            Ok(MscCommandPayload::TimedGo { time_code, address })
        }
        MscCommand::Set => {
            if body.len() != 4 && body.len() != 9 {
                return Err(MscError::InvalidPayloadLength {
                    command: command.label_zh().to_string(),
                    actual: body.len(),
                });
            }
            let control_number = u16::from(body[0]) | (u16::from(body[1]) << 7);
            let control_value = u16::from(body[2]) | (u16::from(body[3]) << 7);
            let time_code = if body.len() == 9 {
                Some(MscTimeCode::from_bytes(&body[4..9])?)
            } else {
                None
            };
            Ok(MscCommandPayload::Set {
                control_number,
                control_value,
                time_code,
            })
        }
        MscCommand::Fire => {
            if body.len() != 1 {
                return Err(MscError::InvalidPayloadLength {
                    command: command.label_zh().to_string(),
                    actual: body.len(),
                });
            }
            Ok(MscCommandPayload::Fire {
                macro_number: body[0],
            })
        }
        MscCommand::SetClock | MscCommand::GoJamClock => {
            if body.is_empty() {
                return Ok(MscCommandPayload::Clock {
                    time_code: None,
                    address: MscCueAddress::empty(),
                });
            }
            if body.len() < 5 {
                return Err(MscError::InvalidTimeCodeLength { actual: body.len() });
            }
            let time_code = MscTimeCode::from_bytes(&body[..5])?;
            let address = MscCueAddress::decode_bytes(&body[5..])?;
            Ok(MscCommandPayload::Clock {
                time_code: Some(time_code),
                address,
            })
        }
        _ => {
            if body.is_empty() {
                Ok(MscCommandPayload::Empty)
            } else {
                Ok(MscCommandPayload::CueAddress(MscCueAddress::decode_bytes(
                    body,
                )?))
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct MscStreamDecoder {
    buffer: Vec<u8>,
    in_sysex: bool,
    max_len: usize,
    decoded_count: u64,
    error_count: u64,
    realtime_ignored: u64,
}

impl Default for MscStreamDecoder {
    fn default() -> Self {
        Self::new(MSC_DEFAULT_MAX_SYSEX_LEN)
    }
}

impl MscStreamDecoder {
    pub fn new(max_len: usize) -> Self {
        Self {
            buffer: Vec::new(),
            in_sysex: false,
            max_len: max_len.max(MSC_MIN_FRAME_LEN),
            decoded_count: 0,
            error_count: 0,
            realtime_ignored: 0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer.clear();
        self.in_sysex = false;
    }

    pub fn decoded_count(&self) -> u64 {
        self.decoded_count
    }

    pub fn error_count(&self) -> u64 {
        self.error_count
    }

    pub fn realtime_ignored(&self) -> u64 {
        self.realtime_ignored
    }

    pub fn feed_byte(&mut self, byte: u8) -> Option<Result<MscMessage, MscError>> {
        if byte >= MSC_MIN_REAL_TIME_STATUS {
            self.realtime_ignored += 1;
            return None;
        }
        if byte == SYSEX_START {
            let had_open = self.in_sysex;
            self.buffer.clear();
            self.buffer.push(byte);
            self.in_sysex = true;
            if had_open {
                self.error_count += 1;
                return Some(Err(MscError::StreamInterrupted { byte }));
            }
            return None;
        }
        if !self.in_sysex {
            return None;
        }
        if byte == SYSEX_END {
            self.buffer.push(byte);
            self.in_sysex = false;
            let result = MscMessage::decode(&self.buffer);
            self.buffer.clear();
            match &result {
                Ok(_) => self.decoded_count += 1,
                Err(_) => self.error_count += 1,
            }
            return Some(result);
        }
        if byte >= 0x80 {
            self.buffer.clear();
            self.in_sysex = false;
            self.error_count += 1;
            return Some(Err(MscError::StreamInterrupted { byte }));
        }
        if self.buffer.len() >= self.max_len {
            self.buffer.clear();
            self.in_sysex = false;
            self.error_count += 1;
            return Some(Err(MscError::BufferOverflow {
                maximum: self.max_len,
            }));
        }
        self.buffer.push(byte);
        None
    }

    pub fn feed_slice(&mut self, bytes: &[u8]) -> Vec<Result<MscMessage, MscError>> {
        let mut results = Vec::new();
        for &b in bytes {
            if let Some(res) = self.feed_byte(b) {
                results.push(res);
            }
        }
        results
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MscCueState {
    Idle,
    Loaded,
    Standby,
    Running,
    Paused,
    Completed,
    Stopped,
    Aborted,
}

impl fmt::Display for MscCueState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Idle => "空闲",
            Self::Loaded => "已预加载",
            Self::Standby => "待机",
            Self::Running => "运行中",
            Self::Paused => "已暂停",
            Self::Completed => "已完成",
            Self::Stopped => "已停止",
            Self::Aborted => "已中止",
        };
        write!(f, "{text}")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MscCueEntry {
    pub cue_number: MscCueNumber,
    pub title: String,
    pub fade_in_ms: u64,
    pub hold_ms: u64,
    pub fade_out_ms: u64,
    pub follow_cue: Option<MscCueNumber>,
    pub state: MscCueState,
    pub elapsed_ms: u64,
    pub active_duration_ms: u64,
    pub progress_ratio: f64,
    pub trigger_count: u64,
}

impl MscCueEntry {
    pub fn new(
        cue_number: MscCueNumber,
        title: impl Into<String>,
        fade_in_ms: u64,
        hold_ms: u64,
        fade_out_ms: u64,
    ) -> Self {
        let active_duration_ms = fade_in_ms
            .saturating_add(hold_ms)
            .saturating_add(fade_out_ms);
        Self {
            cue_number,
            title: title.into(),
            fade_in_ms,
            hold_ms,
            fade_out_ms,
            follow_cue: None,
            state: MscCueState::Idle,
            elapsed_ms: 0,
            active_duration_ms,
            progress_ratio: 0.0,
            trigger_count: 0,
        }
    }

    pub fn with_follow_cue(mut self, next: MscCueNumber) -> Self {
        self.follow_cue = Some(next);
        self
    }

    pub fn nominal_duration_ms(&self) -> u64 {
        self.fade_in_ms
            .saturating_add(self.hold_ms)
            .saturating_add(self.fade_out_ms)
    }

    pub fn start(&mut self, override_duration_ms: Option<u64>) {
        self.state = MscCueState::Running;
        self.elapsed_ms = 0;
        self.active_duration_ms =
            override_duration_ms.unwrap_or_else(|| self.nominal_duration_ms());
        self.progress_ratio = if self.active_duration_ms == 0 {
            1.0
        } else {
            0.0
        };
        self.trigger_count = self.trigger_count.saturating_add(1);
    }

    pub fn advance(&mut self, delta_ms: u64) -> bool {
        if self.state != MscCueState::Running {
            return false;
        }
        self.elapsed_ms = self.elapsed_ms.saturating_add(delta_ms);
        if self.active_duration_ms == 0 || self.elapsed_ms >= self.active_duration_ms {
            self.elapsed_ms = self.active_duration_ms;
            self.progress_ratio = 1.0;
            self.state = MscCueState::Completed;
            return true;
        }
        self.progress_ratio = self.elapsed_ms as f64 / self.active_duration_ms as f64;
        false
    }

    pub fn reset(&mut self) {
        self.state = MscCueState::Idle;
        self.elapsed_ms = 0;
        self.active_duration_ms = self.nominal_duration_ms();
        self.progress_ratio = 0.0;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MscCueList {
    key: MscListKey,
    cues: BTreeMap<MscCueNumber, MscCueEntry>,
    active_cue: Option<MscCueNumber>,
    standby_cue: Option<MscCueNumber>,
    is_open: bool,
}

impl MscCueList {
    pub fn new(key: MscListKey) -> Self {
        Self {
            key,
            cues: BTreeMap::new(),
            active_cue: None,
            standby_cue: None,
            is_open: true,
        }
    }

    pub fn key(&self) -> &MscListKey {
        &self.key
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn set_open(&mut self, open: bool) {
        self.is_open = open;
    }

    pub fn len(&self) -> usize {
        self.cues.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cues.is_empty()
    }

    pub fn insert(&mut self, entry: MscCueEntry) -> Result<(), MscError> {
        if self.cues.contains_key(&entry.cue_number) {
            return Err(MscError::DuplicateCue {
                address: entry.cue_number.to_string(),
            });
        }
        let num = entry.cue_number.clone();
        self.cues.insert(num.clone(), entry);
        if self.standby_cue.is_none() {
            self.standby_cue = Some(num);
        }
        Ok(())
    }

    pub fn get(&self, cue_number: &MscCueNumber) -> Option<&MscCueEntry> {
        self.cues.get(cue_number)
    }

    pub fn get_mut(&mut self, cue_number: &MscCueNumber) -> Option<&mut MscCueEntry> {
        self.cues.get_mut(cue_number)
    }

    pub fn first_cue(&self) -> Option<&MscCueNumber> {
        self.cues.keys().next()
    }

    pub fn last_cue(&self) -> Option<&MscCueNumber> {
        self.cues.keys().next_back()
    }

    pub fn next_cue_after(&self, current: &MscCueNumber) -> Option<MscCueNumber> {
        let mut found = false;
        for k in self.cues.keys() {
            if found {
                return Some(k.clone());
            }
            if k == current {
                found = true;
            }
        }
        None
    }

    pub fn prev_cue_before(&self, current: &MscCueNumber) -> Option<MscCueNumber> {
        let mut prev: Option<MscCueNumber> = None;
        for k in self.cues.keys() {
            if k == current {
                return prev;
            }
            prev = Some(k.clone());
        }
        None
    }

    pub fn active_cue(&self) -> Option<&MscCueNumber> {
        self.active_cue.as_ref()
    }

    pub fn standby_cue(&self) -> Option<&MscCueNumber> {
        self.standby_cue.as_ref()
    }

    pub fn entries(&self) -> impl Iterator<Item = &MscCueEntry> {
        self.cues.values()
    }

    pub fn validate_integrity(&self) -> MscValidationReport {
        let mut missing_follow_links = Vec::new();
        let mut empty_title_cues = Vec::new();
        let mut zero_duration_cues = Vec::new();
        for entry in self.cues.values() {
            if entry.title.trim().is_empty() {
                empty_title_cues.push(entry.cue_number.to_string());
            }
            if entry.nominal_duration_ms() == 0 {
                zero_duration_cues.push(entry.cue_number.to_string());
            }
            if let Some(target) = &entry.follow_cue
                && !self.cues.contains_key(target)
            {
                missing_follow_links.push(format!("{} -> {}", entry.cue_number, target));
            }
        }
        MscValidationReport {
            list_key: self.key.to_string(),
            total_cues: self.cues.len(),
            missing_follow_links,
            empty_title_cues,
            zero_duration_cues,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MscValidationReport {
    pub list_key: String,
    pub total_cues: usize,
    pub missing_follow_links: Vec<String>,
    pub empty_title_cues: Vec<String>,
    pub zero_duration_cues: Vec<String>,
}

impl MscValidationReport {
    pub fn is_clean(&self) -> bool {
        self.missing_follow_links.is_empty()
            && self.empty_title_cues.is_empty()
            && self.zero_duration_cues.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MscAuditEvent {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub command: MscCommand,
    pub list_key: String,
    pub cue_number: Option<String>,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MscControllerStats {
    pub messages_received: u64,
    pub messages_ignored: u64,
    pub messages_applied: u64,
    pub messages_rejected: u64,
    pub cues_triggered: u64,
    pub cues_completed: u64,
    pub macros_fired: u64,
    pub controls_updated: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MscShowSnapshot {
    pub device_id: u8,
    pub clock_running: bool,
    pub clock_ms: u64,
    pub mtc_chase: bool,
    pub list_count: usize,
    pub total_cues: usize,
    pub running_cues: usize,
    pub standby_cues: usize,
    pub completed_cues: usize,
    pub digest: u64,
}

#[derive(Debug, Clone)]
pub struct MscShowController {
    device_id: u8,
    subscribed_groups: BTreeSet<u8>,
    format_filter: BTreeSet<MscCommandFormat>,
    lists: BTreeMap<MscListKey, MscCueList>,
    clock_running: bool,
    clock_ms: u64,
    frame_rate: MscFrameRate,
    mtc_chase: bool,
    fired_macros: Vec<u8>,
    control_values: BTreeMap<u16, u16>,
    audit_log: Vec<MscAuditEvent>,
    max_audit_events: usize,
    next_audit_seq: u64,
    stats: MscControllerStats,
}

impl MscShowController {
    pub fn new(device_id: u8, frame_rate: MscFrameRate) -> Result<Self, MscError> {
        if device_id > MSC_INDIVIDUAL_MAX {
            return Err(MscError::InvalidDeviceId { byte: device_id });
        }
        let mut lists = BTreeMap::new();
        let primary = MscListKey::primary();
        lists.insert(primary.clone(), MscCueList::new(primary));
        Ok(Self {
            device_id,
            subscribed_groups: BTreeSet::new(),
            format_filter: BTreeSet::new(),
            lists,
            clock_running: false,
            clock_ms: 0,
            frame_rate,
            mtc_chase: false,
            fired_macros: Vec::new(),
            control_values: BTreeMap::new(),
            audit_log: Vec::new(),
            max_audit_events: MSC_DEFAULT_MAX_AUDIT_EVENTS,
            next_audit_seq: 1,
            stats: MscControllerStats::default(),
        })
    }

    pub fn device_id(&self) -> u8 {
        self.device_id
    }

    pub fn subscribe_group(&mut self, group: u8) -> Result<(), MscError> {
        if !(1..=15).contains(&group) {
            return Err(MscError::GroupOutOfRange { group });
        }
        self.subscribed_groups.insert(group);
        Ok(())
    }

    pub fn unsubscribe_group(&mut self, group: u8) {
        self.subscribed_groups.remove(&group);
    }

    pub fn add_format_filter(&mut self, format: MscCommandFormat) {
        self.format_filter.insert(format);
    }

    pub fn clear_format_filters(&mut self) {
        self.format_filter.clear();
    }

    pub fn ensure_list(&mut self, key: MscListKey) -> &mut MscCueList {
        self.lists
            .entry(key.clone())
            .or_insert_with(|| MscCueList::new(key))
    }

    pub fn get_list(&self, key: &MscListKey) -> Option<&MscCueList> {
        self.lists.get(key)
    }

    pub fn get_list_mut(&mut self, key: &MscListKey) -> Option<&mut MscCueList> {
        self.lists.get_mut(key)
    }

    pub fn add_cue(&mut self, key: MscListKey, entry: MscCueEntry) -> Result<(), MscError> {
        let list = self.ensure_list(key);
        list.insert(entry)
    }

    pub fn clock_ms(&self) -> u64 {
        self.clock_ms
    }

    pub fn clock_running(&self) -> bool {
        self.clock_running
    }

    pub fn mtc_chase(&self) -> bool {
        self.mtc_chase
    }

    pub fn current_time_code(&self) -> MscTimeCode {
        MscTimeCode::from_millis(self.clock_ms, self.frame_rate)
    }

    pub fn control_value(&self, control_number: u16) -> Option<u16> {
        self.control_values.get(&control_number).copied()
    }

    pub fn fired_macros(&self) -> &[u8] {
        &self.fired_macros
    }

    pub fn audit_log(&self) -> &[MscAuditEvent] {
        &self.audit_log
    }

    pub fn stats(&self) -> MscControllerStats {
        self.stats
    }

    pub fn accepts_message(&self, msg: &MscMessage) -> bool {
        if !msg
            .device_id
            .matches_target(self.device_id, &self.subscribed_groups)
        {
            return false;
        }
        if self.format_filter.is_empty() {
            return true;
        }
        self.format_filter
            .iter()
            .any(|target| msg.command_format.matches_target(*target))
    }

    pub fn apply_bytes(&mut self, bytes: &[u8]) -> Result<bool, MscError> {
        let msg = MscMessage::decode(bytes)?;
        self.apply_message(&msg)
    }

    pub fn apply_message(&mut self, msg: &MscMessage) -> Result<bool, MscError> {
        self.stats.messages_received = self.stats.messages_received.saturating_add(1);
        if !self.accepts_message(msg) {
            self.stats.messages_ignored = self.stats.messages_ignored.saturating_add(1);
            return Ok(false);
        }
        let result = self.dispatch_message(msg);
        match result {
            Ok(()) => {
                self.stats.messages_applied = self.stats.messages_applied.saturating_add(1);
                Ok(true)
            }
            Err(err) => {
                self.stats.messages_rejected = self.stats.messages_rejected.saturating_add(1);
                Err(err)
            }
        }
    }

    fn dispatch_message(&mut self, msg: &MscMessage) -> Result<(), MscError> {
        let address = msg.target_address().cloned().unwrap_or_default();
        let key = address.list_key();
        match &msg.command {
            MscCommand::Go => self.handle_go(&key, address.cue_number.as_ref(), None),
            MscCommand::TimedGo => {
                let duration_ms = match &msg.payload {
                    MscCommandPayload::TimedGo { time_code, .. } => Some(time_code.to_millis()),
                    _ => None,
                };
                self.handle_go(&key, address.cue_number.as_ref(), duration_ms)
            }
            MscCommand::GoJamClock => {
                if let MscCommandPayload::Clock {
                    time_code: Some(tc),
                    ..
                } = &msg.payload
                {
                    self.clock_ms = tc.to_millis();
                    self.clock_running = true;
                }
                self.handle_go(&key, address.cue_number.as_ref(), None)
            }
            MscCommand::Stop => self.handle_stop(&key, address.cue_number.as_ref()),
            MscCommand::Resume => self.handle_resume(&key, address.cue_number.as_ref()),
            MscCommand::Load => self.handle_load(&key, address.cue_number.as_ref()),
            MscCommand::GoOff => self.handle_go_off(&key, address.cue_number.as_ref()),
            MscCommand::Reset => self.handle_reset(),
            MscCommand::AllOff => self.handle_all_off(),
            MscCommand::Restore => self.handle_restore(),
            MscCommand::StandbyPlus | MscCommand::SequencePlus => {
                self.handle_step_standby(&key, true)
            }
            MscCommand::StandbyMinus | MscCommand::SequenceMinus => {
                self.handle_step_standby(&key, false)
            }
            MscCommand::StartClock => {
                if self.clock_running {
                    return Err(MscError::ClockAlreadyRunning);
                }
                self.clock_running = true;
                self.record_audit(MscCommand::StartClock, &key, None, "演出时钟已启动");
                Ok(())
            }
            MscCommand::StopClock => {
                if !self.clock_running {
                    return Err(MscError::ClockNotRunning);
                }
                self.clock_running = false;
                self.record_audit(MscCommand::StopClock, &key, None, "演出时钟已停止");
                Ok(())
            }
            MscCommand::ZeroClock => {
                self.clock_ms = 0;
                self.record_audit(MscCommand::ZeroClock, &key, None, "演出时钟已归零");
                Ok(())
            }
            MscCommand::SetClock => {
                if let MscCommandPayload::Clock {
                    time_code: Some(tc),
                    ..
                } = &msg.payload
                {
                    self.clock_ms = tc.to_millis();
                    self.record_audit(
                        MscCommand::SetClock,
                        &key,
                        None,
                        &format!("时钟设定为 {tc}"),
                    );
                }
                Ok(())
            }
            MscCommand::MtcChaseOn => {
                self.mtc_chase = true;
                self.record_audit(MscCommand::MtcChaseOn, &key, None, "已开启时间码追随");
                Ok(())
            }
            MscCommand::MtcChaseOff => {
                self.mtc_chase = false;
                self.record_audit(MscCommand::MtcChaseOff, &key, None, "已关闭时间码追随");
                Ok(())
            }
            MscCommand::OpenCueList | MscCommand::OpenCuePath => {
                let list = self.ensure_list(key.clone());
                list.set_open(true);
                self.record_audit(msg.command, &key, None, "已打开目标列表");
                Ok(())
            }
            MscCommand::CloseCueList | MscCommand::CloseCuePath => {
                if let Some(list) = self.lists.get_mut(&key) {
                    list.set_open(false);
                    self.record_audit(msg.command, &key, None, "已关闭目标列表");
                    Ok(())
                } else {
                    Err(MscError::CueListNotFound {
                        list_key: key.to_string(),
                    })
                }
            }
            MscCommand::Fire => {
                if let MscCommandPayload::Fire { macro_number } = &msg.payload {
                    self.fired_macros.push(*macro_number);
                    self.stats.macros_fired = self.stats.macros_fired.saturating_add(1);
                    self.record_audit(
                        MscCommand::Fire,
                        &key,
                        None,
                        &format!("已触发宏 #{macro_number}"),
                    );
                }
                Ok(())
            }
            MscCommand::Set => {
                if let MscCommandPayload::Set {
                    control_number,
                    control_value,
                    ..
                } = &msg.payload
                {
                    self.control_values.insert(*control_number, *control_value);
                    self.stats.controls_updated = self.stats.controls_updated.saturating_add(1);
                    self.record_audit(
                        MscCommand::Set,
                        &key,
                        None,
                        &format!("控制 #{control_number} 设为 {control_value}"),
                    );
                }
                Ok(())
            }
        }
    }

    fn handle_go(
        &mut self,
        key: &MscListKey,
        explicit_cue: Option<&MscCueNumber>,
        override_duration_ms: Option<u64>,
    ) -> Result<(), MscError> {
        let list = self
            .lists
            .get_mut(key)
            .ok_or_else(|| MscError::CueListNotFound {
                list_key: key.to_string(),
            })?;
        if list.is_empty() {
            return Err(MscError::EmptyCueList);
        }
        let target_cue = match explicit_cue {
            Some(c) => c.clone(),
            None => list
                .standby_cue
                .clone()
                .or_else(|| list.first_cue().cloned())
                .ok_or(MscError::EmptyCueList)?,
        };
        let entry = list
            .get_mut(&target_cue)
            .ok_or_else(|| MscError::CueNotFound {
                address: target_cue.to_string(),
            })?;
        entry.start(override_duration_ms);
        list.active_cue = Some(target_cue.clone());
        list.standby_cue = list.next_cue_after(&target_cue);
        self.stats.cues_triggered = self.stats.cues_triggered.saturating_add(1);
        let cmd = if override_duration_ms.is_some() {
            MscCommand::TimedGo
        } else {
            MscCommand::Go
        };
        let detail = match override_duration_ms {
            Some(ms) => format!("定时执行提示，持续 {ms} 毫秒"),
            None => "执行提示".to_string(),
        };
        self.record_audit(cmd, key, Some(&target_cue), &detail);
        Ok(())
    }

    fn handle_stop(
        &mut self,
        key: &MscListKey,
        explicit_cue: Option<&MscCueNumber>,
    ) -> Result<(), MscError> {
        let list = self
            .lists
            .get_mut(key)
            .ok_or_else(|| MscError::CueListNotFound {
                list_key: key.to_string(),
            })?;
        let target = explicit_cue
            .cloned()
            .or_else(|| list.active_cue.clone())
            .ok_or_else(|| MscError::InvalidStateTransition {
                from: "无运行提示".to_string(),
                command: "停止".to_string(),
            })?;
        let entry = list.get_mut(&target).ok_or_else(|| MscError::CueNotFound {
            address: target.to_string(),
        })?;
        match entry.state {
            MscCueState::Running | MscCueState::Loaded | MscCueState::Standby => {
                entry.state = MscCueState::Paused;
                self.record_audit(MscCommand::Stop, key, Some(&target), "提示已暂停");
                Ok(())
            }
            other => Err(MscError::InvalidStateTransition {
                from: other.to_string(),
                command: "停止".to_string(),
            }),
        }
    }

    fn handle_resume(
        &mut self,
        key: &MscListKey,
        explicit_cue: Option<&MscCueNumber>,
    ) -> Result<(), MscError> {
        let list = self
            .lists
            .get_mut(key)
            .ok_or_else(|| MscError::CueListNotFound {
                list_key: key.to_string(),
            })?;
        let target = explicit_cue
            .cloned()
            .or_else(|| list.active_cue.clone())
            .ok_or_else(|| MscError::InvalidStateTransition {
                from: "无暂停提示".to_string(),
                command: "恢复".to_string(),
            })?;
        let entry = list.get_mut(&target).ok_or_else(|| MscError::CueNotFound {
            address: target.to_string(),
        })?;
        if entry.state != MscCueState::Paused {
            return Err(MscError::InvalidStateTransition {
                from: entry.state.to_string(),
                command: "恢复".to_string(),
            });
        }
        entry.state = MscCueState::Running;
        self.record_audit(MscCommand::Resume, key, Some(&target), "提示已恢复运行");
        Ok(())
    }

    fn handle_load(
        &mut self,
        key: &MscListKey,
        explicit_cue: Option<&MscCueNumber>,
    ) -> Result<(), MscError> {
        let list = self
            .lists
            .get_mut(key)
            .ok_or_else(|| MscError::CueListNotFound {
                list_key: key.to_string(),
            })?;
        let target = explicit_cue
            .cloned()
            .or_else(|| list.standby_cue.clone())
            .ok_or(MscError::EmptyCueList)?;
        let entry = list.get_mut(&target).ok_or_else(|| MscError::CueNotFound {
            address: target.to_string(),
        })?;
        entry.state = MscCueState::Loaded;
        entry.elapsed_ms = 0;
        entry.progress_ratio = 0.0;
        list.standby_cue = Some(target.clone());
        self.record_audit(MscCommand::Load, key, Some(&target), "提示已预加载");
        Ok(())
    }

    fn handle_go_off(
        &mut self,
        key: &MscListKey,
        explicit_cue: Option<&MscCueNumber>,
    ) -> Result<(), MscError> {
        let list = self
            .lists
            .get_mut(key)
            .ok_or_else(|| MscError::CueListNotFound {
                list_key: key.to_string(),
            })?;
        let target = explicit_cue
            .cloned()
            .or_else(|| list.active_cue.clone())
            .ok_or_else(|| MscError::InvalidStateTransition {
                from: "无活动提示".to_string(),
                command: "执行退出".to_string(),
            })?;
        let entry = list.get_mut(&target).ok_or_else(|| MscError::CueNotFound {
            address: target.to_string(),
        })?;
        entry.state = MscCueState::Stopped;
        entry.progress_ratio = 0.0;
        if list.active_cue.as_ref() == Some(&target) {
            list.active_cue = None;
        }
        self.record_audit(MscCommand::GoOff, key, Some(&target), "提示已退出");
        Ok(())
    }

    fn handle_step_standby(&mut self, key: &MscListKey, forward: bool) -> Result<(), MscError> {
        let list = self
            .lists
            .get_mut(key)
            .ok_or_else(|| MscError::CueListNotFound {
                list_key: key.to_string(),
            })?;
        if list.is_empty() {
            return Err(MscError::EmptyCueList);
        }
        let next = match &list.standby_cue {
            Some(current) if forward => list
                .next_cue_after(current)
                .or_else(|| Some(current.clone())),
            Some(current) => list
                .prev_cue_before(current)
                .or_else(|| Some(current.clone())),
            None if forward => list.first_cue().cloned(),
            None => list.last_cue().cloned(),
        };
        if let Some(cue) = &next {
            if let Some(entry) = list.get_mut(cue)
                && entry.state == MscCueState::Idle
            {
                entry.state = MscCueState::Standby;
            }
            list.standby_cue = Some(cue.clone());
            let cmd = if forward {
                MscCommand::StandbyPlus
            } else {
                MscCommand::StandbyMinus
            };
            self.record_audit(cmd, key, Some(cue), "待机提示已切换");
        }
        Ok(())
    }

    fn handle_all_off(&mut self) -> Result<(), MscError> {
        for list in self.lists.values_mut() {
            for entry in list.cues.values_mut() {
                if matches!(entry.state, MscCueState::Running | MscCueState::Paused) {
                    entry.state = MscCueState::Aborted;
                }
            }
            list.active_cue = None;
        }
        let primary = MscListKey::primary();
        self.record_audit(MscCommand::AllOff, &primary, None, "已全部关闭活动提示");
        Ok(())
    }

    fn handle_restore(&mut self) -> Result<(), MscError> {
        for list in self.lists.values_mut() {
            for entry in list.cues.values_mut() {
                if entry.state == MscCueState::Aborted {
                    entry.state = MscCueState::Stopped;
                }
            }
        }
        let primary = MscListKey::primary();
        self.record_audit(MscCommand::Restore, &primary, None, "已还原中止状态");
        Ok(())
    }

    fn handle_reset(&mut self) -> Result<(), MscError> {
        self.clock_running = false;
        self.clock_ms = 0;
        self.mtc_chase = false;
        for list in self.lists.values_mut() {
            for entry in list.cues.values_mut() {
                entry.reset();
            }
            list.active_cue = None;
            list.standby_cue = list.first_cue().cloned();
            list.is_open = true;
        }
        let primary = MscListKey::primary();
        self.record_audit(MscCommand::Reset, &primary, None, "控制器已完成全量复位");
        Ok(())
    }

    pub fn advance_time(&mut self, delta_ms: u64) -> Vec<(MscListKey, MscCueNumber)> {
        if self.clock_running {
            self.clock_ms = self.clock_ms.saturating_add(delta_ms);
        }
        let mut completed = Vec::new();
        let mut follows: Vec<(MscListKey, MscCueNumber)> = Vec::new();
        for (key, list) in &mut self.lists {
            for entry in list.cues.values_mut() {
                if entry.advance(delta_ms) {
                    completed.push((key.clone(), entry.cue_number.clone()));
                    if let Some(follow) = &entry.follow_cue {
                        follows.push((key.clone(), follow.clone()));
                    }
                }
            }
        }
        self.stats.cues_completed = self
            .stats
            .cues_completed
            .saturating_add(completed.len() as u64);
        for (key, follow_cue) in follows {
            let _ = self.handle_go(&key, Some(&follow_cue), None);
        }
        completed
    }

    pub fn validate_all_lists(&self) -> Vec<MscValidationReport> {
        self.lists
            .values()
            .map(MscCueList::validate_integrity)
            .collect()
    }

    pub fn snapshot(&self) -> MscShowSnapshot {
        let mut total_cues = 0usize;
        let mut running_cues = 0usize;
        let mut standby_cues = 0usize;
        let mut completed_cues = 0usize;
        let mut hash = FNV_OFFSET_BASIS;
        fnv_mix_u8(&mut hash, self.device_id);
        fnv_mix_u8(&mut hash, u8::from(self.clock_running));
        fnv_mix_u64(&mut hash, self.clock_ms);
        for (key, list) in &self.lists {
            fnv_mix_bytes(&mut hash, key.to_string().as_bytes());
            total_cues += list.len();
            for entry in list.entries() {
                fnv_mix_bytes(&mut hash, entry.cue_number.as_bytes());
                fnv_mix_u64(&mut hash, entry.elapsed_ms);
                match entry.state {
                    MscCueState::Running => running_cues += 1,
                    MscCueState::Standby | MscCueState::Loaded => standby_cues += 1,
                    MscCueState::Completed => completed_cues += 1,
                    _ => {}
                }
            }
        }
        MscShowSnapshot {
            device_id: self.device_id,
            clock_running: self.clock_running,
            clock_ms: self.clock_ms,
            mtc_chase: self.mtc_chase,
            list_count: self.lists.len(),
            total_cues,
            running_cues,
            standby_cues,
            completed_cues,
            digest: hash,
        }
    }

    fn record_audit(
        &mut self,
        command: MscCommand,
        key: &MscListKey,
        cue_number: Option<&MscCueNumber>,
        detail: &str,
    ) {
        if self.audit_log.len() >= self.max_audit_events {
            self.audit_log.remove(0);
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(MscAuditEvent {
            sequence: seq,
            timestamp_ms: self.clock_ms,
            command,
            list_key: key.to_string(),
            cue_number: cue_number.map(|c| c.to_string()),
            detail: detail.to_string(),
        });
    }
}

fn fnv_mix_u8(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(FNV_PRIME);
}

fn fnv_mix_u64(hash: &mut u64, value: u64) {
    for b in value.to_le_bytes() {
        fnv_mix_u8(hash, b);
    }
}

fn fnv_mix_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        fnv_mix_u8(hash, b);
    }
}

#[cfg(test)]
mod tests;
