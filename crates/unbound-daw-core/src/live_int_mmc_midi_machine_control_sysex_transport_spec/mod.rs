use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const UNIVERSAL_REAL_TIME_ID: u8 = 0x7F;
const ALL_CALL_DEVICE_ID: u8 = 0x7F;
const SUB_ID_MMC_COMMAND: u8 = 0x06;
const SUB_ID_MMC_RESPONSE: u8 = 0x07;

const CMD_STOP: u8 = 0x01;
const CMD_PLAY: u8 = 0x02;
const CMD_DEFERRED_PLAY: u8 = 0x03;
const CMD_FAST_FORWARD: u8 = 0x04;
const CMD_REWIND: u8 = 0x05;
const CMD_RECORD_STROBE: u8 = 0x06;
const CMD_RECORD_EXIT: u8 = 0x07;
const CMD_RECORD_PAUSE: u8 = 0x08;
const CMD_PAUSE: u8 = 0x09;
const CMD_EJECT: u8 = 0x0A;
const CMD_CHASE: u8 = 0x0B;
const CMD_COMMAND_ERROR_RESET: u8 = 0x0C;
const CMD_MMC_RESET: u8 = 0x0D;
const CMD_WRITE: u8 = 0x40;
const CMD_LOCATE: u8 = 0x44;
const CMD_SHUTTLE: u8 = 0x47;
const CMD_STEP: u8 = 0x48;

const LOCATE_DATA_LEN: u8 = 0x06;
const LOCATE_SUBCMD_TARGET: u8 = 0x01;
const SHUTTLE_DATA_LEN: u8 = 0x03;
const STEP_DATA_LEN: u8 = 0x01;
const WRITE_SUBCMD_RECORD_READY: u8 = 0x4F;

const RESP_TARGET_TIMECODE: u8 = 0x01;
const RESP_TRACK_RECORD_READY: u8 = 0x02;
const RESP_TRACK_RECORD_STATUS: u8 = 0x03;
const RESP_MOTION_CONTROL_TALLY: u8 = 0x48;
const RESP_COMMAND_ERROR: u8 = 0x4C;

const DEFAULT_MAX_TRACKS: u8 = 64;
const DEFAULT_MAX_AUDIT_EVENTS: usize = 256;
const SUBFRAMES_PER_FRAME: u64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MmcFrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps30,
}

