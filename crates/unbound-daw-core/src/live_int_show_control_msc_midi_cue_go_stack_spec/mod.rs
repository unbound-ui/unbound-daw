use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const UNIVERSAL_REALTIME_ID: u8 = 0x7F;
const MSC_SUB_ID_1: u8 = 0x02;
const MIN_MSC_FRAME_LEN: usize = 7;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MscSpecError {
    FrameTooShort {
        actual: usize,
        minimum: usize,
    },
    InvalidSysExBoundary {
        first: u8,
        last: u8,
    },
    InvalidUniversalHeader {
        realtime: u8,
        sub_id: u8,
    },
    InvalidDataByteMsb {
        offset: usize,
        byte: u8,
    },
    InvalidDeviceId(u8),
    UnsupportedCommandFormat(u8),
    UnsupportedCommand(u8),
    InvalidSmpteTimecode {
        reason: String,
    },
    InvalidCueAddress {
        reason: String,
    },
    InvalidMacroNumber(u8),
    CueNotFound {
        cue_key: String,
    },
    DuplicateCueKey {
        cue_key: String,
    },
    InvalidStateTransition {
        current: String,
        command: String,
        reason: String,
    },
    EmergencyInterlockActive {
        reason: String,
    },
    SafetyArmingRequired {
        cue_key: String,
        subsystem: String,
    },
    DoubleGoLockoutBlocked {
        elapsed_ms: u64,
        lockout_window_ms: u64,
    },
    StandbySplitBrainBlocked {
        console_id: String,
    },
    ZoneRouteNotFound {
        zone_name: String,
    },
    AllTargetZonesBlocked {
        cue_key: String,
    },
    InvalidConfiguration {
        reason: String,
    },
}

impl fmt::Display for MscSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FrameTooShort { actual, minimum } => {
                write!(
                    f,
                    "MSC SysEx 帧长度不足：实际 {} 字节，最少需要 {} 字节",
                    actual, minimum
                )
            }
            Self::InvalidSysExBoundary { first, last } => {
                write!(
                    f,
                    "MSC SysEx 帧头或帧尾字节无效：首字节 0x{:02X}，尾字节 0x{:02X}（必须为 0xF0 与 0xF7）",
                    first, last
                )
            }
            Self::InvalidUniversalHeader { realtime, sub_id } => {
                write!(
                    f,
                    "MSC 通用实时头无效：实时标识 0x{:02X}，子标识 0x{:02X}（必须为 0x7F 与 0x02）",
                    realtime, sub_id
                )
            }
            Self::InvalidDataByteMsb { offset, byte } => {
                write!(
                    f,
                    "MSC 负载第 {} 字节最高位非零（0x{:02X}），违反 7 位 SysEx 编码规范",
                    offset, byte
                )
            }
            Self::InvalidDeviceId(id) => {
                write!(f, "MSC 设备标识 0x{:02X} 超出有效范围（0x00..=0x7F）", id)
            }
            Self::UnsupportedCommandFormat(byte) => {
                write!(f, "不支持的 MSC 指令格式字节：0x{:02X}", byte)
            }
            Self::UnsupportedCommand(byte) => {
                write!(f, "不支持的 MSC 指令字节：0x{:02X}", byte)
            }
            Self::InvalidSmpteTimecode { reason } => {
                write!(f, "MSC 定时触发 SMPTE 时间码无效：{}", reason)
            }
            Self::InvalidCueAddress { reason } => {
                write!(f, "MSC Cue 地址编码无效：{}", reason)
            }
            Self::InvalidMacroNumber(num) => {
                write!(f, "MSC 宏编号无效：{}（必须位于 1..=127）", num)
            }
            Self::CueNotFound { cue_key } => {
                write!(f, "Cue 列表中未找到目标条目：{}", cue_key)
            }
            Self::DuplicateCueKey { cue_key } => {
                write!(f, "Cue 列表中已存在重复条目：{}", cue_key)
            }
            Self::InvalidStateTransition {
                current,
                command,
                reason,
            } => {
                write!(
                    f,
                    "当前状态「{}」无法执行指令「{}」：{}",
                    current, command, reason
                )
            }
            Self::EmergencyInterlockActive { reason } => {
                write!(f, "紧急安全联锁已激活，禁止执行舞台触发指令：{}", reason)
            }
            Self::SafetyArmingRequired { cue_key, subsystem } => {
                write!(
                    f,
                    "高危子系统「{}」触发 Cue「{}」前必须完成双钥匙安全解锁",
                    subsystem, cue_key
                )
            }
            Self::DoubleGoLockoutBlocked {
                elapsed_ms,
                lockout_window_ms,
            } => {
                write!(
                    f,
                    "触发防重入双按锁死保护：距上次 GO 仅 {}ms，小于防抖锁定窗口 {}ms",
                    elapsed_ms, lockout_window_ms
                )
            }
            Self::StandbySplitBrainBlocked { console_id } => {
                write!(
                    f,
                    "主备防脑裂拦截：主控台在线健康，拒绝备控台「{}」独立触发",
                    console_id
                )
            }
            Self::ZoneRouteNotFound { zone_name } => {
                write!(f, "子系统分区路由未注册：{}", zone_name)
            }
            Self::AllTargetZonesBlocked { cue_key } => {
                write!(
                    f,
                    "Cue「{}」对应的全部目标子系统分区均已隔离、静音或被安全锁死",
                    cue_key
                )
            }
            Self::InvalidConfiguration { reason } => {
                write!(f, "MSC 舞台安全联锁配置无效：{}", reason)
            }
        }
    }
}

impl std::error::Error for MscSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MscDeviceId {
    Individual(u8),
    Group(u8),
    AllCall,
}

impl MscDeviceId {
    pub fn from_byte(byte: u8) -> Result<Self, MscSpecError> {
        if byte <= 0x6F {
            Ok(Self::Individual(byte))
        } else if (0x70..=0x7E).contains(&byte) {
            Ok(Self::Group(byte - 0x6F))
        } else if byte == 0x7F {
            Ok(Self::AllCall)
        } else {
            Err(MscSpecError::InvalidDeviceId(byte))
        }
    }

    pub fn to_byte(self) -> Result<u8, MscSpecError> {
        match self {
            Self::Individual(id) if id <= 0x6F => Ok(id),
            Self::Individual(id) => Err(MscSpecError::InvalidDeviceId(id)),
            Self::Group(group) if (1..=15).contains(&group) => Ok(0x6F + group),
            Self::Group(group) => Err(MscSpecError::InvalidDeviceId(group)),
            Self::AllCall => Ok(0x7F),
        }
    }

