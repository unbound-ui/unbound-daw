use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MmcBridgeError {
    EmptyFrame,
    InvalidFraming,
    NotUniversalRealTime,
    UnsupportedSubId(u8),
    InvalidDataByte {
        offset: usize,
        value: u8,
    },
    InvalidDeviceId(u8),
    InvalidPayloadLength {
        command: String,
        expected: usize,
        actual: usize,
    },
    InvalidTimecode(String),
    UnsupportedCommand(u8),
    InvalidTrackMask(String),
    InvalidConfig(String),
    UnknownSession(String),
}

impl fmt::Display for MmcBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyFrame => write!(f, "MMC SysEx 帧为空"),
            Self::InvalidFraming => {
                write!(
                    f,
                    "MMC SysEx 帧头或帧尾标记无效，必须以 F0 起始并以 F7 结束"
                )
            }
            Self::NotUniversalRealTime => write!(f, "SysEx 制造商标识不是通用实时消息（0x7F）"),
            Self::UnsupportedSubId(sub_id) => write!(f, "不支持的 MMC 子标识字节：0x{sub_id:02X}"),
            Self::InvalidDataByte { offset, value } => {
                write!(
                    f,
                    "第 {offset} 字节不是合法的 7 位 MIDI 数据字节：0x{value:02X}"
                )
            }
            Self::InvalidDeviceId(id) => write!(f, "MMC 设备地址超出 7 位范围：0x{id:02X}"),
            Self::InvalidPayloadLength {
                command,
                expected,
                actual,
            } => write!(
                f,
                "MMC 命令 {command} 载荷长度非法：期望 {expected} 字节，实际 {actual} 字节"
            ),
            Self::InvalidTimecode(detail) => write!(f, "MMC 时间码非法：{detail}"),
            Self::UnsupportedCommand(opcode) => {
                write!(f, "不支持的 MMC 命令操作码：0x{opcode:02X}")
            }
            Self::InvalidTrackMask(detail) => write!(f, "MMC 录音就绪音轨掩码非法：{detail}"),
            Self::InvalidConfig(detail) => write!(f, "MMC 从机桥接配置非法：{detail}"),
            Self::UnknownSession(session_id) => {
                write!(f, "未找到对应的 MMC 从机会话：{session_id}")
            }
        }
    }
}

impl Error for MmcBridgeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MmcFrameRate {
    Fps24,
    Fps25,
    Fps30DropFrame,
    Fps30NonDrop,
}

impl MmcFrameRate {
    pub fn from_hr_bits(hr_byte: u8) -> Result<Self, MmcBridgeError> {
        let bits = (hr_byte >> 5) & 0x03;
        match bits {
            0 => Ok(Self::Fps24),
            1 => Ok(Self::Fps25),
            2 => Ok(Self::Fps30DropFrame),
            3 => Ok(Self::Fps30NonDrop),
            _ => Err(MmcBridgeError::InvalidTimecode(String::from(
                "帧率编码位无效",
            ))),
        }
    }