impl MmcFrameRate {
    pub fn frames_per_second(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop => 30,
            Self::Fps30 => 30,
        }
    }

    pub fn code_bits(self) -> u8 {
        match self {
            Self::Fps24 => 0,
            Self::Fps25 => 1,
            Self::Fps2997Drop => 2,
            Self::Fps30 => 3,
        }
    }

    pub fn from_code_bits(bits: u8) -> Result<Self, MmcError> {
        match bits & 0x03 {
            0 => Ok(Self::Fps24),
            1 => Ok(Self::Fps25),
            2 => Ok(Self::Fps2997Drop),
            3 => Ok(Self::Fps30),
            _ => Err(MmcError::InvalidFrameRate(bits)),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps24 => "24fps",
            Self::Fps25 => "25fps",
            Self::Fps2997Drop => "29.97fps 丢帧",
            Self::Fps30 => "30fps 非丢帧",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MmcTimecode {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
    pub frame: u8,
    pub subframe: u8,
    pub frame_rate: MmcFrameRate,
}

impl MmcTimecode {
    pub fn new(
        hour: u8,
        minute: u8,
        second: u8,
        frame: u8,
        subframe: u8,
        frame_rate: MmcFrameRate,
    ) -> Result<Self, MmcError> {
        let tc = Self {
            hour,
            minute,
            second,
            frame,
            subframe,
            frame_rate,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn zero(frame_rate: MmcFrameRate) -> Self {
        Self {
            hour: 0,
            minute: 0,
            second: 0,
            frame: 0,
            subframe: 0,
            frame_rate,
        }
    }

    pub fn validate(&self) -> Result<(), MmcError> {
        if self.hour > 23 {
            return Err(MmcError::InvalidTimecode(format!(
                "小时超出范围 0..=23：{}",
                self.hour
            )));
        }
        if self.minute > 59 {
            return Err(MmcError::InvalidTimecode(format!(
                "分钟超出范围 0..=59：{}",
                self.minute
            )));
        }
        if self.second > 59 {
            return Err(MmcError::InvalidTimecode(format!(
                "秒数超出范围 0..=59：{}",
                self.second
            )));
        }
        let max_fps = self.frame_rate.frames_per_second();
        if self.frame >= max_fps {
            return Err(MmcError::InvalidTimecode(format!(
                "帧号超出 {} 上限（0..{}）：{}",
                self.frame_rate.label(),
                max_fps,
                self.frame
            )));
        }
        if self.subframe >= SUBFRAMES_PER_FRAME as u8 {
            return Err(MmcError::InvalidTimecode(format!(
                "子帧超出范围 0..=99：{}",
                self.subframe
            )));
        }
        if self.frame_rate == MmcFrameRate::Fps2997Drop
            && self.second == 0
            && (self.minute % 10 != 0)
            && self.frame < 2
        {
            return Err(MmcError::InvalidTimecode(
                "29.97fps 丢帧时间码不允许非十分钟整点的第 0 与第 1 帧".to_string(),
            ));
        }
        Ok(())
    }

    pub fn to_bytes(&self) -> Result<[u8; 5], MmcError> {
        self.validate()?;
        let hr_byte = ((self.frame_rate.code_bits() & 0x03) << 5) | (self.hour & 0x1F);
        Ok([hr_byte, self.minute, self.second, self.frame, self.subframe])
    }

    pub fn from_bytes(bytes: &[u8; 5]) -> Result<Self, MmcError> {
        let rate_bits = (bytes[0] >> 5) & 0x03;
        let frame_rate = MmcFrameRate::from_code_bits(rate_bits)?;
        let hour = bytes[0] & 0x1F;
        let minute = bytes[1];
        let second = bytes[2];
        let frame = bytes[3];
        let subframe = bytes[4];
        Self::new(hour, minute, second, frame, subframe, frame_rate)
    }

    pub fn to_total_subframes(&self) -> Result<u64, MmcError> {
        self.validate()?;
        let fps = self.frame_rate.frames_per_second() as u64;
        let total_minutes = (self.hour as u64) * 60 + (self.minute as u64);
        let base_frames =
            total_minutes * 60 * fps + (self.second as u64) * fps + (self.frame as u64);
        let adjusted_frames = if self.frame_rate == MmcFrameRate::Fps2997Drop {
            let dropped = 2 * (total_minutes - total_minutes / 10);
            base_frames.saturating_sub(dropped)
        } else {
            base_frames
        };
        Ok(adjusted_frames * SUBFRAMES_PER_FRAME + (self.subframe as u64))
    }

    pub fn from_total_subframes(total_subframes: u64, frame_rate: MmcFrameRate) -> Self {
        let fps = frame_rate.frames_per_second() as u64;
        let max_subframes = match frame_rate {
            MmcFrameRate::Fps2997Drop => {
                let total_min = 24_u64 * 60;
                let dropped = 2 * (total_min - total_min / 10);
                (total_min * 60 * fps - dropped) * SUBFRAMES_PER_FRAME
            }
            _ => 24_u64 * 3600 * fps * SUBFRAMES_PER_FRAME,
        };
        let wrapped = total_subframes % max_subframes;
        let subframe = (wrapped % SUBFRAMES_PER_FRAME) as u8;
        let raw_frames = wrapped / SUBFRAMES_PER_FRAME;
        let adjusted_frames = if frame_rate == MmcFrameRate::Fps2997Drop {
            let frames_per_10min = 10 * 60 * fps - 18;
            let frames_per_min = 60 * fps - 2;
            let d = raw_frames / frames_per_10min;
            let m = raw_frames % frames_per_10min;
            let extra = if m < 2 {
                0
            } else {
                2 * ((m - 2) / frames_per_min)
            };
            raw_frames + 18 * d + extra
        } else {
            raw_frames
        };
        let frame = (adjusted_frames % fps) as u8;
        let total_seconds = adjusted_frames / fps;
        let second = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minute = (total_minutes % 60) as u8;
        let hour = ((total_minutes / 60) % 24) as u8;
        Self {
            hour,
            minute,
            second,
            frame,
            subframe,
            frame_rate,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MmcCommandKind {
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
    WriteRecordReady,
    Locate,
    Shuttle,
    Step,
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
    WriteRecordReady { armed_tracks: BTreeSet<u8> },
    Locate { target: MmcTimecode },
    Shuttle { speed_permille: i32 },
    Step { steps: i8 },
}

impl MmcCommand {
    pub fn kind(&self) -> MmcCommandKind {
        match self {
            Self::Stop => MmcCommandKind::Stop,
            Self::Play => MmcCommandKind::Play,
            Self::DeferredPlay => MmcCommandKind::DeferredPlay,
            Self::FastForward => MmcCommandKind::FastForward,
            Self::Rewind => MmcCommandKind::Rewind,
            Self::RecordStrobe => MmcCommandKind::RecordStrobe,
            Self::RecordExit => MmcCommandKind::RecordExit,
            Self::RecordPause => MmcCommandKind::RecordPause,
            Self::Pause => MmcCommandKind::Pause,
            Self::Eject => MmcCommandKind::Eject,
            Self::Chase => MmcCommandKind::Chase,
            Self::CommandErrorReset => MmcCommandKind::CommandErrorReset,
            Self::MmcReset => MmcCommandKind::MmcReset,
            Self::WriteRecordReady { .. } => MmcCommandKind::WriteRecordReady,
            Self::Locate { .. } => MmcCommandKind::Locate,
            Self::Shuttle { .. } => MmcCommandKind::Shuttle,
            Self::Step { .. } => MmcCommandKind::Step,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MmcResponse {
    TargetTimecode { timecode: MmcTimecode },
    TrackRecordReady { armed_tracks: BTreeSet<u8> },
    TrackRecordStatus { recording_tracks: BTreeSet<u8> },
    MotionControlTally { state: MmcTransportState },
    CommandError { code: u8, message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MmcTransportState {
    Stopped,
    Playing,
    DeferredPlaying,
    FastForwarding,
    Rewinding,
    Recording,
    RecordPaused,
    Paused,
    Locating { target: MmcTimecode },
    Shuttling { speed_permille: i32 },
    Ejected,
    Chasing,
}

impl MmcTransportState {
    pub fn tally_byte(self) -> u8 {
        match self {
            Self::Stopped => CMD_STOP,
            Self::Playing => CMD_PLAY,
            Self::DeferredPlaying => CMD_DEFERRED_PLAY,
            Self::FastForwarding => CMD_FAST_FORWARD,
            Self::Rewinding => CMD_REWIND,
            Self::Recording => CMD_RECORD_STROBE,
            Self::RecordPaused => CMD_RECORD_PAUSE,
            Self::Paused => CMD_PAUSE,
            Self::Locating { .. } => CMD_LOCATE,
            Self::Shuttling { .. } => CMD_SHUTTLE,
            Self::Ejected => CMD_EJECT,
            Self::Chasing => CMD_CHASE,
        }
    }

    pub fn from_tally_byte(byte: u8) -> Result<Self, MmcError> {
        match byte {
            CMD_STOP => Ok(Self::Stopped),
            CMD_PLAY => Ok(Self::Playing),
            CMD_DEFERRED_PLAY => Ok(Self::DeferredPlaying),
            CMD_FAST_FORWARD => Ok(Self::FastForwarding),
            CMD_REWIND => Ok(Self::Rewinding),
            CMD_RECORD_STROBE => Ok(Self::Recording),
            CMD_RECORD_PAUSE => Ok(Self::RecordPaused),
            CMD_PAUSE => Ok(Self::Paused),
            CMD_EJECT => Ok(Self::Ejected),
            CMD_CHASE => Ok(Self::Chasing),
            other => Err(MmcError::UnsupportedCommand(other)),
        }
    }

    pub fn is_rolling(self) -> bool {
        matches!(
            self,
            Self::Playing
                | Self::DeferredPlaying
                | Self::FastForwarding
                | Self::Rewinding
                | Self::Recording
                | Self::Shuttling { .. }
                | Self::Chasing
        )
    }

    pub fn is_recording(self) -> bool {
        matches!(self, Self::Recording)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MmcError {
    InvalidSysexFraming(String),
    DeviceIdMismatch {
        expected: u8,
        actual: u8,
    },
    InvalidSubId(u8),
    InvalidDataByte(u8),
    TruncatedPayload(String),
    UnsupportedCommand(u8),
    UnsupportedSubCommand(u8),
    InvalidFrameRate(u8),
    InvalidTimecode(String),
    InvalidTrackIndex {
        track: u8,
        max_tracks: u8,
    },
    NoArmedTracks,
    InvalidStateTransition {
        from: &'static str,
        command: &'static str,
    },
    InvalidConfig(String),
}

impl MmcError {
    pub fn error_code(&self) -> u8 {
        match self {
            Self::InvalidSysexFraming(_) => 0x01,
            Self::DeviceIdMismatch { .. } => 0x02,
            Self::InvalidSubId(_) => 0x03,
            Self::InvalidDataByte(_) => 0x04,
            Self::TruncatedPayload(_) => 0x05,
            Self::UnsupportedCommand(_) => 0x06,
            Self::UnsupportedSubCommand(_) => 0x07,
            Self::InvalidFrameRate(_) => 0x08,
            Self::InvalidTimecode(_) => 0x09,
            Self::InvalidTrackIndex { .. } => 0x0A,
            Self::NoArmedTracks => 0x0B,
            Self::InvalidStateTransition { .. } => 0x0C,
            Self::InvalidConfig(_) => 0x0D,
        }
    }
}

impl fmt::Display for MmcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSysexFraming(detail) => write!(f, "SysEx 帧格式无效：{detail}"),
            Self::DeviceIdMismatch { expected, actual } => {
                write!(
                    f,
                    "设备 ID 不匹配：期望 {expected:#04X}，实际 {actual:#04X}"
                )
            }
            Self::InvalidSubId(sub_id) => write!(f, "无效的 MMC 子标识：{sub_id:#04X}"),
            Self::InvalidDataByte(byte) => write!(f, "SysEx 数据字节超出 7 位范围：{byte:#04X}"),
            Self::TruncatedPayload(detail) => write!(f, "MMC 负载长度不足：{detail}"),
            Self::UnsupportedCommand(cmd) => write!(f, "不支持的 MMC 命令字节：{cmd:#04X}"),
            Self::UnsupportedSubCommand(sub) => write!(f, "不支持的 MMC 子命令字节：{sub:#04X}"),
            Self::InvalidFrameRate(bits) => write!(f, "无效的时间码帧率编码：{bits}"),
            Self::InvalidTimecode(detail) => write!(f, "无效的 MMC 时间码：{detail}"),
            Self::InvalidTrackIndex { track, max_tracks } => {
                write!(f, "轨道编号超出范围：轨道 {track}，最大支持 {max_tracks}")
            }
            Self::NoArmedTracks => write!(f, "未武装任何录音轨道，无法执行录放切入"),
            Self::InvalidStateTransition { from, command } => {
                write!(f, "当前状态「{from}」不允许执行命令「{command}」")
            }
            Self::InvalidConfig(detail) => write!(f, "MMC 规范配置无效：{detail}"),
        }
    }
}

impl std::error::Error for MmcError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmcSpecConfig {
    pub device_id: u8,
    pub accept_all_call: bool,
    pub frame_rate: MmcFrameRate,
    pub max_tracks: u8,
    pub require_armed_track_for_record: bool,
    pub max_audit_events: usize,
}

impl Default for MmcSpecConfig {
    fn default() -> Self {
        Self {
            device_id: 0x00,
            accept_all_call: true,
            frame_rate: MmcFrameRate::Fps25,
            max_tracks: DEFAULT_MAX_TRACKS,
            require_armed_track_for_record: true,
            max_audit_events: DEFAULT_MAX_AUDIT_EVENTS,
        }
    }
}

impl MmcSpecConfig {
    pub fn validate(&self) -> Result<(), MmcError> {
        if self.device_id > 0x7E {
            return Err(MmcError::InvalidConfig(format!(
                "设备 ID 必须位于 0x00..=0x7E：实际为 {:#04X}",
                self.device_id
            )));
        }
        if self.max_tracks == 0 || self.max_tracks > 128 {
            return Err(MmcError::InvalidConfig(format!(
                "最大轨道数必须位于 1..=128：实际为 {}",
                self.max_tracks
            )));
        }
        if self.max_audit_events == 0 {
            return Err(MmcError::InvalidConfig(
                "审计事件上限必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmcAuditEvent {
    pub sequence: u64,
    pub command_kind: MmcCommandKind,
    pub previous_state: MmcTransportState,
    pub next_state: MmcTransportState,
    pub position: MmcTimecode,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmcTransitionOutcome {
    pub previous_state: MmcTransportState,
    pub current_state: MmcTransportState,
    pub position: MmcTimecode,
    pub responses: Vec<MmcResponse>,
}

#[derive(Debug, Clone)]
pub struct MmcTransportStateMachine {
    config: MmcSpecConfig,
    state: MmcTransportState,
    position: MmcTimecode,
    armed_tracks: BTreeSet<u8>,
    recording_tracks: BTreeSet<u8>,
    last_error: Option<MmcError>,
    command_counts: BTreeMap<MmcCommandKind, u64>,
    audit_log: Vec<MmcAuditEvent>,
    next_sequence: u64,
}

impl MmcTransportStateMachine {
    pub fn new(config: MmcSpecConfig) -> Result<Self, MmcError> {
        config.validate()?;
        let position = MmcTimecode::zero(config.frame_rate);
        Ok(Self {
            config,
            state: MmcTransportState::Stopped,
            position,
            armed_tracks: BTreeSet::new(),
            recording_tracks: BTreeSet::new(),
            last_error: None,
            command_counts: BTreeMap::new(),
            audit_log: Vec::new(),
            next_sequence: 1,
        })
    }

    pub fn config(&self) -> &MmcSpecConfig {
        &self.config
    }

    pub fn state(&self) -> MmcTransportState {
        self.state
    }

    pub fn position(&self) -> MmcTimecode {
        self.position
    }

    pub fn armed_tracks(&self) -> &BTreeSet<u8> {
        &self.armed_tracks
    }

    pub fn recording_tracks(&self) -> &BTreeSet<u8> {
        &self.recording_tracks
    }

    pub fn last_error(&self) -> Option<&MmcError> {
        self.last_error.as_ref()
    }

    pub fn command_counts(&self) -> &BTreeMap<MmcCommandKind, u64> {
        &self.command_counts
    }

    pub fn audit_log(&self) -> &[MmcAuditEvent] {
        &self.audit_log
    }

    pub fn accepts_device_id(&self, device_id: u8) -> bool {
        device_id == self.config.device_id
            || (self.config.accept_all_call && device_id == ALL_CALL_DEVICE_ID)
    }

    pub fn apply_sysex(&mut self, sysex: &[u8]) -> Result<Option<MmcTransitionOutcome>, MmcError> {
        let (device_id, cmd) = decode_command_sysex(sysex)?;
        if !self.accepts_device_id(device_id) {
            return Ok(None);
        }
        self.apply_command(cmd).map(Some)
    }

    pub fn apply_command(&mut self, command: MmcCommand) -> Result<MmcTransitionOutcome, MmcError> {
        let kind = command.kind();
        let prev = self.state;
        let result = self.apply_command_inner(command);
        match result {
            Ok(responses) => {
                let count = self.command_counts.entry(kind).or_insert(0);
                *count += 1;
                self.push_audit(kind, prev, self.state, None);
                Ok(MmcTransitionOutcome {
                    previous_state: prev,
                    current_state: self.state,
                    position: self.position,
                    responses,
                })
            }
            Err(err) => {
                self.last_error = Some(err.clone());
                self.push_audit(kind, prev, self.state, Some(err.to_string()));
                Err(err)
            }
        }
    }

    fn apply_command_inner(&mut self, command: MmcCommand) -> Result<Vec<MmcResponse>, MmcError> {
        match command {
            MmcCommand::Stop => {
                self.recording_tracks.clear();
                self.state = MmcTransportState::Stopped;
                Ok(vec![MmcResponse::MotionControlTally { state: self.state }])
            }
            MmcCommand::Play => {
                if self.state == MmcTransportState::Ejected {
                    return Err(MmcError::InvalidStateTransition {
                        from: "已弹出",
                        command: "播放",
                    });
                }
                self.state = MmcTransportState::Playing;
                Ok(vec![MmcResponse::MotionControlTally { state: self.state }])
            }
            MmcCommand::DeferredPlay => {
                if self.state == MmcTransportState::Ejected {
                    return Err(MmcError::InvalidStateTransition {
                        from: "已弹出",
                        command: "延迟播放",
                    });
                }
                self.state = MmcTransportState::DeferredPlaying;
                Ok(vec![MmcResponse::MotionControlTally { state: self.state }])
            }
            MmcCommand::FastForward => {
                if self.state == MmcTransportState::Ejected {
                    return Err(MmcError::InvalidStateTransition {
                        from: "已弹出",
                        command: "快进",
                    });
                }
                self.recording_tracks.clear();
                self.state = MmcTransportState::FastForwarding;
                Ok(vec![MmcResponse::MotionControlTally { state: self.state }])
            }
            MmcCommand::Rewind => {
                if self.state == MmcTransportState::Ejected {
                    return Err(MmcError::InvalidStateTransition {
                        from: "已弹出",
                        command: "快退",
                    });
                }
                self.recording_tracks.clear();
                self.state = MmcTransportState::Rewinding;
                Ok(vec![MmcResponse::MotionControlTally { state: self.state }])
            }
            MmcCommand::RecordStrobe => {
                if self.state == MmcTransportState::Ejected {
                    return Err(MmcError::InvalidStateTransition {
                        from: "已弹出",
                        command: "录放切入",
                    });
                }
                if self.config.require_armed_track_for_record && self.armed_tracks.is_empty() {
                    return Err(MmcError::NoArmedTracks);
                }
                self.recording_tracks = self.armed_tracks.clone();
                self.state = MmcTransportState::Recording;
                Ok(vec![
                    MmcResponse::TrackRecordStatus {
                        recording_tracks: self.recording_tracks.clone(),
                    },
                    MmcResponse::MotionControlTally { state: self.state },
                ])
            }
            MmcCommand::RecordExit => {
                let was_paused = self.state == MmcTransportState::RecordPaused;
                self.recording_tracks.clear();
                if self.state == MmcTransportState::Recording {
                    self.state = MmcTransportState::Playing;
                } else if was_paused {
                    self.state = MmcTransportState::Stopped;
                }
                Ok(vec![
                    MmcResponse::TrackRecordStatus {
                        recording_tracks: self.recording_tracks.clone(),
                    },
                    MmcResponse::MotionControlTally { state: self.state },
                ])
            }
            MmcCommand::RecordPause => {
                if self.state != MmcTransportState::Recording {
                    return Err(MmcError::InvalidStateTransition {
                        from: "非录音状态",
                        command: "录音暂停",
                    });
                }
                self.state = MmcTransportState::RecordPaused;
                Ok(vec![MmcResponse::MotionControlTally { state: self.state }])
            }
            MmcCommand::Pause => {
                self.recording_tracks.clear();
                self.state = MmcTransportState::Paused;
                Ok(vec![MmcResponse::MotionControlTally { state: self.state }])
            }
            MmcCommand::Eject => {
                self.recording_tracks.clear();
                self.state = MmcTransportState::Ejected;
                Ok(vec![MmcResponse::MotionControlTally { state: self.state }])
            }
            MmcCommand::Chase => {
                if self.state == MmcTransportState::Ejected {
                    return Err(MmcError::InvalidStateTransition {
                        from: "已弹出",
                        command: "同步追随",
                    });
                }
                self.state = MmcTransportState::Chasing;
                Ok(vec![MmcResponse::MotionControlTally { state: self.state }])
            }
            MmcCommand::CommandErrorReset => {
                self.last_error = None;
                Ok(vec![MmcResponse::MotionControlTally { state: self.state }])
            }
            MmcCommand::MmcReset => {
                self.armed_tracks.clear();
                self.recording_tracks.clear();
                self.last_error = None;
                self.position = MmcTimecode::zero(self.config.frame_rate);
                self.state = MmcTransportState::Stopped;
                Ok(vec![
                    MmcResponse::TargetTimecode {
                        timecode: self.position,
                    },
                    MmcResponse::TrackRecordReady {
                        armed_tracks: self.armed_tracks.clone(),
                    },
                    MmcResponse::MotionControlTally { state: self.state },
                ])
            }
            MmcCommand::WriteRecordReady { armed_tracks } => {
                for &track in &armed_tracks {
                    if track == 0 || track > self.config.max_tracks {
                        return Err(MmcError::InvalidTrackIndex {
                            track,
                            max_tracks: self.config.max_tracks,
                        });
                    }
                }
                self.armed_tracks = armed_tracks;
                Ok(vec![MmcResponse::TrackRecordReady {
                    armed_tracks: self.armed_tracks.clone(),
                }])
            }
            MmcCommand::Locate { target } => {
                target.validate()?;
                self.recording_tracks.clear();
                self.state = MmcTransportState::Locating { target };
                Ok(vec![
                    MmcResponse::TargetTimecode { timecode: target },
                    MmcResponse::MotionControlTally { state: self.state },
                ])
            }
            MmcCommand::Shuttle { speed_permille } => {
                if self.state == MmcTransportState::Ejected {
                    return Err(MmcError::InvalidStateTransition {
                        from: "已弹出",
                        command: "穿梭定位",
                    });
                }
                self.recording_tracks.clear();
                if speed_permille == 0 {
                    self.state = MmcTransportState::Paused;
                } else {
                    self.state = MmcTransportState::Shuttling { speed_permille };
                }
                Ok(vec![MmcResponse::MotionControlTally { state: self.state }])
            }
            MmcCommand::Step { steps } => {
                if self.state == MmcTransportState::Ejected {
                    return Err(MmcError::InvalidStateTransition {
                        from: "已弹出",
                        command: "步进定位",
                    });
                }
                let current_sub = self.position.to_total_subframes()?;
                let delta_sub = (steps as i64) * (SUBFRAMES_PER_FRAME as i64);
                let next_sub = if delta_sub >= 0 {
                    current_sub.saturating_add(delta_sub as u64)
                } else {
                    current_sub.saturating_sub(delta_sub.unsigned_abs())
                };
                self.position =
                    MmcTimecode::from_total_subframes(next_sub, self.position.frame_rate);
                self.recording_tracks.clear();
                self.state = MmcTransportState::Paused;
                Ok(vec![
                    MmcResponse::TargetTimecode {
                        timecode: self.position,
                    },
                    MmcResponse::MotionControlTally { state: self.state },
                ])
            }
        }
    }

    pub fn complete_locate(&mut self) -> Result<MmcTimecode, MmcError> {
        match self.state {
            MmcTransportState::Locating { target } => {
                self.position = target;
                self.state = MmcTransportState::Stopped;
                Ok(target)
            }
            _ => Err(MmcError::InvalidStateTransition {
                from: "非定位状态",
                command: "完成定位",
            }),
        }
    }

    pub fn advance_subframes(&mut self, delta_subframes: u64) -> Result<MmcTimecode, MmcError> {
        let current = self.position.to_total_subframes()?;
        let next = current.saturating_add(delta_subframes);
        self.position = MmcTimecode::from_total_subframes(next, self.position.frame_rate);
        Ok(self.position)
    }

    pub fn build_error_response(&self, error: &MmcError) -> MmcResponse {
        MmcResponse::CommandError {
            code: error.error_code(),
            message: error.to_string(),
        }
    }

    fn push_audit(
        &mut self,
        command_kind: MmcCommandKind,
        previous_state: MmcTransportState,
        next_state: MmcTransportState,
        error_message: Option<String>,
    ) {
        if self.audit_log.len() >= self.config.max_audit_events {
            self.audit_log.remove(0);
        }
        let seq = self.next_sequence;
        self.next_sequence += 1;
        self.audit_log.push(MmcAuditEvent {
            sequence: seq,
            command_kind,
            previous_state,
            next_state,
            position: self.position,
            error_message,
        });
    }
}

fn validate_data_bytes(bytes: &[u8]) -> Result<(), MmcError> {
    for &b in bytes {
        if b > 0x7F {
            return Err(MmcError::InvalidDataByte(b));
        }
    }
    Ok(())
}

fn encode_track_bitmap(tracks: &BTreeSet<u8>) -> Vec<u8> {
    let max_track = tracks.iter().copied().max().unwrap_or(0);
    if max_track == 0 {
        return vec![0x00];
    }
    let byte_count = ((max_track - 1) / 7) as usize + 1;
    let mut bitmap = vec![0u8; byte_count];
    for &track in tracks {
        if track > 0 {
            let idx = ((track - 1) / 7) as usize;
            let bit = (track - 1) % 7;
            bitmap[idx] |= 1u8 << bit;
        }
    }
    bitmap
}

fn decode_track_bitmap(bytes: &[u8]) -> Result<BTreeSet<u8>, MmcError> {
    validate_data_bytes(bytes)?;
    let mut tracks = BTreeSet::new();
    for (idx, &byte) in bytes.iter().enumerate() {
        for bit in 0..7u8 {
            if (byte & (1u8 << bit)) != 0 {
                let track = (idx as u16) * 7 + (bit as u16) + 1;
                if track <= 128 {
                    tracks.insert(track as u8);
                }
            }
        }
    }
    Ok(tracks)
}

fn encode_shuttle_speed(speed_permille: i32) -> [u8; 3] {
    let clamped = speed_permille.clamp(-16_383, 16_383);
    let sign_bit = if clamped < 0 { 0x40u8 } else { 0x00u8 };
    let mag = clamped.unsigned_abs();
    let sh = sign_bit | (((mag >> 14) & 0x03) as u8);
    let sm = ((mag >> 7) & 0x7F) as u8;
    let sl = (mag & 0x7F) as u8;
    [sh, sm, sl]
}

fn decode_shuttle_speed(bytes: &[u8; 3]) -> Result<i32, MmcError> {
    validate_data_bytes(bytes)?;
    let negative = (bytes[0] & 0x40) != 0;
    let mag = (((bytes[0] & 0x3F) as i32) << 14) | ((bytes[1] as i32) << 7) | (bytes[2] as i32);
    Ok(if negative { -mag } else { mag })
}

pub fn encode_command_sysex(device_id: u8, command: &MmcCommand) -> Result<Vec<u8>, MmcError> {
    if device_id > 0x7F {
        return Err(MmcError::InvalidDataByte(device_id));
    }
    let mut out = vec![
        SYSEX_START,
        UNIVERSAL_REAL_TIME_ID,
        device_id,
        SUB_ID_MMC_COMMAND,
    ];
    match command {
        MmcCommand::Stop => out.push(CMD_STOP),
        MmcCommand::Play => out.push(CMD_PLAY),
        MmcCommand::DeferredPlay => out.push(CMD_DEFERRED_PLAY),
        MmcCommand::FastForward => out.push(CMD_FAST_FORWARD),
        MmcCommand::Rewind => out.push(CMD_REWIND),
        MmcCommand::RecordStrobe => out.push(CMD_RECORD_STROBE),
        MmcCommand::RecordExit => out.push(CMD_RECORD_EXIT),
        MmcCommand::RecordPause => out.push(CMD_RECORD_PAUSE),
        MmcCommand::Pause => out.push(CMD_PAUSE),
        MmcCommand::Eject => out.push(CMD_EJECT),
        MmcCommand::Chase => out.push(CMD_CHASE),
        MmcCommand::CommandErrorReset => out.push(CMD_COMMAND_ERROR_RESET),
        MmcCommand::MmcReset => out.push(CMD_MMC_RESET),
        MmcCommand::WriteRecordReady { armed_tracks } => {
            let bitmap = encode_track_bitmap(armed_tracks);
            let len = (1 + bitmap.len()) as u8;
            out.push(CMD_WRITE);
            out.push(len);
            out.push(WRITE_SUBCMD_RECORD_READY);
            out.extend_from_slice(&bitmap);
        }
        MmcCommand::Locate { target } => {
            let tc_bytes = target.to_bytes()?;
            out.push(CMD_LOCATE);
            out.push(LOCATE_DATA_LEN);
            out.push(LOCATE_SUBCMD_TARGET);
            out.extend_from_slice(&tc_bytes);
        }
        MmcCommand::Shuttle { speed_permille } => {
            let bytes = encode_shuttle_speed(*speed_permille);
            out.push(CMD_SHUTTLE);
            out.push(SHUTTLE_DATA_LEN);
            out.extend_from_slice(&bytes);
        }
        MmcCommand::Step { steps } => {
            let byte = (*steps as i8) as u8 & 0x7F;
            out.push(CMD_STEP);
            out.push(STEP_DATA_LEN);
            out.push(byte);
        }
    }
    out.push(SYSEX_END);
    Ok(out)
}

pub fn decode_command_sysex(sysex: &[u8]) -> Result<(u8, MmcCommand), MmcError> {
    if sysex.len() < 6 {
        return Err(MmcError::InvalidSysexFraming(
            "MMC SysEx 长度不足 6 字节".to_string(),
        ));
    }
    if sysex[0] != SYSEX_START {
        return Err(MmcError::InvalidSysexFraming(
            "缺少起始字节 0xF0".to_string(),
        ));
    }
    if sysex[sysex.len() - 1] != SYSEX_END {
        return Err(MmcError::InvalidSysexFraming(
            "缺少结束字节 0xF7".to_string(),
        ));
    }
    if sysex[1] != UNIVERSAL_REAL_TIME_ID {
        return Err(MmcError::InvalidSysexFraming(format!(
            "非实时通用 SysEx 标识：{:#04X}",
            sysex[1]
        )));
    }
    let body = &sysex[2..sysex.len() - 1];
    validate_data_bytes(body)?;
    let device_id = body[0];
    let sub_id = body[1];
    if sub_id != SUB_ID_MMC_COMMAND {
        return Err(MmcError::InvalidSubId(sub_id));
    }
    let payload = &body[2..];
    if payload.is_empty() {
        return Err(MmcError::TruncatedPayload("缺少 MMC 命令字节".to_string()));
    }
    let cmd_byte = payload[0];
    let rest = &payload[1..];
    let command = match cmd_byte {
        CMD_STOP => MmcCommand::Stop,
        CMD_PLAY => MmcCommand::Play,
        CMD_DEFERRED_PLAY => MmcCommand::DeferredPlay,
        CMD_FAST_FORWARD => MmcCommand::FastForward,
        CMD_REWIND => MmcCommand::Rewind,
        CMD_RECORD_STROBE => MmcCommand::RecordStrobe,
        CMD_RECORD_EXIT => MmcCommand::RecordExit,
        CMD_RECORD_PAUSE => MmcCommand::RecordPause,
        CMD_PAUSE => MmcCommand::Pause,
        CMD_EJECT => MmcCommand::Eject,
        CMD_CHASE => MmcCommand::Chase,
        CMD_COMMAND_ERROR_RESET => MmcCommand::CommandErrorReset,
        CMD_MMC_RESET => MmcCommand::MmcReset,
        CMD_WRITE => {
            if rest.len() < 3 {
                return Err(MmcError::TruncatedPayload(
                    "Write 命令缺少长度或子命令字节".to_string(),
                ));
            }
            let declared_len = rest[0] as usize;
            if rest.len() - 1 != declared_len || declared_len < 2 {
                return Err(MmcError::TruncatedPayload(
                    "Write 命令负载长度与声明不一致".to_string(),
                ));
            }
            if rest[1] != WRITE_SUBCMD_RECORD_READY {
                return Err(MmcError::UnsupportedSubCommand(rest[1]));
            }
            let armed_tracks = decode_track_bitmap(&rest[2..])?;
            MmcCommand::WriteRecordReady { armed_tracks }
        }
        CMD_LOCATE => {
            if rest.len() < 7 {
                return Err(MmcError::TruncatedPayload(
                    "Locate 命令缺少完整时间码数据".to_string(),
                ));
            }
            if rest[0] != LOCATE_DATA_LEN {
                return Err(MmcError::TruncatedPayload(
                    "Locate 命令长度字段必须为 6".to_string(),
                ));
            }
            if rest[1] != LOCATE_SUBCMD_TARGET {
                return Err(MmcError::UnsupportedSubCommand(rest[1]));
            }
            let tc_arr = [rest[2], rest[3], rest[4], rest[5], rest[6]];
            let target = MmcTimecode::from_bytes(&tc_arr)?;
            MmcCommand::Locate { target }
        }
        CMD_SHUTTLE => {
            if rest.len() < 4 || rest[0] != SHUTTLE_DATA_LEN {
                return Err(MmcError::TruncatedPayload(
                    "Shuttle 命令缺少完整速度数据".to_string(),
                ));
            }
            let arr = [rest[1], rest[2], rest[3]];
            let speed_permille = decode_shuttle_speed(&arr)?;
            MmcCommand::Shuttle { speed_permille }
        }
        CMD_STEP => {
            if rest.len() < 2 || rest[0] != STEP_DATA_LEN {
                return Err(MmcError::TruncatedPayload(
                    "Step 命令缺少步进字节".to_string(),
                ));
            }
            let raw = rest[1] & 0x7F;
            let signed = if (raw & 0x40) != 0 {
                (raw | 0x80) as i8
            } else {
                raw as i8
            };
            MmcCommand::Step { steps: signed }
        }
        other => return Err(MmcError::UnsupportedCommand(other)),
    };
    Ok((device_id, command))
}

pub fn encode_response_sysex(device_id: u8, response: &MmcResponse) -> Result<Vec<u8>, MmcError> {
    if device_id > 0x7F {
        return Err(MmcError::InvalidDataByte(device_id));
    }
    let mut out = vec![
        SYSEX_START,
        UNIVERSAL_REAL_TIME_ID,
        device_id,
        SUB_ID_MMC_RESPONSE,
    ];
    match response {
        MmcResponse::TargetTimecode { timecode } => {
            let bytes = timecode.to_bytes()?;
            out.push(RESP_TARGET_TIMECODE);
            out.push(5);
            out.extend_from_slice(&bytes);
        }
        MmcResponse::TrackRecordReady { armed_tracks } => {
            let bitmap = encode_track_bitmap(armed_tracks);
            out.push(RESP_TRACK_RECORD_READY);
            out.push(bitmap.len() as u8);
            out.extend_from_slice(&bitmap);
        }
        MmcResponse::TrackRecordStatus { recording_tracks } => {
            let bitmap = encode_track_bitmap(recording_tracks);
            out.push(RESP_TRACK_RECORD_STATUS);
            out.push(bitmap.len() as u8);
            out.extend_from_slice(&bitmap);
        }
        MmcResponse::MotionControlTally { state } => {
            out.push(RESP_MOTION_CONTROL_TALLY);
            out.push(1);
            out.push(state.tally_byte());
        }
        MmcResponse::CommandError { code, .. } => {
            out.push(RESP_COMMAND_ERROR);
            out.push(1);
            out.push(*code & 0x7F);
        }
    }
    out.push(SYSEX_END);
    Ok(out)
}

pub fn decode_response_sysex(sysex: &[u8]) -> Result<(u8, MmcResponse), MmcError> {
    if sysex.len() < 7 {
        return Err(MmcError::InvalidSysexFraming(
            "MMC 响应 SysEx 长度不足 7 字节".to_string(),
        ));
    }
    if sysex[0] != SYSEX_START || sysex[sysex.len() - 1] != SYSEX_END {
        return Err(MmcError::InvalidSysexFraming(
            "MMC 响应 SysEx 帧起止字节无效".to_string(),
        ));
    }
    if sysex[1] != UNIVERSAL_REAL_TIME_ID {
        return Err(MmcError::InvalidSysexFraming(format!(
            "非实时通用 SysEx 标识：{:#04X}",
            sysex[1]
        )));
    }
    let body = &sysex[2..sysex.len() - 1];
    validate_data_bytes(body)?;
    let device_id = body[0];
    if body[1] != SUB_ID_MMC_RESPONSE {
        return Err(MmcError::InvalidSubId(body[1]));
    }
    let payload = &body[2..];
    if payload.len() < 2 {
        return Err(MmcError::TruncatedPayload(
            "MMC 响应缺少标识或长度字节".to_string(),
        ));
    }
    let resp_id = payload[0];
    let len = payload[1] as usize;
    let data = &payload[2..];
    if data.len() != len {
        return Err(MmcError::TruncatedPayload(
            "MMC 响应负载长度与声明不一致".to_string(),
        ));
    }
    let response = match resp_id {
        RESP_TARGET_TIMECODE => {
            if len != 5 {
                return Err(MmcError::TruncatedPayload(
                    "目标时间码响应长度必须为 5".to_string(),
                ));
            }
            let arr = [data[0], data[1], data[2], data[3], data[4]];
            MmcResponse::TargetTimecode {
                timecode: MmcTimecode::from_bytes(&arr)?,
            }
        }
        RESP_TRACK_RECORD_READY => MmcResponse::TrackRecordReady {
            armed_tracks: decode_track_bitmap(data)?,
        },
        RESP_TRACK_RECORD_STATUS => MmcResponse::TrackRecordStatus {
            recording_tracks: decode_track_bitmap(data)?,
        },
        RESP_MOTION_CONTROL_TALLY => {
            if len != 1 {
                return Err(MmcError::TruncatedPayload(
                    "走带状态响应长度必须为 1".to_string(),
                ));
            }
            MmcResponse::MotionControlTally {
                state: MmcTransportState::from_tally_byte(data[0])?,
            }
        }
        RESP_COMMAND_ERROR => {
            if len != 1 {
                return Err(MmcError::TruncatedPayload(
                    "错误响应长度必须为 1".to_string(),
                ));
            }
            MmcResponse::CommandError {
                code: data[0],
                message: format!("收到 MMC 设备错误码：{:#04X}", data[0]),
            }
        }
        other => return Err(MmcError::UnsupportedSubCommand(other)),
    };
    Ok((device_id, response))
}

#[cfg(test)]
mod tests;