    pub fn matches_endpoint(
        self,
        endpoint_id: MscDeviceId,
        endpoint_groups: &BTreeSet<u8>,
    ) -> bool {
        match self {
            Self::AllCall => true,
            Self::Group(group) => {
                endpoint_id == Self::AllCall
                    || endpoint_id == Self::Group(group)
                    || endpoint_groups.contains(&group)
            }
            Self::Individual(id) => {
                endpoint_id == Self::AllCall || endpoint_id == Self::Individual(id)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SubsystemKind {
    Lighting,
    Sound,
    Video,
    StageMachinery,
    Pyro,
    Intercom,
}

impl SubsystemKind {
    pub fn is_hazardous(self) -> bool {
        matches!(self, Self::StageMachinery | Self::Pyro)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lighting => "灯光子系统",
            Self::Sound => "音响子系统",
            Self::Video => "视频子系统",
            Self::StageMachinery => "舞台机械子系统",
            Self::Pyro => "烟火特效子系统",
            Self::Intercom => "内通提示子系统",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MscCommandFormat {
    LightingStandard,
    MovingLights,
    SoundStandard,
    ShowControlAudio,
    Machinery,
    Video,
    Projection,
    ProcessControl,
    Pyro,
    AllTypes,
}

impl MscCommandFormat {
    pub fn from_byte(byte: u8) -> Result<Self, MscSpecError> {
        match byte {
            0x01 => Ok(Self::LightingStandard),
            0x02 => Ok(Self::MovingLights),
            0x10 => Ok(Self::SoundStandard),
            0x11 => Ok(Self::ShowControlAudio),
            0x20 => Ok(Self::Machinery),
            0x30 => Ok(Self::Video),
            0x40 => Ok(Self::Projection),
            0x50 => Ok(Self::ProcessControl),
            0x60 => Ok(Self::Pyro),
            0x7F => Ok(Self::AllTypes),
            other => Err(MscSpecError::UnsupportedCommandFormat(other)),
        }
    }

    pub fn to_byte(self) -> u8 {
        match self {
            Self::LightingStandard => 0x01,
            Self::MovingLights => 0x02,
            Self::SoundStandard => 0x10,
            Self::ShowControlAudio => 0x11,
            Self::Machinery => 0x20,
            Self::Video => 0x30,
            Self::Projection => 0x40,
            Self::ProcessControl => 0x50,
            Self::Pyro => 0x60,
            Self::AllTypes => 0x7F,
        }
    }

    pub fn subsystem_kind(self) -> Option<SubsystemKind> {
        match self {
            Self::LightingStandard | Self::MovingLights => Some(SubsystemKind::Lighting),
            Self::SoundStandard | Self::ShowControlAudio => Some(SubsystemKind::Sound),
            Self::Machinery => Some(SubsystemKind::StageMachinery),
            Self::Video | Self::Projection => Some(SubsystemKind::Video),
            Self::ProcessControl => Some(SubsystemKind::Intercom),
            Self::Pyro => Some(SubsystemKind::Pyro),
            Self::AllTypes => None,
        }
    }

    pub fn matches_subsystem(self, kind: SubsystemKind) -> bool {
        match self.subsystem_kind() {
            None => true,
            Some(target) => target == kind,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MscCommand {
    Go,
    Stop,
    Resume,
    TimedGo,
    Load,
    Fire,
    AllOff,
    Restore,
    Reset,
    GoOff,
}

impl MscCommand {
    pub fn from_byte(byte: u8) -> Result<Self, MscSpecError> {
        match byte {
            0x01 => Ok(Self::Go),
            0x02 => Ok(Self::Stop),
            0x03 => Ok(Self::Resume),
            0x04 => Ok(Self::TimedGo),
            0x05 => Ok(Self::Load),
            0x07 => Ok(Self::Fire),
            0x08 => Ok(Self::AllOff),
            0x09 => Ok(Self::Restore),
            0x0A => Ok(Self::Reset),
            0x0B => Ok(Self::GoOff),
            other => Err(MscSpecError::UnsupportedCommand(other)),
        }
    }

    pub fn to_byte(self) -> u8 {
        match self {
            Self::Go => 0x01,
            Self::Stop => 0x02,
            Self::Resume => 0x03,
            Self::TimedGo => 0x04,
            Self::Load => 0x05,
            Self::Fire => 0x07,
            Self::AllOff => 0x08,
            Self::Restore => 0x09,
            Self::Reset => 0x0A,
            Self::GoOff => 0x0B,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Go => "GO（触发执行）",
            Self::Stop => "STOP（暂停保持）",
            Self::Resume => "RESUME（恢复执行）",
            Self::TimedGo => "TIMED_GO（定时触发）",
            Self::Load => "LOAD（预加载待命）",
            Self::Fire => "FIRE（宏触发）",
            Self::AllOff => "ALL_OFF（全部关闭）",
            Self::Restore => "RESTORE（状态恢复）",
            Self::Reset => "RESET（复位重置）",
            Self::GoOff => "GO_OFF（退出当前 Cue）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmpteFrameRate {
    Fps24,
    Fps25,
    Fps30Drop,
    Fps30NonDrop,
}

impl SmpteFrameRate {
    pub fn from_type_bits(bits: u8) -> Result<Self, MscSpecError> {
        match bits {
            0 => Ok(Self::Fps24),
            1 => Ok(Self::Fps25),
            2 => Ok(Self::Fps30Drop),
            3 => Ok(Self::Fps30NonDrop),
            other => Err(MscSpecError::InvalidSmpteTimecode {
                reason: format!("帧率类型位 {} 超出 0..=3 范围", other),
            }),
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

    pub fn frames_per_second(self) -> u64 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps30Drop | Self::Fps30NonDrop => 30,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SmpteTimecode {
    pub frame_rate: SmpteFrameRate,
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub subframes: u8,
}

impl SmpteTimecode {
    pub fn new(
        frame_rate: SmpteFrameRate,
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        subframes: u8,
    ) -> Result<Self, MscSpecError> {
        if hours > 23 {
            return Err(MscSpecError::InvalidSmpteTimecode {
                reason: format!("小时值 {} 超出 0..=23 范围", hours),
            });
        }
        if minutes > 59 {
            return Err(MscSpecError::InvalidSmpteTimecode {
                reason: format!("分钟值 {} 超出 0..=59 范围", minutes),
            });
        }
        if seconds > 59 {
            return Err(MscSpecError::InvalidSmpteTimecode {
                reason: format!("秒值 {} 超出 0..=59 范围", seconds),
            });
        }
        let max_fr = frame_rate.max_frame();
        if frames > max_fr {
            return Err(MscSpecError::InvalidSmpteTimecode {
                reason: format!("帧值 {} 超出当前帧率上限 0..={}", frames, max_fr),
            });
        }
        if subframes > 99 {
            return Err(MscSpecError::InvalidSmpteTimecode {
                reason: format!("子帧值 {} 超出 0..=99 范围", subframes),
            });
        }
        Ok(Self {
            frame_rate,
            hours,
            minutes,
            seconds,
            frames,
            subframes,
        })
    }

    pub fn encode_bytes(self) -> Result<[u8; 5], MscSpecError> {
        let validated = Self::new(
            self.frame_rate,
            self.hours,
            self.minutes,
            self.seconds,
            self.frames,
            self.subframes,
        )?;
        let hr_byte = (validated.frame_rate.to_type_bits() << 5) | (validated.hours & 0x1F);
        Ok([
            hr_byte,
            validated.minutes,
            validated.seconds,
            validated.frames,
            validated.subframes,
        ])
    }

    pub fn decode_bytes(bytes: [u8; 5]) -> Result<Self, MscSpecError> {
        let rate_bits = (bytes[0] >> 5) & 0x03;
        let hours = bytes[0] & 0x1F;
        let frame_rate = SmpteFrameRate::from_type_bits(rate_bits)?;
        Self::new(frame_rate, hours, bytes[1], bytes[2], bytes[3], bytes[4])
    }

    pub fn to_approx_ms(self) -> u64 {
        let total_secs =
            u64::from(self.hours) * 3600 + u64::from(self.minutes) * 60 + u64::from(self.seconds);
        let fps = self.frame_rate.frames_per_second();
        let frame_ms = (u64::from(self.frames) * 1000) / fps;
        let subframe_ms = (u64::from(self.subframes) * 10) / fps;
        total_secs * 1000 + frame_ms + subframe_ms
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MscCueAddress {
    pub cue_number: String,
    pub cue_list: Option<String>,
    pub cue_path: Option<String>,
}

fn validate_cue_token(label: &str, value: &str) -> Result<(), MscSpecError> {
    if value.is_empty() {
        return Err(MscSpecError::InvalidCueAddress {
            reason: format!("{} 不能为空", label),
        });
    }
    if value.starts_with('.') || value.ends_with('.') || value.contains("..") {
        return Err(MscSpecError::InvalidCueAddress {
            reason: format!("{}「{}」包含非法小数点位置", label, value),
        });
    }
    for ch in value.chars() {
        if !(ch.is_ascii_digit() || ch == '.') {
            return Err(MscSpecError::InvalidCueAddress {
                reason: format!("{}「{}」包含非 ASCII 数字或小数点字符", label, value),
            });
        }
    }
    Ok(())
}

impl MscCueAddress {
    pub fn new(
        cue_number: String,
        cue_list: Option<String>,
        cue_path: Option<String>,
    ) -> Result<Self, MscSpecError> {
        let addr = Self {
            cue_number,
            cue_list,
            cue_path,
        };
        addr.validate()?;
        Ok(addr)
    }

    pub fn validate(&self) -> Result<(), MscSpecError> {
        validate_cue_token("Cue 编号", &self.cue_number)?;
        if let Some(list) = &self.cue_list {
            validate_cue_token("Cue 列表编号", list)?;
        }
        if let Some(path) = &self.cue_path {
            if self.cue_list.is_none() {
                return Err(MscSpecError::InvalidCueAddress {
                    reason: String::from("存在 Cue 路径时必须同时指定 Cue 列表编号"),
                });
            }
            validate_cue_token("Cue 路径编号", path)?;
        }
        Ok(())
    }

    pub fn canonical_key(&self) -> String {
        let list = match &self.cue_list {
            Some(l) => l.as_str(),
            None => "1",
        };
        match &self.cue_path {
            Some(path) => format!("{}:{}:{}", list, self.cue_number, path),
            None => format!("{}:{}", list, self.cue_number),
        }
    }

    pub fn encode_ascii_fields(&self) -> Result<Vec<u8>, MscSpecError> {
        self.validate()?;
        let mut out = Vec::new();
        out.extend_from_slice(self.cue_number.as_bytes());
        if let Some(list) = &self.cue_list {
            out.push(0x00);
            out.extend_from_slice(list.as_bytes());
            if let Some(path) = &self.cue_path {
                out.push(0x00);
                out.extend_from_slice(path.as_bytes());
            }
        }
        Ok(out)
    }

    pub fn decode_ascii_fields(bytes: &[u8]) -> Result<Option<Self>, MscSpecError> {
        if bytes.is_empty() {
            return Ok(None);
        }
        let segments: Vec<&[u8]> = bytes.split(|b| *b == 0x00).collect();
        if segments.len() > 3 {
            return Err(MscSpecError::InvalidCueAddress {
                reason: format!(
                    "Cue 地址字段分段过多（{} 段，最多允许 3 段）",
                    segments.len()
                ),
            });
        }
        let to_ascii = |seg: &[u8], label: &str| -> Result<String, MscSpecError> {
            match core::str::from_utf8(seg) {
                Ok(s) => Ok(String::from(s)),
                Err(_) => Err(MscSpecError::InvalidCueAddress {
                    reason: format!("{} 包含非法 UTF-8/ASCII 字节", label),
                }),
            }
        };
        let cue_number = to_ascii(segments[0], "Cue 编号")?;
        let cue_list = if segments.len() >= 2 {
            Some(to_ascii(segments[1], "Cue 列表编号")?)
        } else {
            None
        };
        let cue_path = if segments.len() == 3 {
            Some(to_ascii(segments[2], "Cue 路径编号")?)
        } else {
            None
        };
        let addr = Self::new(cue_number, cue_list, cue_path)?;
        Ok(Some(addr))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MscFrame {
    pub device_id: MscDeviceId,
    pub command_format: MscCommandFormat,
    pub command: MscCommand,
    pub timecode: Option<SmpteTimecode>,
    pub cue_address: Option<MscCueAddress>,
    pub macro_number: Option<u8>,
}

impl MscFrame {
    pub fn encode(&self) -> Result<Vec<u8>, MscSpecError> {
        let mut bytes = Vec::with_capacity(24);
        bytes.push(SYSEX_START);
        bytes.push(UNIVERSAL_REALTIME_ID);
        bytes.push(self.device_id.to_byte()?);
        bytes.push(MSC_SUB_ID_1);
        bytes.push(self.command_format.to_byte());
        bytes.push(self.command.to_byte());

        match self.command {
            MscCommand::TimedGo => {
                let tc = match self.timecode {
                    Some(tc) => tc,
                    None => {
                        return Err(MscSpecError::InvalidSmpteTimecode {
                            reason: String::from("TIMED_GO 指令必须携带 5 字节 SMPTE 时间码"),
                        });
                    }
                };
                let tc_bytes = tc.encode_bytes()?;
                bytes.extend_from_slice(&tc_bytes);
                if let Some(addr) = &self.cue_address {
                    bytes.extend_from_slice(&addr.encode_ascii_fields()?);
                }
            }
            MscCommand::Fire => {
                let macro_num = match self.macro_number {
                    Some(n) if (1..=0x7F).contains(&n) => n,
                    Some(n) => return Err(MscSpecError::InvalidMacroNumber(n)),
                    None => return Err(MscSpecError::InvalidMacroNumber(0)),
                };
                bytes.push(macro_num);
            }
            MscCommand::AllOff | MscCommand::Restore | MscCommand::Reset => {
                if self.timecode.is_some() {
                    return Err(MscSpecError::InvalidSmpteTimecode {
                        reason: format!(
                            "指令「{}」不允许携带 SMPTE 时间码",
                            self.command.label_zh()
                        ),
                    });
                }
                if self.cue_address.is_some() {
                    return Err(MscSpecError::InvalidCueAddress {
                        reason: format!(
                            "指令「{}」不允许携带 Cue 地址负载",
                            self.command.label_zh()
                        ),
                    });
                }
            }
            MscCommand::Go
            | MscCommand::Stop
            | MscCommand::Resume
            | MscCommand::Load
            | MscCommand::GoOff => {
                if self.timecode.is_some() {
                    return Err(MscSpecError::InvalidSmpteTimecode {
                        reason: format!(
                            "指令「{}」不允许携带 SMPTE 时间码",
                            self.command.label_zh()
                        ),
                    });
                }
                if let Some(addr) = &self.cue_address {
                    bytes.extend_from_slice(&addr.encode_ascii_fields()?);
                }
            }
        }

        bytes.push(SYSEX_END);
        Ok(bytes)
    }

    pub fn decode(raw: &[u8]) -> Result<Self, MscSpecError> {
        if raw.len() < MIN_MSC_FRAME_LEN {
            return Err(MscSpecError::FrameTooShort {
                actual: raw.len(),
                minimum: MIN_MSC_FRAME_LEN,
            });
        }
        let first = raw[0];
        let last = raw[raw.len() - 1];
        if first != SYSEX_START || last != SYSEX_END {
            return Err(MscSpecError::InvalidSysExBoundary { first, last });
        }
        for (idx, byte) in raw.iter().enumerate().take(raw.len() - 1).skip(1) {
            if (*byte & 0x80) != 0 {
                return Err(MscSpecError::InvalidDataByteMsb {
                    offset: idx,
                    byte: *byte,
                });
            }
        }
        if raw[1] != UNIVERSAL_REALTIME_ID || raw[3] != MSC_SUB_ID_1 {
            return Err(MscSpecError::InvalidUniversalHeader {
                realtime: raw[1],
                sub_id: raw[3],
            });
        }

        let device_id = MscDeviceId::from_byte(raw[2])?;
        let command_format = MscCommandFormat::from_byte(raw[4])?;
        let command = MscCommand::from_byte(raw[5])?;
        let payload = &raw[6..raw.len() - 1];

        match command {
            MscCommand::TimedGo => {
                if payload.len() < 5 {
                    return Err(MscSpecError::InvalidSmpteTimecode {
                        reason: format!(
                            "TIMED_GO 负载不足 5 字节时间码（当前 {} 字节）",
                            payload.len()
                        ),
                    });
                }
                let tc = SmpteTimecode::decode_bytes([
                    payload[0], payload[1], payload[2], payload[3], payload[4],
                ])?;
                let cue_address = MscCueAddress::decode_ascii_fields(&payload[5..])?;
                Ok(Self {
                    device_id,
                    command_format,
                    command,
                    timecode: Some(tc),
                    cue_address,
                    macro_number: None,
                })
            }
            MscCommand::Fire => {
                if payload.len() != 1 || !(1..=0x7F).contains(&payload[0]) {
                    let bad = if payload.is_empty() { 0 } else { payload[0] };
                    return Err(MscSpecError::InvalidMacroNumber(bad));
                }
                Ok(Self {
                    device_id,
                    command_format,
                    command,
                    timecode: None,
                    cue_address: None,
                    macro_number: Some(payload[0]),
                })
            }
            MscCommand::AllOff | MscCommand::Restore | MscCommand::Reset => {
                if !payload.is_empty() {
                    return Err(MscSpecError::InvalidCueAddress {
                        reason: format!(
                            "指令「{}」收到多余负载 {} 字节",
                            command.label_zh(),
                            payload.len()
                        ),
                    });
                }
                Ok(Self {
                    device_id,
                    command_format,
                    command,
                    timecode: None,
                    cue_address: None,
                    macro_number: None,
                })
            }
            MscCommand::Go
            | MscCommand::Stop
            | MscCommand::Resume
            | MscCommand::Load
            | MscCommand::GoOff => {
                let cue_address = MscCueAddress::decode_ascii_fields(payload)?;
                Ok(Self {
                    device_id,
                    command_format,
                    command,
                    timecode: None,
                    cue_address,
                    macro_number: None,
                })
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SubsystemZone {
    FrontOfHouseSound,
    StageMonitorSound,
    BroadcastFeedSound,
    MainStageLighting,
    HouseLighting,
    FollowSpotLighting,
    StageVideoWall,
    BackstageMachinery,
    StagePyro,
    StageIntercom,
    Custom {
        subsystem: SubsystemKind,
        name: String,
    },
}

impl SubsystemZone {
    pub fn subsystem_kind(&self) -> SubsystemKind {
        match self {
            Self::FrontOfHouseSound | Self::StageMonitorSound | Self::BroadcastFeedSound => {
                SubsystemKind::Sound
            }
            Self::MainStageLighting | Self::HouseLighting | Self::FollowSpotLighting => {
                SubsystemKind::Lighting
            }
            Self::StageVideoWall => SubsystemKind::Video,
            Self::BackstageMachinery => SubsystemKind::StageMachinery,
            Self::StagePyro => SubsystemKind::Pyro,
            Self::StageIntercom => SubsystemKind::Intercom,
            Self::Custom { subsystem, .. } => *subsystem,
        }
    }

    pub fn label_zh(&self) -> String {
        match self {
            Self::FrontOfHouseSound => String::from("主扩音响区（FOH）"),
            Self::StageMonitorSound => String::from("舞台返听音响区（Monitor）"),
            Self::BroadcastFeedSound => String::from("转播混音音响区（Broadcast）"),
            Self::MainStageLighting => String::from("主舞台灯光区"),
            Self::HouseLighting => String::from("观众席场灯区"),
            Self::FollowSpotLighting => String::from("追光灯光区"),
            Self::StageVideoWall => String::from("舞台 LED 视频墙区"),
            Self::BackstageMachinery => String::from("后台吊杆机械区"),
            Self::StagePyro => String::from("舞台烟火特效区"),
            Self::StageIntercom => String::from("舞台内通提示区"),
            Self::Custom { subsystem, name } => {
                format!("{}自定义分区「{}」", subsystem.label_zh(), name)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneRouteState {
    Online,
    Muted,
    Isolated,
    SafetyLocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneEndpointConfig {
    pub zone: SubsystemZone,
    pub device_id: MscDeviceId,
    pub group_ids: BTreeSet<u8>,
    pub accepted_formats: BTreeSet<u8>,
    pub state: ZoneRouteState,
    pub preserve_on_estop: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteResolution {
    pub routed_zones: BTreeSet<SubsystemZone>,
    pub suppressed_zones: BTreeMap<SubsystemZone, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubsystemRouter {
    endpoints: BTreeMap<SubsystemZone, ZoneEndpointConfig>,
    cue_list_zone_overrides: BTreeMap<String, BTreeSet<SubsystemZone>>,
}

impl Default for SubsystemRouter {
    fn default() -> Self {
        Self::new()
    }
}

impl SubsystemRouter {
    pub fn new() -> Self {
        Self {
            endpoints: BTreeMap::new(),
            cue_list_zone_overrides: BTreeMap::new(),
        }
    }

    pub fn register_zone(&mut self, config: ZoneEndpointConfig) -> Result<(), MscSpecError> {
        let _ = config.device_id.to_byte()?;
        for group in &config.group_ids {
            if !(1..=15).contains(group) {
                return Err(MscSpecError::InvalidConfiguration {
                    reason: format!(
                        "分区「{}」的组号 {} 超出 1..=15 范围",
                        config.zone.label_zh(),
                        group
                    ),
                });
            }
        }
        self.endpoints.insert(config.zone.clone(), config);
        Ok(())
    }

    pub fn set_zone_state(
        &mut self,
        zone: &SubsystemZone,
        state: ZoneRouteState,
    ) -> Result<(), MscSpecError> {
        match self.endpoints.get_mut(zone) {
            Some(cfg) => {
                cfg.state = state;
                Ok(())
            }
            None => Err(MscSpecError::ZoneRouteNotFound {
                zone_name: zone.label_zh(),
            }),
        }
    }

    pub fn bind_cue_list_zones(
        &mut self,
        cue_list: String,
        zones: BTreeSet<SubsystemZone>,
    ) -> Result<(), MscSpecError> {
        validate_cue_token("Cue 列表编号", &cue_list)?;
        for zone in &zones {
            if !self.endpoints.contains_key(zone) {
                return Err(MscSpecError::ZoneRouteNotFound {
                    zone_name: zone.label_zh(),
                });
            }
        }
        self.cue_list_zone_overrides.insert(cue_list, zones);
        Ok(())
    }

    pub fn lock_hazardous_zones(&mut self) {
        for cfg in self.endpoints.values_mut() {
            if cfg.zone.subsystem_kind().is_hazardous() {
                cfg.state = ZoneRouteState::SafetyLocked;
            }
        }
    }

    pub fn endpoint_state(&self, zone: &SubsystemZone) -> Option<ZoneRouteState> {
        self.endpoints.get(zone).map(|cfg| cfg.state)
    }

    pub fn resolve_targets(
        &self,
        frame: &MscFrame,
        cue: Option<&CueDefinition>,
        estop_active: bool,
    ) -> RouteResolution {
        let mut routed_zones = BTreeSet::new();
        let mut suppressed_zones = BTreeMap::new();

        let candidate_filter: Option<BTreeSet<SubsystemZone>> = match cue {
            Some(c) if !c.target_zones.is_empty() => Some(c.target_zones.clone()),
            Some(c) => self.cue_list_zone_overrides.get(&c.cue_list).cloned(),
            None => match &frame.cue_address {
                Some(addr) => match &addr.cue_list {
                    Some(list) => self.cue_list_zone_overrides.get(list).cloned(),
                    None => None,
                },
                None => None,
            },
        };

        let fmt_byte = frame.command_format.to_byte();
        for (zone, cfg) in &self.endpoints {
            if let Some(allowed) = &candidate_filter {
                if !allowed.contains(zone) {
                    continue;
                }
            }
            if !frame
                .device_id
                .matches_endpoint(cfg.device_id, &cfg.group_ids)
            {
                continue;
            }
            let format_ok = if cfg.accepted_formats.is_empty() {
                frame
                    .command_format
                    .matches_subsystem(zone.subsystem_kind())
            } else {
                frame.command_format == MscCommandFormat::AllTypes
                    || cfg.accepted_formats.contains(&fmt_byte)
            };
            if !format_ok {
                continue;
            }

            if estop_active && !cfg.preserve_on_estop {
                suppressed_zones.insert(zone.clone(), String::from("紧急联锁停机拦截"));
                continue;
            }

            match cfg.state {
                ZoneRouteState::Online => {
                    routed_zones.insert(zone.clone());
                }
                ZoneRouteState::Muted => {
                    suppressed_zones.insert(zone.clone(), String::from("分区当前处于静音屏蔽状态"));
                }
                ZoneRouteState::Isolated => {
                    suppressed_zones.insert(
                        zone.clone(),
                        String::from("分区已人工隔离，拒绝广播与直连触发"),
                    );
                }
                ZoneRouteState::SafetyLocked => {
                    suppressed_zones.insert(zone.clone(), String::from("分区处于安全联锁锁定状态"));
                }
            }
        }

        RouteResolution {
            routed_zones,
            suppressed_zones,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConsoleRole {
    Primary,
    Backup,
}

impl ConsoleRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Primary => "主控台",
            Self::Backup => "热备控台",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedundancyState {
    PrimaryActive,
    BackupFailover,
    PrimaryDegradedBackupOffline,
    BothOffline,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleHealth {
    pub console_id: String,
    pub role: ConsoleRole,
    pub last_heartbeat_ms: u64,
    pub healthy: bool,
}

impl ConsoleHealth {
    pub fn is_alive(&self, now_ms: u64, timeout_ms: u64) -> bool {
        self.healthy && now_ms.saturating_sub(self.last_heartbeat_ms) <= timeout_ms
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedundancyLockoutConfig {
    pub double_go_lockout_ms: u64,
    pub mirror_dedup_window_ms: u64,
    pub heartbeat_timeout_ms: u64,
    pub strict_standby_isolation: bool,
}

impl RedundancyLockoutConfig {
    pub fn validate(&self) -> Result<(), MscSpecError> {
        if self.double_go_lockout_ms == 0 {
            return Err(MscSpecError::InvalidConfiguration {
                reason: String::from("双按防重入锁定窗口 double_go_lockout_ms 必须大于 0"),
            });
        }
        if self.heartbeat_timeout_ms == 0 {
            return Err(MscSpecError::InvalidConfiguration {
                reason: String::from("主备心跳超时阈值 heartbeat_timeout_ms 必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriggerIngressEvent {
    pub console_id: String,
    pub role: ConsoleRole,
    pub timestamp_ms: u64,
    pub sequence_id: u64,
    pub operator_override_double_go: bool,
    pub frame: MscFrame,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedundancyDecision {
    Accept {
        effective_role: ConsoleRole,
        failover_triggered: bool,
    },
    SuppressDuplicateMirror {
        original_console_id: String,
        delta_ms: u64,
    },
    RejectDoubleGoLockout {
        elapsed_ms: u64,
        lockout_window_ms: u64,
    },
    RejectStandbySplitBrain {
        console_id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueStackState {
    Idle,
    Loaded,
    Running,
    TimedPending,
    Paused,
    EmergencyHalted,
}

impl CueStackState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲待机",
            Self::Loaded => "已预加载",
            Self::Running => "正在执行",
            Self::TimedPending => "定时待触发",
            Self::Paused => "已暂停保持",
            Self::EmergencyHalted => "紧急联锁停机",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueDefinition {
    pub cue_number: String,
    pub cue_list: String,
    pub cue_path: Option<String>,
    pub title: String,
    pub target_zones: BTreeSet<SubsystemZone>,
    pub fade_duration_ms: u64,
    pub requires_safety_arm: bool,
    pub allow_double_go_override: bool,
    pub auto_follow_cue: Option<String>,
}

impl CueDefinition {
    pub fn canonical_key(&self) -> String {
        match &self.cue_path {
            Some(path) => format!("{}:{}:{}", self.cue_list, self.cue_number, path),
            None => format!("{}:{}", self.cue_list, self.cue_number),
        }
    }

    pub fn validate(&self) -> Result<(), MscSpecError> {
        validate_cue_token("Cue 编号", &self.cue_number)?;
        validate_cue_token("Cue 列表编号", &self.cue_list)?;
        if let Some(path) = &self.cue_path {
            validate_cue_token("Cue 路径编号", path)?;
        }
        if self.title.trim().is_empty() {
            return Err(MscSpecError::InvalidConfiguration {
                reason: format!("Cue「{}」标题不能为空", self.canonical_key()),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafetyInterlockState {
    pub estop_latched: bool,
    pub estop_reason: Option<String>,
    pub hardware_key_armed: bool,
    pub operator_arm_confirmed: bool,
    pub armed_subsystems: BTreeSet<SubsystemKind>,
}

impl Default for SafetyInterlockState {
    fn default() -> Self {
        Self {
            estop_latched: false,
            estop_reason: None,
            hardware_key_armed: false,
            operator_arm_confirmed: false,
            armed_subsystems: BTreeSet::new(),
        }
    }
}

impl SafetyInterlockState {
    pub fn is_subsystem_armed(&self, kind: SubsystemKind) -> bool {
        !self.estop_latched
            && self.hardware_key_armed
            && self.operator_arm_confirmed
            && self.armed_subsystems.contains(&kind)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingTimedCue {
    pub cue_key: String,
    pub target_timecode: SmpteTimecode,
    pub target_ms: u64,
    pub scheduled_at_ms: u64,
    pub source_frame: MscFrame,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchOutcome {
    pub decision: RedundancyDecision,
    pub previous_state: CueStackState,
    pub current_state: CueStackState,
    pub executed_command: MscCommand,
    pub active_cue_key: Option<String>,
    pub standby_cue_key: Option<String>,
    pub routed_zones: BTreeSet<SubsystemZone>,
    pub suppressed_zones: BTreeMap<SubsystemZone, String>,
    pub emitted_frames: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueAuditRecord {
    pub timestamp_ms: u64,
    pub console_id: String,
    pub command: MscCommand,
    pub cue_key: Option<String>,
    pub outcome_summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GoLockoutRecord {
    timestamp_ms: u64,
    console_id: String,
    role: ConsoleRole,
    command: MscCommand,
    cue_key: String,
    sequence_id: u64,
}

#[derive(Debug, Clone)]
pub struct MscShowController {
    config: RedundancyLockoutConfig,
    primary_health: ConsoleHealth,
    backup_health: ConsoleHealth,
    cues: BTreeMap<String, CueDefinition>,
    cue_order: Vec<String>,
    router: SubsystemRouter,
    interlock: SafetyInterlockState,
    state: CueStackState,
    active_cue_key: Option<String>,
    standby_cue_key: Option<String>,
    pending_timed: Option<PendingTimedCue>,
    last_go: Option<GoLockoutRecord>,
    audit_log: Vec<CueAuditRecord>,
}

impl MscShowController {
    pub fn new(
        config: RedundancyLockoutConfig,
        primary_id: String,
        backup_id: String,
    ) -> Result<Self, MscSpecError> {
        config.validate()?;
        if primary_id.trim().is_empty() || backup_id.trim().is_empty() {
            return Err(MscSpecError::InvalidConfiguration {
                reason: String::from("主控台与热备控台标识不能为空"),
            });
        }
        if primary_id == backup_id {
            return Err(MscSpecError::InvalidConfiguration {
                reason: String::from("主控台与热备控台标识不得相同"),
            });
        }
        Ok(Self {
            config,
            primary_health: ConsoleHealth {
                console_id: primary_id,
                role: ConsoleRole::Primary,
                last_heartbeat_ms: 0,
                healthy: true,
            },
            backup_health: ConsoleHealth {
                console_id: backup_id,
                role: ConsoleRole::Backup,
                last_heartbeat_ms: 0,
                healthy: true,
            },
            cues: BTreeMap::new(),
            cue_order: Vec::new(),
            router: SubsystemRouter::new(),
            interlock: SafetyInterlockState::default(),
            state: CueStackState::Idle,
            active_cue_key: None,
            standby_cue_key: None,
            pending_timed: None,
            last_go: None,
            audit_log: Vec::new(),
        })
    }

    pub fn register_cue(&mut self, cue: CueDefinition) -> Result<String, MscSpecError> {
        cue.validate()?;
        let key = cue.canonical_key();
        if self.cues.contains_key(&key) {
            return Err(MscSpecError::DuplicateCueKey { cue_key: key });
        }
        self.cues.insert(key.clone(), cue);
        self.cue_order.push(key.clone());
        if self.standby_cue_key.is_none() {
            self.standby_cue_key = Some(key.clone());
        }
        Ok(key)
    }

    pub fn router_mut(&mut self) -> &mut SubsystemRouter {
        &mut self.router
    }

    pub fn router(&self) -> &SubsystemRouter {
        &self.router
    }

    pub fn update_heartbeat(&mut self, role: ConsoleRole, timestamp_ms: u64, healthy: bool) {
        match role {
            ConsoleRole::Primary => {
                self.primary_health.last_heartbeat_ms = timestamp_ms;
                self.primary_health.healthy = healthy;
            }
            ConsoleRole::Backup => {
                self.backup_health.last_heartbeat_ms = timestamp_ms;
                self.backup_health.healthy = healthy;
            }
        }
    }

    pub fn redundancy_state(&self, now_ms: u64) -> RedundancyState {
        let p_alive = self
            .primary_health
            .is_alive(now_ms, self.config.heartbeat_timeout_ms);
        let b_alive = self
            .backup_health
            .is_alive(now_ms, self.config.heartbeat_timeout_ms);
        match (p_alive, b_alive) {
            (true, true) => RedundancyState::PrimaryActive,
            (true, false) => RedundancyState::PrimaryDegradedBackupOffline,
            (false, true) => RedundancyState::BackupFailover,
            (false, false) => RedundancyState::BothOffline,
        }
    }

    pub fn set_safety_arm(
        &mut self,
        hardware_key_armed: bool,
        operator_arm_confirmed: bool,
        subsystems: BTreeSet<SubsystemKind>,
    ) {
        self.interlock.hardware_key_armed = hardware_key_armed;
        self.interlock.operator_arm_confirmed = operator_arm_confirmed;
        self.interlock.armed_subsystems = subsystems;
    }

    pub fn engage_estop(&mut self, timestamp_ms: u64, reason: String) -> DispatchOutcome {
        let previous_state = self.state;
        self.interlock.estop_latched = true;
        self.interlock.estop_reason = Some(reason.clone());
        self.interlock.hardware_key_armed = false;
        self.interlock.operator_arm_confirmed = false;
        self.interlock.armed_subsystems.clear();
        self.router.lock_hazardous_zones();
        self.pending_timed = None;
        self.state = CueStackState::EmergencyHalted;

        let all_off_frame = MscFrame {
            device_id: MscDeviceId::AllCall,
            command_format: MscCommandFormat::AllTypes,
            command: MscCommand::AllOff,
            timecode: None,
            cue_address: None,
            macro_number: None,
        };
        let resolution = self.router.resolve_targets(&all_off_frame, None, true);
        let mut emitted = Vec::new();
        if let Ok(encoded) = all_off_frame.encode() {
            emitted.push(encoded);
        }

        self.audit_log.push(CueAuditRecord {
            timestamp_ms,
            console_id: String::from("SAFETY-INTERLOCK"),
            command: MscCommand::AllOff,
            cue_key: self.active_cue_key.clone(),
            outcome_summary: format!("紧急联锁停机触发：{}", reason),
        });

        DispatchOutcome {
            decision: RedundancyDecision::Accept {
                effective_role: ConsoleRole::Primary,
                failover_triggered: false,
            },
            previous_state,
            current_state: self.state,
            executed_command: MscCommand::AllOff,
            active_cue_key: self.active_cue_key.clone(),
            standby_cue_key: self.standby_cue_key.clone(),
            routed_zones: resolution.routed_zones,
            suppressed_zones: resolution.suppressed_zones,
            emitted_frames: emitted,
        }
    }

    pub fn clear_estop(
        &mut self,
        timestamp_ms: u64,
        hardware_key_reset: bool,
    ) -> Result<(), MscSpecError> {
        if !hardware_key_reset {
            return Err(MscSpecError::EmergencyInterlockActive {
                reason: String::from("解除紧急联锁停机必须提供硬件复位钥匙确认"),
            });
        }
        self.interlock.estop_latched = false;
        self.interlock.estop_reason = None;
        self.state = CueStackState::Idle;
        self.active_cue_key = None;
        self.pending_timed = None;
        self.audit_log.push(CueAuditRecord {
            timestamp_ms,
            console_id: String::from("SAFETY-INTERLOCK"),
            command: MscCommand::Reset,
            cue_key: None,
            outcome_summary: String::from("硬件钥匙确认解除紧急联锁停机并恢复空闲待机"),
        });
        Ok(())
    }

    pub fn process_raw_sysex(
        &mut self,
        console_id: String,
        role: ConsoleRole,
        timestamp_ms: u64,
        sequence_id: u64,
        operator_override_double_go: bool,
        raw_sysex: &[u8],
    ) -> Result<DispatchOutcome, MscSpecError> {
        let frame = MscFrame::decode(raw_sysex)?;
        let event = TriggerIngressEvent {
            console_id,
            role,
            timestamp_ms,
            sequence_id,
            operator_override_double_go,
            frame,
        };
        self.process_ingress(event)
    }

    pub fn process_ingress(
        &mut self,
        event: TriggerIngressEvent,
    ) -> Result<DispatchOutcome, MscSpecError> {
        let previous_state = self.state;
        if self.interlock.estop_latched {
            let reason = match &self.interlock.estop_reason {
                Some(r) => r.clone(),
                None => String::from("未说明原因的紧急联锁"),
            };
            return Err(MscSpecError::EmergencyInterlockActive { reason });
        }

        let red_state = self.redundancy_state(event.timestamp_ms);
        let failover_triggered = match event.role {
            ConsoleRole::Primary => false,
            ConsoleRole::Backup => match red_state {
                RedundancyState::BackupFailover | RedundancyState::BothOffline => true,
                RedundancyState::PrimaryActive | RedundancyState::PrimaryDegradedBackupOffline => {
                    if let Some(prev) = &self.last_go {
                        let delta_ms = event.timestamp_ms.saturating_sub(prev.timestamp_ms);
                        let target_key = self.preview_target_cue_key(&event.frame);
                        let is_mirror_dup = prev.role == ConsoleRole::Primary
                            && prev.command == event.frame.command
                            && delta_ms <= self.config.mirror_dedup_window_ms
                            && match target_key {
                                Some(k) => k == prev.cue_key,
                                None => true,
                            };
                        if is_mirror_dup {
                            let decision = RedundancyDecision::SuppressDuplicateMirror {
                                original_console_id: prev.console_id.clone(),
                                delta_ms,
                            };
                            self.audit_log.push(CueAuditRecord {
                                timestamp_ms: event.timestamp_ms,
                                console_id: event.console_id,
                                command: event.frame.command,
                                cue_key: Some(prev.cue_key.clone()),
                                outcome_summary: format!(
                                    "热备镜像重复触发已静默去重（主控台「{}」已于 {}ms 前执行）",
                                    prev.console_id, delta_ms
                                ),
                            });
                            return Ok(DispatchOutcome {
                                decision,
                                previous_state,
                                current_state: self.state,
                                executed_command: event.frame.command,
                                active_cue_key: self.active_cue_key.clone(),
                                standby_cue_key: self.standby_cue_key.clone(),
                                routed_zones: BTreeSet::new(),
                                suppressed_zones: BTreeMap::new(),
                                emitted_frames: Vec::new(),
                            });
                        }
                    }
                    if self.config.strict_standby_isolation {
                        return Err(MscSpecError::StandbySplitBrainBlocked {
                            console_id: event.console_id,
                        });
                    }
                    false
                }
            },
        };

        let decision = RedundancyDecision::Accept {
            effective_role: event.role,
            failover_triggered,
        };

        match event.frame.command {
            MscCommand::Load => self.handle_load(&event, decision, previous_state),
            MscCommand::Go => self.handle_go(&event, decision, previous_state),
            MscCommand::TimedGo => self.handle_timed_go(&event, decision, previous_state),
            MscCommand::Stop => self.handle_stop(&event, decision, previous_state),
            MscCommand::Resume => self.handle_resume(&event, decision, previous_state),
            MscCommand::Reset => self.handle_reset(&event, decision, previous_state),
            MscCommand::AllOff => self.handle_all_off(&event, decision, previous_state),
            MscCommand::GoOff => self.handle_go_off(&event, decision, previous_state),
            MscCommand::Restore | MscCommand::Fire => {
                self.handle_auxiliary(&event, decision, previous_state)
            }
        }
    }

    pub fn tick_timecode(
        &mut self,
        current_tc: SmpteTimecode,
        now_ms: u64,
    ) -> Result<Option<DispatchOutcome>, MscSpecError> {
        if self.interlock.estop_latched {
            return Err(MscSpecError::EmergencyInterlockActive {
                reason: String::from("紧急联锁期间禁止定时时间码自动触发"),
            });
        }
        let pending = match &self.pending_timed {
            Some(p) => p.clone(),
            None => return Ok(None),
        };
        if current_tc.to_approx_ms() < pending.target_ms {
            return Ok(None);
        }

        let cue = match self.cues.get(&pending.cue_key) {
            Some(c) => c.clone(),
            None => {
                return Err(MscSpecError::CueNotFound {
                    cue_key: pending.cue_key,
                });
            }
        };
        self.verify_cue_safety_arming(&cue)?;
        let resolution = self
            .router
            .resolve_targets(&pending.source_frame, Some(&cue), false);
        if resolution.routed_zones.is_empty() {
            return Err(MscSpecError::AllTargetZonesBlocked {
                cue_key: pending.cue_key,
            });
        }

        let previous_state = self.state;
        self.pending_timed = None;
        self.active_cue_key = Some(pending.cue_key.clone());
        self.standby_cue_key = self.next_cue_after(&pending.cue_key);
        self.state = CueStackState::Running;
        let encoded = pending.source_frame.encode()?;

        self.audit_log.push(CueAuditRecord {
            timestamp_ms: now_ms,
            console_id: String::from("SMPTE-TIMECODE-CHASE"),
            command: MscCommand::TimedGo,
            cue_key: Some(pending.cue_key.clone()),
            outcome_summary: format!(
                "SMPTE 时间码到达目标点，自动触发 Cue「{}」（路由 {} 个分区）",
                pending.cue_key,
                resolution.routed_zones.len()
            ),
        });

        Ok(Some(DispatchOutcome {
            decision: RedundancyDecision::Accept {
                effective_role: ConsoleRole::Primary,
                failover_triggered: false,
            },
            previous_state,
            current_state: self.state,
            executed_command: MscCommand::TimedGo,
            active_cue_key: self.active_cue_key.clone(),
            standby_cue_key: self.standby_cue_key.clone(),
            routed_zones: resolution.routed_zones,
            suppressed_zones: resolution.suppressed_zones,
            emitted_frames: vec![encoded],
        }))
    }

    pub fn state(&self) -> CueStackState {
        self.state
    }

    pub fn active_cue_key(&self) -> Option<&str> {
        self.active_cue_key.as_deref()
    }

    pub fn standby_cue_key(&self) -> Option<&str> {
        self.standby_cue_key.as_deref()
    }

    pub fn pending_timed_cue(&self) -> Option<&PendingTimedCue> {
        self.pending_timed.as_ref()
    }

    pub fn safety_interlock(&self) -> &SafetyInterlockState {
        &self.interlock
    }

    pub fn audit_log(&self) -> &[CueAuditRecord] {
        &self.audit_log
    }

    fn preview_target_cue_key(&self, frame: &MscFrame) -> Option<String> {
        match &frame.cue_address {
            Some(addr) => Some(addr.canonical_key()),
            None => self.standby_cue_key.clone(),
        }
    }

    fn resolve_cue_for_command(&self, frame: &MscFrame) -> Result<CueDefinition, MscSpecError> {
        let key = match &frame.cue_address {
            Some(addr) => addr.canonical_key(),
            None => match &self.standby_cue_key {
                Some(k) => k.clone(),
                None => match self.cue_order.first() {
                    Some(first) => first.clone(),
                    None => {
                        return Err(MscSpecError::CueNotFound {
                            cue_key: String::from("<空列表>"),
                        });
                    }
                },
            },
        };
        match self.cues.get(&key) {
            Some(cue) => Ok(cue.clone()),
            None => Err(MscSpecError::CueNotFound { cue_key: key }),
        }
    }

    fn next_cue_after(&self, current_key: &str) -> Option<String> {
        if let Some(cue) = self.cues.get(current_key) {
            if let Some(auto_next) = &cue.auto_follow_cue {
                if self.cues.contains_key(auto_next) {
                    return Some(auto_next.clone());
                }
            }
        }
        let pos = self.cue_order.iter().position(|k| k == current_key)?;
        self.cue_order.get(pos + 1).cloned()
    }

    fn verify_cue_safety_arming(&self, cue: &CueDefinition) -> Result<(), MscSpecError> {
        if !cue.requires_safety_arm {
            let mut hazard_found = None;
            for zone in &cue.target_zones {
                let kind = zone.subsystem_kind();
                if kind.is_hazardous() && !self.interlock.is_subsystem_armed(kind) {
                    hazard_found = Some(kind);
                    break;
                }
            }
            if let Some(kind) = hazard_found {
                return Err(MscSpecError::SafetyArmingRequired {
                    cue_key: cue.canonical_key(),
                    subsystem: String::from(kind.label_zh()),
                });
            }
            return Ok(());
        }

        if !self.interlock.hardware_key_armed || !self.interlock.operator_arm_confirmed {
            return Err(MscSpecError::SafetyArmingRequired {
                cue_key: cue.canonical_key(),
                subsystem: String::from("高危演出安全联锁组"),
            });
        }

        for zone in &cue.target_zones {
            let kind = zone.subsystem_kind();
            if kind.is_hazardous() && !self.interlock.is_subsystem_armed(kind) {
                return Err(MscSpecError::SafetyArmingRequired {
                    cue_key: cue.canonical_key(),
                    subsystem: String::from(kind.label_zh()),
                });
            }
        }
        Ok(())
    }

    fn check_double_go_lockout(
        &self,
        event: &TriggerIngressEvent,
        cue: &CueDefinition,
    ) -> Result<(), MscSpecError> {
        if let Some(prev) = &self.last_go {
            let elapsed_ms = event.timestamp_ms.saturating_sub(prev.timestamp_ms);
            if elapsed_ms < self.config.double_go_lockout_ms {
                let override_allowed =
                    event.operator_override_double_go && cue.allow_double_go_override;
                if !override_allowed {
                    return Err(MscSpecError::DoubleGoLockoutBlocked {
                        elapsed_ms,
                        lockout_window_ms: self.config.double_go_lockout_ms,
                    });
                }
            }
        }
        Ok(())
    }

    fn handle_load(
        &mut self,
        event: &TriggerIngressEvent,
        decision: RedundancyDecision,
        previous_state: CueStackState,
    ) -> Result<DispatchOutcome, MscSpecError> {
        let cue = self.resolve_cue_for_command(&event.frame)?;
        let cue_key = cue.canonical_key();
        let resolution = self.router.resolve_targets(&event.frame, Some(&cue), false);
        self.standby_cue_key = Some(cue_key.clone());
        if matches!(
            self.state,
            CueStackState::Idle | CueStackState::Loaded | CueStackState::Paused
        ) {
            self.state = CueStackState::Loaded;
        }
        let encoded = event.frame.encode()?;
        self.audit_log.push(CueAuditRecord {
            timestamp_ms: event.timestamp_ms,
            console_id: event.console_id.clone(),
            command: MscCommand::Load,
            cue_key: Some(cue_key.clone()),
            outcome_summary: format!("预加载 Cue「{}」进入待命状态", cue_key),
        });
        Ok(DispatchOutcome {
            decision,
            previous_state,
            current_state: self.state,
            executed_command: MscCommand::Load,
            active_cue_key: self.active_cue_key.clone(),
            standby_cue_key: self.standby_cue_key.clone(),
            routed_zones: resolution.routed_zones,
            suppressed_zones: resolution.suppressed_zones,
            emitted_frames: vec![encoded],
        })
    }

    fn handle_go(
        &mut self,
        event: &TriggerIngressEvent,
        decision: RedundancyDecision,
        previous_state: CueStackState,
    ) -> Result<DispatchOutcome, MscSpecError> {
        let cue = self.resolve_cue_for_command(&event.frame)?;
        let cue_key = cue.canonical_key();
        self.check_double_go_lockout(event, &cue)?;
        self.verify_cue_safety_arming(&cue)?;
        let resolution = self.router.resolve_targets(&event.frame, Some(&cue), false);
        if resolution.routed_zones.is_empty() {
            return Err(MscSpecError::AllTargetZonesBlocked { cue_key });
        }

        self.pending_timed = None;
        self.active_cue_key = Some(cue_key.clone());
        self.standby_cue_key = self.next_cue_after(&cue_key);
        self.state = CueStackState::Running;
        self.last_go = Some(GoLockoutRecord {
            timestamp_ms: event.timestamp_ms,
            console_id: event.console_id.clone(),
            role: event.role,
            command: MscCommand::Go,
            cue_key: cue_key.clone(),
            sequence_id: event.sequence_id,
        });

        let encoded = event.frame.encode()?;
        self.audit_log.push(CueAuditRecord {
            timestamp_ms: event.timestamp_ms,
            console_id: event.console_id.clone(),
            command: MscCommand::Go,
            cue_key: Some(cue_key.clone()),
            outcome_summary: format!(
                "由{}「{}」触发执行 Cue「{}」，路由 {} 个分区",
                event.role.label_zh(),
                event.console_id,
                cue_key,
                resolution.routed_zones.len()
            ),
        });
        Ok(DispatchOutcome {
            decision,
            previous_state,
            current_state: self.state,
            executed_command: MscCommand::Go,
            active_cue_key: self.active_cue_key.clone(),
            standby_cue_key: self.standby_cue_key.clone(),
            routed_zones: resolution.routed_zones,
            suppressed_zones: resolution.suppressed_zones,
            emitted_frames: vec![encoded],
        })
    }

    fn handle_timed_go(
        &mut self,
        event: &TriggerIngressEvent,
        decision: RedundancyDecision,
        previous_state: CueStackState,
    ) -> Result<DispatchOutcome, MscSpecError> {
        let tc = match event.frame.timecode {
            Some(tc) => tc,
            None => {
                return Err(MscSpecError::InvalidSmpteTimecode {
                    reason: String::from("TIMED_GO 缺少 SMPTE 时间码"),
                });
            }
        };
        let cue = self.resolve_cue_for_command(&event.frame)?;
        let cue_key = cue.canonical_key();
        self.check_double_go_lockout(event, &cue)?;
        self.verify_cue_safety_arming(&cue)?;
        let resolution = self.router.resolve_targets(&event.frame, Some(&cue), false);
        if resolution.routed_zones.is_empty() {
            return Err(MscSpecError::AllTargetZonesBlocked { cue_key });
        }

        self.pending_timed = Some(PendingTimedCue {
            cue_key: cue_key.clone(),
            target_timecode: tc,
            target_ms: tc.to_approx_ms(),
            scheduled_at_ms: event.timestamp_ms,
            source_frame: event.frame.clone(),
        });
        self.state = CueStackState::TimedPending;
        self.last_go = Some(GoLockoutRecord {
            timestamp_ms: event.timestamp_ms,
            console_id: event.console_id.clone(),
            role: event.role,
            command: MscCommand::TimedGo,
            cue_key: cue_key.clone(),
            sequence_id: event.sequence_id,
        });

        let encoded = event.frame.encode()?;
        self.audit_log.push(CueAuditRecord {
            timestamp_ms: event.timestamp_ms,
            console_id: event.console_id.clone(),
            command: MscCommand::TimedGo,
            cue_key: Some(cue_key.clone()),
            outcome_summary: format!(
                "已挂起定时触发 Cue「{}」，目标时间码 {:02}:{:02}:{:02}:{:02}",
                cue_key, tc.hours, tc.minutes, tc.seconds, tc.frames
            ),
        });
        Ok(DispatchOutcome {
            decision,
            previous_state,
            current_state: self.state,
            executed_command: MscCommand::TimedGo,
            active_cue_key: self.active_cue_key.clone(),
            standby_cue_key: self.standby_cue_key.clone(),
            routed_zones: resolution.routed_zones,
            suppressed_zones: resolution.suppressed_zones,
            emitted_frames: vec![encoded],
        })
    }

    fn handle_stop(
        &mut self,
        event: &TriggerIngressEvent,
        decision: RedundancyDecision,
        previous_state: CueStackState,
    ) -> Result<DispatchOutcome, MscSpecError> {
        if !matches!(
            self.state,
            CueStackState::Running | CueStackState::TimedPending
        ) {
            return Err(MscSpecError::InvalidStateTransition {
                current: String::from(self.state.label_zh()),
                command: String::from(MscCommand::Stop.label_zh()),
                reason: String::from("仅在「正在执行」或「定时待触发」状态下允许暂停"),
            });
        }
        let target_cue = self.active_cue_key.as_ref().and_then(|k| self.cues.get(k));
        let resolution = self.router.resolve_targets(&event.frame, target_cue, false);
        self.pending_timed = None;
        self.state = CueStackState::Paused;
        let encoded = event.frame.encode()?;
        self.audit_log.push(CueAuditRecord {
            timestamp_ms: event.timestamp_ms,
            console_id: event.console_id.clone(),
            command: MscCommand::Stop,
            cue_key: self.active_cue_key.clone(),
            outcome_summary: String::from("演出 Cue 执行已暂停保持"),
        });
        Ok(DispatchOutcome {
            decision,
            previous_state,
            current_state: self.state,
            executed_command: MscCommand::Stop,
            active_cue_key: self.active_cue_key.clone(),
            standby_cue_key: self.standby_cue_key.clone(),
            routed_zones: resolution.routed_zones,
            suppressed_zones: resolution.suppressed_zones,
            emitted_frames: vec![encoded],
        })
    }

    fn handle_resume(
        &mut self,
        event: &TriggerIngressEvent,
        decision: RedundancyDecision,
        previous_state: CueStackState,
    ) -> Result<DispatchOutcome, MscSpecError> {
        if self.state != CueStackState::Paused {
            return Err(MscSpecError::InvalidStateTransition {
                current: String::from(self.state.label_zh()),
                command: String::from(MscCommand::Resume.label_zh()),
                reason: String::from("仅在「已暂停保持」状态下允许恢复执行"),
            });
        }
        let active_cue = match &self.active_cue_key {
            Some(k) => self.cues.get(k).cloned(),
            None => None,
        };
        if let Some(cue) = &active_cue {
            self.verify_cue_safety_arming(cue)?;
        }
        let resolution = self
            .router
            .resolve_targets(&event.frame, active_cue.as_ref(), false);
        self.state = CueStackState::Running;
        let encoded = event.frame.encode()?;
        self.audit_log.push(CueAuditRecord {
            timestamp_ms: event.timestamp_ms,
            console_id: event.console_id.clone(),
            command: MscCommand::Resume,
            cue_key: self.active_cue_key.clone(),
            outcome_summary: String::from("已从暂停状态恢复 Cue 执行"),
        });
        Ok(DispatchOutcome {
            decision,
            previous_state,
            current_state: self.state,
            executed_command: MscCommand::Resume,
            active_cue_key: self.active_cue_key.clone(),
            standby_cue_key: self.standby_cue_key.clone(),
            routed_zones: resolution.routed_zones,
            suppressed_zones: resolution.suppressed_zones,
            emitted_frames: vec![encoded],
        })
    }

    fn handle_reset(
        &mut self,
        event: &TriggerIngressEvent,
        decision: RedundancyDecision,
        previous_state: CueStackState,
    ) -> Result<DispatchOutcome, MscSpecError> {
        let resolution = self.router.resolve_targets(&event.frame, None, false);
        self.state = CueStackState::Idle;
        self.active_cue_key = None;
        self.pending_timed = None;
        self.last_go = None;
        self.standby_cue_key = self.cue_order.first().cloned();
        let encoded = event.frame.encode()?;
        self.audit_log.push(CueAuditRecord {
            timestamp_ms: event.timestamp_ms,
            console_id: event.console_id.clone(),
            command: MscCommand::Reset,
            cue_key: None,
            outcome_summary: String::from("Cue 列表状态机已复位至首条待命并清空防重入计数"),
        });
        Ok(DispatchOutcome {
            decision,
            previous_state,
            current_state: self.state,
            executed_command: MscCommand::Reset,
            active_cue_key: None,
            standby_cue_key: self.standby_cue_key.clone(),
            routed_zones: resolution.routed_zones,
            suppressed_zones: resolution.suppressed_zones,
            emitted_frames: vec![encoded],
        })
    }

    fn handle_all_off(
        &mut self,
        event: &TriggerIngressEvent,
        decision: RedundancyDecision,
        previous_state: CueStackState,
    ) -> Result<DispatchOutcome, MscSpecError> {
        let resolution = self.router.resolve_targets(&event.frame, None, false);
        self.state = CueStackState::Idle;
        self.active_cue_key = None;
        self.pending_timed = None;
        let encoded = event.frame.encode()?;
        self.audit_log.push(CueAuditRecord {
            timestamp_ms: event.timestamp_ms,
            console_id: event.console_id.clone(),
            command: MscCommand::AllOff,
            cue_key: None,
            outcome_summary: String::from("已广播 ALL_OFF 关闭受控分区输出"),
        });
        Ok(DispatchOutcome {
            decision,
            previous_state,
            current_state: self.state,
            executed_command: MscCommand::AllOff,
            active_cue_key: None,
            standby_cue_key: self.standby_cue_key.clone(),
            routed_zones: resolution.routed_zones,
            suppressed_zones: resolution.suppressed_zones,
            emitted_frames: vec![encoded],
        })
    }

    fn handle_go_off(
        &mut self,
        event: &TriggerIngressEvent,
        decision: RedundancyDecision,
        previous_state: CueStackState,
    ) -> Result<DispatchOutcome, MscSpecError> {
        let target_cue = match &event.frame.cue_address {
            Some(addr) => self.cues.get(&addr.canonical_key()),
            None => self.active_cue_key.as_ref().and_then(|k| self.cues.get(k)),
        };
        let resolution = self.router.resolve_targets(&event.frame, target_cue, false);
        self.active_cue_key = None;
        self.state = CueStackState::Idle;
        let encoded = event.frame.encode()?;
        self.audit_log.push(CueAuditRecord {
            timestamp_ms: event.timestamp_ms,
            console_id: event.console_id.clone(),
            command: MscCommand::GoOff,
            cue_key: target_cue.map(|c| c.canonical_key()),
            outcome_summary: String::from("已执行 GO_OFF 退出目标 Cue"),
        });
        Ok(DispatchOutcome {
            decision,
            previous_state,
            current_state: self.state,
            executed_command: MscCommand::GoOff,
            active_cue_key: None,
            standby_cue_key: self.standby_cue_key.clone(),
            routed_zones: resolution.routed_zones,
            suppressed_zones: resolution.suppressed_zones,
            emitted_frames: vec![encoded],
        })
    }

    fn handle_auxiliary(
        &mut self,
        event: &TriggerIngressEvent,
        decision: RedundancyDecision,
        previous_state: CueStackState,
    ) -> Result<DispatchOutcome, MscSpecError> {
        let resolution = self.router.resolve_targets(&event.frame, None, false);
        let encoded = event.frame.encode()?;
        self.audit_log.push(CueAuditRecord {
            timestamp_ms: event.timestamp_ms,
            console_id: event.console_id.clone(),
            command: event.frame.command,
            cue_key: self.active_cue_key.clone(),
            outcome_summary: format!("已转发辅助指令「{}」", event.frame.command.label_zh()),
        });
        Ok(DispatchOutcome {
            decision,
            previous_state,
            current_state: self.state,
            executed_command: event.frame.command,
            active_cue_key: self.active_cue_key.clone(),
            standby_cue_key: self.standby_cue_key.clone(),
            routed_zones: resolution.routed_zones,
            suppressed_zones: resolution.suppressed_zones,
            emitted_frames: vec![encoded],
        })
    }
}

#[cfg(test)]
mod tests;