    pub fn to_hr_bits(self) -> u8 {
        match self {
            Self::Fps24 => 0,
            Self::Fps25 => 1,
            Self::Fps30DropFrame => 2,
            Self::Fps30NonDrop => 3,
        }
    }

    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps30DropFrame | Self::Fps30NonDrop => 30,
        }
    }

    pub fn nominal_fps_f64(self) -> f64 {
        match self {
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps30DropFrame => 29.97,
            Self::Fps30NonDrop => 30.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MmcTimecode {
    pub rate: MmcFrameRate,
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub subframes: u8,
}

impl MmcTimecode {
    pub fn new(
        rate: MmcFrameRate,
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        subframes: u8,
    ) -> Result<Self, MmcBridgeError> {
        if hours > 23 {
            return Err(MmcBridgeError::InvalidTimecode(format!(
                "小时超出范围（0..=23）：{hours}"
            )));
        }
        if minutes > 59 {
            return Err(MmcBridgeError::InvalidTimecode(format!(
                "分钟超出范围（0..=59）：{minutes}"
            )));
        }
        if seconds > 59 {
            return Err(MmcBridgeError::InvalidTimecode(format!(
                "秒超出范围（0..=59）：{seconds}"
            )));
        }
        let fps = rate.nominal_fps();
        if frames >= fps {
            return Err(MmcBridgeError::InvalidTimecode(format!(
                "帧号超出当前帧率上限（0..{fps}）：{frames}"
            )));
        }
        if subframes > 99 {
            return Err(MmcBridgeError::InvalidTimecode(format!(
                "子帧超出范围（0..=99）：{subframes}"
            )));
        }
        if rate == MmcFrameRate::Fps30DropFrame
            && minutes % 10 != 0
            && seconds == 0
            && (frames == 0 || frames == 1)
        {
            return Err(MmcBridgeError::InvalidTimecode(String::from(
                "30fps 丢帧时间码在非整十分钟的 00 秒处不能包含 00 或 01 帧",
            )));
        }
        Ok(Self {
            rate,
            hours,
            minutes,
            seconds,
            frames,
            subframes,
        })
    }

    pub fn zero(rate: MmcFrameRate) -> Self {
        Self {
            rate,
            hours: 0,
            minutes: 0,
            seconds: 0,
            frames: 0,
            subframes: 0,
        }
    }

    pub fn encode_standard_bytes(self) -> [u8; 5] {
        let hr = (self.rate.to_hr_bits() << 5) | (self.hours & 0x1F);
        [hr, self.minutes, self.seconds, self.frames, self.subframes]
    }

    pub fn decode_standard_bytes(bytes: &[u8]) -> Result<Self, MmcBridgeError> {
        if bytes.len() != 5 {
            return Err(MmcBridgeError::InvalidPayloadLength {
                command: String::from("LocateTarget"),
                expected: 5,
                actual: bytes.len(),
            });
        }
        let rate = MmcFrameRate::from_hr_bits(bytes[0])?;
        let hours = bytes[0] & 0x1F;
        Self::new(rate, hours, bytes[1], bytes[2], bytes[3], bytes[4])
    }

    pub fn to_total_frames(self) -> u64 {
        let fps = u64::from(self.rate.nominal_fps());
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let raw_frames =
            (total_minutes * 60 + u64::from(self.seconds)) * fps + u64::from(self.frames);
        if self.rate == MmcFrameRate::Fps30DropFrame {
            let dropped = 2 * (total_minutes - (total_minutes / 10));
            raw_frames.saturating_sub(dropped)
        } else {
            raw_frames
        }
    }

    pub fn to_samples(self, sample_rate_hz: u32) -> u64 {
        let total_frames = self.to_total_frames() as f64 + f64::from(self.subframes) / 100.0;
        let seconds = total_frames / self.rate.nominal_fps_f64();
        let samples = (seconds * f64::from(sample_rate_hz)).round();
        if samples.is_finite() && samples >= 0.0 {
            samples as u64
        } else {
            0
        }
    }

    pub fn is_within_tolerance(self, other: Self, max_frame_delta: u64) -> bool {
        self.to_total_frames().abs_diff(other.to_total_frames()) <= max_frame_delta
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MmcDeviceAddress {
    Device(u8),
    AllCall,
}

impl MmcDeviceAddress {
    pub fn from_byte(value: u8) -> Result<Self, MmcBridgeError> {
        if value == 0x7F {
            Ok(Self::AllCall)
        } else if value < 0x7F {
            Ok(Self::Device(value))
        } else {
            Err(MmcBridgeError::InvalidDeviceId(value))
        }
    }

    pub fn to_byte(self) -> u8 {
        match self {
            Self::Device(id) => id & 0x7F,
            Self::AllCall => 0x7F,
        }
    }

    pub fn matches(self, local_device_id: u8, accept_all_call: bool) -> bool {
        match self {
            Self::Device(id) => id == local_device_id,
            Self::AllCall => accept_all_call,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MmcCommand {
    Stop,
    Play,
    DeferredPlay,
    FastForward,
    Rewind,
    RecordStrobe,
    RecordExit,
    RecordPause,
    Pause,
    Eject,
    Chase,
    CommandErrorReset,
    MmcReset,
    LocateTarget(MmcTimecode),
    RecordReadyMask { track_indices: BTreeSet<u8> },
    Shuttle { forward: bool, speed_steps: u8 },
    Step { forward: bool, count: u8 },
}

impl MmcCommand {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Stop => "Stop",
            Self::Play => "Play",
            Self::DeferredPlay => "DeferredPlay",
            Self::FastForward => "FastForward",
            Self::Rewind => "Rewind",
            Self::RecordStrobe => "RecordStrobe",
            Self::RecordExit => "RecordExit",
            Self::RecordPause => "RecordPause",
            Self::Pause => "Pause",
            Self::Eject => "Eject",
            Self::Chase => "Chase",
            Self::CommandErrorReset => "CommandErrorReset",
            Self::MmcReset => "MmcReset",
            Self::LocateTarget(_) => "LocateTarget",
            Self::RecordReadyMask { .. } => "RecordReadyMask",
            Self::Shuttle { .. } => "Shuttle",
            Self::Step { .. } => "Step",
        }
    }

    pub fn opcode(&self) -> u8 {
        match self {
            Self::Stop => 0x01,
            Self::Play => 0x02,
            Self::DeferredPlay => 0x03,
            Self::FastForward => 0x04,
            Self::Rewind => 0x05,
            Self::RecordStrobe => 0x06,
            Self::RecordExit => 0x07,
            Self::RecordPause => 0x08,
            Self::Pause => 0x09,
            Self::Eject => 0x0A,
            Self::Chase => 0x0B,
            Self::CommandErrorReset => 0x0C,
            Self::MmcReset => 0x0D,
            Self::RecordReadyMask { .. } => 0x40,
            Self::LocateTarget(_) => 0x44,
            Self::Shuttle { .. } => 0x47,
            Self::Step { .. } => 0x48,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmcFrame {
    pub device_id: MmcDeviceAddress,
    pub command: MmcCommand,
}

impl MmcFrame {
    pub fn encode_sysex(&self) -> Result<Vec<u8>, MmcBridgeError> {
        let mut bytes = vec![0xF0, 0x7F, self.device_id.to_byte(), 0x06];
        match &self.command {
            MmcCommand::Stop
            | MmcCommand::Play
            | MmcCommand::DeferredPlay
            | MmcCommand::FastForward
            | MmcCommand::Rewind
            | MmcCommand::RecordStrobe
            | MmcCommand::RecordExit
            | MmcCommand::RecordPause
            | MmcCommand::Pause
            | MmcCommand::Eject
            | MmcCommand::Chase
            | MmcCommand::CommandErrorReset
            | MmcCommand::MmcReset => {
                bytes.push(self.command.opcode());
            }
            MmcCommand::LocateTarget(tc) => {
                bytes.push(0x44);
                bytes.push(0x06);
                bytes.push(0x01);
                bytes.extend_from_slice(&tc.encode_standard_bytes());
            }
            MmcCommand::RecordReadyMask { track_indices } => {
                let packed = encode_track_mask(track_indices)?;
                bytes.push(0x40);
                bytes.push(packed.len() as u8);
                bytes.extend_from_slice(&packed);
            }
            MmcCommand::Shuttle {
                forward,
                speed_steps,
            } => {
                if *speed_steps > 0x7F {
                    return Err(MmcBridgeError::InvalidDataByte {
                        offset: 5,
                        value: *speed_steps,
                    });
                }
                let sign_byte = if *forward { 0x00 } else { 0x40 };
                bytes.push(0x47);
                bytes.push(0x02);
                bytes.push(sign_byte);
                bytes.push(*speed_steps & 0x7F);
            }
            MmcCommand::Step { forward, count } => {
                if *count > 0x3F {
                    return Err(MmcBridgeError::InvalidDataByte {
                        offset: 5,
                        value: *count,
                    });
                }
                let encoded = if *forward {
                    *count & 0x3F
                } else {
                    0x40 | (*count & 0x3F)
                };
                bytes.push(0x48);
                bytes.push(0x01);
                bytes.push(encoded);
            }
        }
        bytes.push(0xF7);
        for (idx, byte) in bytes.iter().enumerate() {
            if idx != 0 && idx + 1 != bytes.len() && (*byte & 0x80) != 0 {
                return Err(MmcBridgeError::InvalidDataByte {
                    offset: idx,
                    value: *byte,
                });
            }
        }
        Ok(bytes)
    }

    pub fn decode_sysex(raw: &[u8]) -> Result<Self, MmcBridgeError> {
        if raw.is_empty() {
            return Err(MmcBridgeError::EmptyFrame);
        }
        if raw.len() < 6 || raw[0] != 0xF0 || raw[raw.len() - 1] != 0xF7 {
            return Err(MmcBridgeError::InvalidFraming);
        }
        for (idx, byte) in raw.iter().enumerate().take(raw.len() - 1).skip(1) {
            if (*byte & 0x80) != 0 {
                return Err(MmcBridgeError::InvalidDataByte {
                    offset: idx,
                    value: *byte,
                });
            }
        }
        if raw[1] != 0x7F {
            return Err(MmcBridgeError::NotUniversalRealTime);
        }
        let device_id = MmcDeviceAddress::from_byte(raw[2])?;
        if raw[3] != 0x06 {
            return Err(MmcBridgeError::UnsupportedSubId(raw[3]));
        }
        let opcode = raw[4];
        let payload = &raw[5..raw.len() - 1];
        let command = match opcode {
            0x01 => expect_empty(payload, "Stop", MmcCommand::Stop)?,
            0x02 => expect_empty(payload, "Play", MmcCommand::Play)?,
            0x03 => expect_empty(payload, "DeferredPlay", MmcCommand::DeferredPlay)?,
            0x04 => expect_empty(payload, "FastForward", MmcCommand::FastForward)?,
            0x05 => expect_empty(payload, "Rewind", MmcCommand::Rewind)?,
            0x06 => expect_empty(payload, "RecordStrobe", MmcCommand::RecordStrobe)?,
            0x07 => expect_empty(payload, "RecordExit", MmcCommand::RecordExit)?,
            0x08 => expect_empty(payload, "RecordPause", MmcCommand::RecordPause)?,
            0x09 => expect_empty(payload, "Pause", MmcCommand::Pause)?,
            0x0A => expect_empty(payload, "Eject", MmcCommand::Eject)?,
            0x0B => expect_empty(payload, "Chase", MmcCommand::Chase)?,
            0x0C => expect_empty(payload, "CommandErrorReset", MmcCommand::CommandErrorReset)?,
            0x0D => expect_empty(payload, "MmcReset", MmcCommand::MmcReset)?,
            0x44 => {
                if payload.len() != 7 || payload[0] != 0x06 || payload[1] != 0x01 {
                    return Err(MmcBridgeError::InvalidPayloadLength {
                        command: String::from("LocateTarget"),
                        expected: 7,
                        actual: payload.len(),
                    });
                }
                MmcCommand::LocateTarget(MmcTimecode::decode_standard_bytes(&payload[2..7])?)
            }
            0x40 => {
                if payload.is_empty() {
                    return Err(MmcBridgeError::InvalidPayloadLength {
                        command: String::from("RecordReadyMask"),
                        expected: 1,
                        actual: 0,
                    });
                }
                let declared_len = usize::from(payload[0]);
                if payload.len() != declared_len + 1 {
                    return Err(MmcBridgeError::InvalidPayloadLength {
                        command: String::from("RecordReadyMask"),
                        expected: declared_len + 1,
                        actual: payload.len(),
                    });
                }
                let track_indices = decode_track_mask(&payload[1..])?;
                MmcCommand::RecordReadyMask { track_indices }
            }
            0x47 => {
                if payload.len() != 3 || payload[0] != 0x02 {
                    return Err(MmcBridgeError::InvalidPayloadLength {
                        command: String::from("Shuttle"),
                        expected: 3,
                        actual: payload.len(),
                    });
                }
                let forward = (payload[1] & 0x40) == 0;
                let speed_steps = payload[2] & 0x7F;
                MmcCommand::Shuttle {
                    forward,
                    speed_steps,
                }
            }
            0x48 => {
                if payload.len() != 2 || payload[0] != 0x01 {
                    return Err(MmcBridgeError::InvalidPayloadLength {
                        command: String::from("Step"),
                        expected: 2,
                        actual: payload.len(),
                    });
                }
                let forward = (payload[1] & 0x40) == 0;
                let count = payload[1] & 0x3F;
                MmcCommand::Step { forward, count }
            }
            other => return Err(MmcBridgeError::UnsupportedCommand(other)),
        };
        Ok(Self { device_id, command })
    }
}

fn expect_empty(
    payload: &[u8],
    name: &str,
    command: MmcCommand,
) -> Result<MmcCommand, MmcBridgeError> {
    if !payload.is_empty() {
        return Err(MmcBridgeError::InvalidPayloadLength {
            command: String::from(name),
            expected: 0,
            actual: payload.len(),
        });
    }
    Ok(command)
}

fn encode_track_mask(track_indices: &BTreeSet<u8>) -> Result<Vec<u8>, MmcBridgeError> {
    if track_indices.is_empty() {
        return Ok(vec![0x00]);
    }
    let max_track = match track_indices.iter().next_back() {
        Some(value) => *value,
        None => 0,
    };
    if max_track > 63 {
        return Err(MmcBridgeError::InvalidTrackMask(format!(
            "音轨索引超出 0..=63 范围：{max_track}"
        )));
    }
    let byte_count = usize::from(max_track / 7) + 1;
    let mut bytes = vec![0u8; byte_count];
    for track in track_indices {
        let idx = usize::from(*track / 7);
        let bit = *track % 7;
        bytes[idx] |= 1u8 << bit;
    }
    Ok(bytes)
}

fn decode_track_mask(bytes: &[u8]) -> Result<BTreeSet<u8>, MmcBridgeError> {
    if bytes.is_empty() {
        return Err(MmcBridgeError::InvalidTrackMask(String::from(
            "音轨掩码字节为空",
        )));
    }
    if bytes.len() > 10 {
        return Err(MmcBridgeError::InvalidTrackMask(format!(
            "音轨掩码字节数超出上限（10）：{}",
            bytes.len()
        )));
    }
    let mut tracks = BTreeSet::new();
    for (byte_idx, byte) in bytes.iter().enumerate() {
        for bit in 0..7u8 {
            if (*byte & (1u8 << bit)) != 0 {
                let track = byte_idx as u8 * 7 + bit;
                if track <= 63 {
                    tracks.insert(track);
                }
            }
        }
    }
    Ok(tracks)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmcResponseFrame {
    pub device_id: u8,
    pub sub_id: u8,
    pub payload: Vec<u8>,
}

impl MmcResponseFrame {
    pub fn encode_sysex(&self) -> Result<Vec<u8>, MmcBridgeError> {
        if self.device_id > 0x7F {
            return Err(MmcBridgeError::InvalidDeviceId(self.device_id));
        }
        if (self.sub_id & 0x80) != 0 {
            return Err(MmcBridgeError::InvalidDataByte {
                offset: 3,
                value: self.sub_id,
            });
        }
        let mut out = vec![0xF0, 0x7F, self.device_id, 0x07, self.sub_id];
        for (idx, byte) in self.payload.iter().enumerate() {
            if (*byte & 0x80) != 0 {
                return Err(MmcBridgeError::InvalidDataByte {
                    offset: 5 + idx,
                    value: *byte,
                });
            }
            out.push(*byte);
        }
        out.push(0xF7);
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlaveTransportState {
    Stopped,
    Playing,
    DeferredPlaying,
    FastForwarding,
    Rewinding,
    Recording,
    RecordPaused,
    Paused,
    Chasing,
}

impl SlaveTransportState {
    pub fn code(self) -> &'static str {
        match self {
            Self::Stopped => "Stopped",
            Self::Playing => "Playing",
            Self::DeferredPlaying => "DeferredPlaying",
            Self::FastForwarding => "FastForwarding",
            Self::Rewinding => "Rewinding",
            Self::Recording => "Recording",
            Self::RecordPaused => "RecordPaused",
            Self::Paused => "Paused",
            Self::Chasing => "Chasing",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlaveSyncMode {
    FreeRun,
    ChaseMaster,
    StrictSlave,
}

impl SlaveSyncMode {
    pub fn code(self) -> &'static str {
        match self {
            Self::FreeRun => "FreeRun",
            Self::ChaseMaster => "ChaseMaster",
            Self::StrictSlave => "StrictSlave",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MmcResponseStatus {
    Acknowledge,
    Ignored,
    Rejected { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmcAuditEntry {
    pub seq: u64,
    pub device_id: u8,
    pub command_name: String,
    pub from_state: SlaveTransportState,
    pub to_state: SlaveTransportState,
    pub status: MmcResponseStatus,
    pub position: MmcTimecode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlaveBridgeConfig {
    pub local_device_id: u8,
    pub accept_all_call: bool,
    pub sync_mode: SlaveSyncMode,
    pub sample_rate_hz: u32,
    pub max_locate_jump_frames: u64,
    pub auto_arm_tracks_allowed: bool,
    pub max_audit_entries: usize,
}

impl Default for SlaveBridgeConfig {
    fn default() -> Self {
        Self {
            local_device_id: 0x00,
            accept_all_call: true,
            sync_mode: SlaveSyncMode::ChaseMaster,
            sample_rate_hz: 48_000,
            max_locate_jump_frames: 108_000,
            auto_arm_tracks_allowed: true,
            max_audit_entries: 64,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlaveBridgeSnapshot {
    pub state: SlaveTransportState,
    pub position: MmcTimecode,
    pub armed_tracks: BTreeSet<u8>,
    pub shuttle_speed: i16,
    pub chase_enabled: bool,
    pub last_command_seq: u64,
    pub accepted_count: u64,
    pub rejected_count: u64,
    pub ignored_count: u64,
    pub error_latched: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlaveTransportIntent {
    Stop,
    StartPlayback {
        deferred: bool,
    },
    EngageRecord {
        armed_tracks: BTreeSet<u8>,
    },
    ExitRecord,
    Pause {
        record_paused: bool,
    },
    Seek {
        target: MmcTimecode,
        target_samples: u64,
    },
    SetShuttle {
        signed_speed: i16,
    },
    StepFrames {
        signed_frames: i16,
    },
    SetChase {
        enabled: bool,
    },
    ResetTransport,
    NoOp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmcProcessOutcome {
    pub status: MmcResponseStatus,
    pub intent: SlaveTransportIntent,
    pub snapshot: SlaveBridgeSnapshot,
    pub response_frame: Option<MmcResponseFrame>,
}

#[derive(Debug, Clone)]
pub struct MmcSlaveBridge {
    config: SlaveBridgeConfig,
    state: SlaveTransportState,
    position: MmcTimecode,
    armed_tracks: BTreeSet<u8>,
    shuttle_speed: i16,
    chase_enabled: bool,
    seq_counter: u64,
    accepted_count: u64,
    rejected_count: u64,
    ignored_count: u64,
    error_latched: bool,
    audit_log: Vec<MmcAuditEntry>,
}

impl MmcSlaveBridge {
    pub fn new(config: SlaveBridgeConfig) -> Result<Self, MmcBridgeError> {
        if config.local_device_id >= 0x7F {
            return Err(MmcBridgeError::InvalidDeviceId(config.local_device_id));
        }
        if config.sample_rate_hz == 0 {
            return Err(MmcBridgeError::InvalidConfig(String::from(
                "采样率必须大于 0",
            )));
        }
        if config.max_audit_entries == 0 {
            return Err(MmcBridgeError::InvalidConfig(String::from(
                "审计日志容量必须大于 0",
            )));
        }
        let chase_enabled = matches!(
            config.sync_mode,
            SlaveSyncMode::ChaseMaster | SlaveSyncMode::StrictSlave
        );
        Ok(Self {
            config,
            state: SlaveTransportState::Stopped,
            position: MmcTimecode::zero(MmcFrameRate::Fps30NonDrop),
            armed_tracks: BTreeSet::new(),
            shuttle_speed: 0,
            chase_enabled,
            seq_counter: 0,
            accepted_count: 0,
            rejected_count: 0,
            ignored_count: 0,
            error_latched: false,
            audit_log: Vec::new(),
        })
    }

    pub fn process_sysex(&mut self, raw: &[u8]) -> Result<MmcProcessOutcome, MmcBridgeError> {
        let frame = MmcFrame::decode_sysex(raw)?;
        Ok(self.process_frame(&frame))
    }

    pub fn process_frame(&mut self, frame: &MmcFrame) -> MmcProcessOutcome {
        self.seq_counter = self.seq_counter.saturating_add(1);
        let from_state = self.state;
        let cmd_name = String::from(frame.command.label());

        if !frame
            .device_id
            .matches(self.config.local_device_id, self.config.accept_all_call)
        {
            self.ignored_count = self.ignored_count.saturating_add(1);
            self.push_audit(MmcAuditEntry {
                seq: self.seq_counter,
                device_id: frame.device_id.to_byte(),
                command_name: cmd_name,
                from_state,
                to_state: self.state,
                status: MmcResponseStatus::Ignored,
                position: self.position,
            });
            return MmcProcessOutcome {
                status: MmcResponseStatus::Ignored,
                intent: SlaveTransportIntent::NoOp,
                snapshot: self.snapshot(),
                response_frame: None,
            };
        }

        let (status, intent, response_frame) = match &frame.command {
            MmcCommand::Stop => {
                self.state = SlaveTransportState::Stopped;
                self.shuttle_speed = 0;
                (
                    MmcResponseStatus::Acknowledge,
                    SlaveTransportIntent::Stop,
                    Some(self.build_response(0x01, vec![0x00])),
                )
            }
            MmcCommand::Play => {
                self.state = SlaveTransportState::Playing;
                self.shuttle_speed = 0;
                (
                    MmcResponseStatus::Acknowledge,
                    SlaveTransportIntent::StartPlayback { deferred: false },
                    Some(self.build_response(0x02, vec![0x00])),
                )
            }
            MmcCommand::DeferredPlay => {
                self.state = SlaveTransportState::DeferredPlaying;
                self.shuttle_speed = 0;
                (
                    MmcResponseStatus::Acknowledge,
                    SlaveTransportIntent::StartPlayback { deferred: true },
                    Some(self.build_response(0x03, vec![0x00])),
                )
            }
            MmcCommand::FastForward => {
                self.state = SlaveTransportState::FastForwarding;
                (
                    MmcResponseStatus::Acknowledge,
                    SlaveTransportIntent::SetShuttle { signed_speed: 64 },
                    Some(self.build_response(0x04, vec![0x00])),
                )
            }
            MmcCommand::Rewind => {
                self.state = SlaveTransportState::Rewinding;
                (
                    MmcResponseStatus::Acknowledge,
                    SlaveTransportIntent::SetShuttle { signed_speed: -64 },
                    Some(self.build_response(0x05, vec![0x00])),
                )
            }
            MmcCommand::RecordStrobe => {
                if self.armed_tracks.is_empty() {
                    self.error_latched = true;
                    (
                        MmcResponseStatus::Rejected {
                            reason: String::from("没有已布防的录音音轨，拒绝进入录音状态"),
                        },
                        SlaveTransportIntent::NoOp,
                        Some(self.build_response(0x06, vec![0x01])),
                    )
                } else {
                    self.state = SlaveTransportState::Recording;
                    (
                        MmcResponseStatus::Acknowledge,
                        SlaveTransportIntent::EngageRecord {
                            armed_tracks: self.armed_tracks.clone(),
                        },
                        Some(self.build_response(0x06, vec![0x00])),
                    )
                }
            }
            MmcCommand::RecordExit => {
                if self.state == SlaveTransportState::Recording
                    || self.state == SlaveTransportState::RecordPaused
                {
                    self.state = SlaveTransportState::Playing;
                    (
                        MmcResponseStatus::Acknowledge,
                        SlaveTransportIntent::ExitRecord,
                        Some(self.build_response(0x07, vec![0x00])),
                    )
                } else {
                    (
                        MmcResponseStatus::Acknowledge,
                        SlaveTransportIntent::NoOp,
                        Some(self.build_response(0x07, vec![0x00])),
                    )
                }
            }
            MmcCommand::RecordPause => {
                self.state = SlaveTransportState::RecordPaused;
                (
                    MmcResponseStatus::Acknowledge,
                    SlaveTransportIntent::Pause {
                        record_paused: true,
                    },
                    Some(self.build_response(0x08, vec![0x00])),
                )
            }
            MmcCommand::Pause => {
                self.state = SlaveTransportState::Paused;
                self.shuttle_speed = 0;
                (
                    MmcResponseStatus::Acknowledge,
                    SlaveTransportIntent::Pause {
                        record_paused: false,
                    },
                    Some(self.build_response(0x09, vec![0x00])),
                )
            }
            MmcCommand::Eject => {
                if self.state == SlaveTransportState::Recording {
                    self.error_latched = true;
                    (
                        MmcResponseStatus::Rejected {
                            reason: String::from("录音进行中拒绝执行弹射/卸载工程命令"),
                        },
                        SlaveTransportIntent::NoOp,
                        Some(self.build_response(0x0A, vec![0x01])),
                    )
                } else {
                    self.state = SlaveTransportState::Stopped;
                    self.armed_tracks.clear();
                    (
                        MmcResponseStatus::Acknowledge,
                        SlaveTransportIntent::Stop,
                        Some(self.build_response(0x0A, vec![0x00])),
                    )
                }
            }
            MmcCommand::Chase => {
                self.chase_enabled = true;
                self.state = SlaveTransportState::Chasing;
                (
                    MmcResponseStatus::Acknowledge,
                    SlaveTransportIntent::SetChase { enabled: true },
                    Some(self.build_response(0x0B, vec![0x00])),
                )
            }
            MmcCommand::CommandErrorReset => {
                self.error_latched = false;
                (
                    MmcResponseStatus::Acknowledge,
                    SlaveTransportIntent::NoOp,
                    Some(self.build_response(0x0C, vec![0x00])),
                )
            }
            MmcCommand::MmcReset => {
                self.reset();
                (
                    MmcResponseStatus::Acknowledge,
                    SlaveTransportIntent::ResetTransport,
                    Some(self.build_response(0x0D, vec![0x00])),
                )
            }
            MmcCommand::LocateTarget(target) => {
                if self.config.sync_mode == SlaveSyncMode::FreeRun {
                    (
                        MmcResponseStatus::Rejected {
                            reason: String::from("自由运行模式下忽略外部 MMC 定位请求"),
                        },
                        SlaveTransportIntent::NoOp,
                        Some(self.build_response(0x44, vec![0x01])),
                    )
                } else if !self
                    .position
                    .is_within_tolerance(*target, self.config.max_locate_jump_frames)
                {
                    self.error_latched = true;
                    (
                        MmcResponseStatus::Rejected {
                            reason: String::from("定位跨度超过允许的最大帧跳转阈值"),
                        },
                        SlaveTransportIntent::NoOp,
                        Some(self.build_response(0x44, vec![0x02])),
                    )
                } else {
                    self.position = *target;
                    let target_samples = target.to_samples(self.config.sample_rate_hz);
                    (
                        MmcResponseStatus::Acknowledge,
                        SlaveTransportIntent::Seek {
                            target: *target,
                            target_samples,
                        },
                        Some(self.build_response(0x44, target.encode_standard_bytes().to_vec())),
                    )
                }
            }
            MmcCommand::RecordReadyMask { track_indices } => {
                if !self.config.auto_arm_tracks_allowed {
                    (
                        MmcResponseStatus::Rejected {
                            reason: String::from("当前配置禁止通过外部 MMC 自动布防音轨"),
                        },
                        SlaveTransportIntent::NoOp,
                        Some(self.build_response(0x40, vec![0x01])),
                    )
                } else {
                    self.armed_tracks = track_indices.clone();
                    (
                        MmcResponseStatus::Acknowledge,
                        SlaveTransportIntent::NoOp,
                        Some(self.build_response(0x40, vec![0x00])),
                    )
                }
            }
            MmcCommand::Shuttle {
                forward,
                speed_steps,
            } => {
                let signed_speed = if *forward {
                    i16::from(*speed_steps)
                } else {
                    -i16::from(*speed_steps)
                };
                self.shuttle_speed = signed_speed;
                if signed_speed > 0 {
                    self.state = SlaveTransportState::FastForwarding;
                } else if signed_speed < 0 {
                    self.state = SlaveTransportState::Rewinding;
                } else {
                    self.state = SlaveTransportState::Paused;
                }
                (
                    MmcResponseStatus::Acknowledge,
                    SlaveTransportIntent::SetShuttle { signed_speed },
                    Some(self.build_response(0x47, vec![0x00])),
                )
            }
            MmcCommand::Step { forward, count } => {
                let signed_frames = if *forward {
                    i16::from(*count)
                } else {
                    -i16::from(*count)
                };
                (
                    MmcResponseStatus::Acknowledge,
                    SlaveTransportIntent::StepFrames { signed_frames },
                    Some(self.build_response(0x48, vec![0x00])),
                )
            }
        };

        match status {
            MmcResponseStatus::Acknowledge => {
                self.accepted_count = self.accepted_count.saturating_add(1);
            }
            MmcResponseStatus::Rejected { .. } => {
                self.rejected_count = self.rejected_count.saturating_add(1);
            }
            MmcResponseStatus::Ignored => {
                self.ignored_count = self.ignored_count.saturating_add(1);
            }
        }

        self.push_audit(MmcAuditEntry {
            seq: self.seq_counter,
            device_id: frame.device_id.to_byte(),
            command_name: cmd_name,
            from_state,
            to_state: self.state,
            status: status.clone(),
            position: self.position,
        });

        MmcProcessOutcome {
            status,
            intent,
            snapshot: self.snapshot(),
            response_frame,
        }
    }

    pub fn update_position(&mut self, position: MmcTimecode) -> Result<(), MmcBridgeError> {
        self.position = MmcTimecode::new(
            position.rate,
            position.hours,
            position.minutes,
            position.seconds,
            position.frames,
            position.subframes,
        )?;
        Ok(())
    }

    pub fn snapshot(&self) -> SlaveBridgeSnapshot {
        SlaveBridgeSnapshot {
            state: self.state,
            position: self.position,
            armed_tracks: self.armed_tracks.clone(),
            shuttle_speed: self.shuttle_speed,
            chase_enabled: self.chase_enabled,
            last_command_seq: self.seq_counter,
            accepted_count: self.accepted_count,
            rejected_count: self.rejected_count,
            ignored_count: self.ignored_count,
            error_latched: self.error_latched,
        }
    }

    pub fn audit_log(&self) -> Vec<MmcAuditEntry> {
        self.audit_log.clone()
    }

    pub fn session_summary(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert(String::from("state"), String::from(self.state.code()));
        map.insert(
            String::from("sync_mode"),
            String::from(self.config.sync_mode.code()),
        );
        map.insert(
            String::from("device_id"),
            format!("0x{:02X}", self.config.local_device_id),
        );
        map.insert(
            String::from("accepted_count"),
            self.accepted_count.to_string(),
        );
        map.insert(
            String::from("rejected_count"),
            self.rejected_count.to_string(),
        );
        map.insert(
            String::from("ignored_count"),
            self.ignored_count.to_string(),
        );
        map.insert(
            String::from("armed_tracks"),
            self.armed_tracks.len().to_string(),
        );
        map
    }

    pub fn reset(&mut self) {
        self.state = SlaveTransportState::Stopped;
        self.position = MmcTimecode::zero(MmcFrameRate::Fps30NonDrop);
        self.armed_tracks.clear();
        self.shuttle_speed = 0;
        self.chase_enabled = matches!(
            self.config.sync_mode,
            SlaveSyncMode::ChaseMaster | SlaveSyncMode::StrictSlave
        );
        self.error_latched = false;
    }

    fn build_response(&self, sub_id: u8, payload: Vec<u8>) -> MmcResponseFrame {
        MmcResponseFrame {
            device_id: self.config.local_device_id,
            sub_id,
            payload,
        }
    }

    fn push_audit(&mut self, entry: MmcAuditEntry) {
        if self.audit_log.len() >= self.config.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(entry);
    }
}

#[derive(Debug, Clone, Default)]
pub struct MmcSlaveBridgeHub {
    sessions: BTreeMap<String, MmcSlaveBridge>,
}

impl MmcSlaveBridgeHub {
    pub fn new() -> Self {
        Self {
            sessions: BTreeMap::new(),
        }
    }

    pub fn register_session(
        &mut self,
        session_id: String,
        config: SlaveBridgeConfig,
    ) -> Result<(), MmcBridgeError> {
        let bridge = MmcSlaveBridge::new(config)?;
        self.sessions.insert(session_id, bridge);
        Ok(())
    }

    pub fn route_sysex_to(
        &mut self,
        session_id: &str,
        raw: &[u8],
    ) -> Result<MmcProcessOutcome, MmcBridgeError> {
        let bridge = self
            .sessions
            .get_mut(session_id)
            .ok_or_else(|| MmcBridgeError::UnknownSession(String::from(session_id)))?;
        bridge.process_sysex(raw)
    }

    pub fn route_sysex_all(
        &mut self,
        raw: &[u8],
    ) -> Result<BTreeMap<String, MmcProcessOutcome>, MmcBridgeError> {
        let frame = MmcFrame::decode_sysex(raw)?;
        let mut results = BTreeMap::new();
        for (id, bridge) in &mut self.sessions {
            results.insert(id.clone(), bridge.process_frame(&frame));
        }
        Ok(results)
    }

    pub fn snapshot_all(&self) -> BTreeMap<String, SlaveBridgeSnapshot> {
        self.sessions
            .iter()
            .map(|(id, bridge)| (id.clone(), bridge.snapshot()))
            .collect()
    }
}
