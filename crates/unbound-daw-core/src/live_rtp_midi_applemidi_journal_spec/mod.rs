use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const APPLE_MIDI_SIGNATURE: u16 = 0xFFFF;
const APPLE_MIDI_PROTOCOL_VERSION: u32 = 2;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_MAX: u16 = 16383;
const MIDI_DATA_MAX: u8 = 127;
const MIDI_CHANNEL_MAX: u8 = 15;
const SHORT_COMMAND_LEN_MAX: u16 = 15;
const LONG_COMMAND_LEN_MAX: u16 = 4095;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RtpMidiSpecError {
    InvalidSignature(u16),
    UnsupportedProtocolVersion(u32),
    InvalidCommandCode(u16),
    InvalidStateTransition { current: String, command: String },
    SsrcMismatch { expected: u32, actual: u32 },
    TokenMismatch { expected: u32, actual: u32 },
    InvalidClockSyncCount(u8),
    InvalidClockTimestampOrder,
    InvalidMidiChannel(u8),
    InvalidMidiDataByte(u8),
    InvalidPitchBend(u16),
    InvalidPayloadLength { declared: usize, actual: usize },
    InvalidHeaderFlag(String),
    JitterWindowExceeded { jitter_us: u64, limit_us: u64 },
    ReorderWindowExceeded { gap: i32, limit: u16 },
    JournalCheckpointMismatch { checkpoint: u16, expected_min: u16 },
    InvalidConfig(String),
}

impl fmt::Display for RtpMidiSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSignature(sig) => {
                write!(f, "AppleMIDI 信令签名无效：收到 0x{sig:04X}，期望 0xFFFF")
            }
            Self::UnsupportedProtocolVersion(ver) => {
                write!(f, "不支持的 AppleMIDI 协议版本：{ver}，仅支持版本 2")
            }
            Self::InvalidCommandCode(code) => {
                write!(f, "未知的 AppleMIDI 控制命令码：0x{code:04X}")
            }
            Self::InvalidStateTransition { current, command } => {
                write!(
                    f,
                    "会话状态转换非法：当前状态 {current} 不允许执行命令 {command}"
                )
            }
            Self::SsrcMismatch { expected, actual } => {
                write!(
                    f,
                    "同步源标识不匹配：期望 0x{expected:08X}，实际收到 0x{actual:08X}"
                )
            }
            Self::TokenMismatch { expected, actual } => {
                write!(
                    f,
                    "握手发起方令牌不匹配：期望 0x{expected:08X}，实际收到 0x{actual:08X}"
                )
            }
            Self::InvalidClockSyncCount(count) => {
                write!(f, "时钟同步计数无效：{count}，有效值为 0、1 或 2")
            }
            Self::InvalidClockTimestampOrder => {
                write!(f, "时钟同步时间戳顺序无效：返回时间 t3 不能早于发送时间 t1")
            }
            Self::InvalidMidiChannel(ch) => {
                write!(f, "MIDI 通道号越界：{ch}，有效范围为 0 至 15")
            }
            Self::InvalidMidiDataByte(val) => {
                write!(f, "MIDI 数据字节越界：{val}，有效范围为 0 至 127")
            }
            Self::InvalidPitchBend(val) => {
                write!(f, "弯音轮数值越界：{val}，有效范围为 0 至 16383")
            }
            Self::InvalidPayloadLength { declared, actual } => {
                write!(
                    f,
                    "RTP-MIDI 命令区长度不匹配：头部声明 {declared} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidHeaderFlag(reason) => {
                write!(f, "RTP-MIDI 头部标志位非法：{reason}")
            }
            Self::JitterWindowExceeded {
                jitter_us,
                limit_us,
            } => {
                write!(
                    f,
                    "网络抖动超出窗口上限：当前估计 {jitter_us} 微秒，上限 {limit_us} 微秒"
                )
            }
            Self::ReorderWindowExceeded { gap, limit } => {
                write!(f, "乱序序号偏移 {gap} 超出允许窗口上限 {limit}")
            }
            Self::JournalCheckpointMismatch {
                checkpoint,
                expected_min,
            } => {
                write!(
                    f,
                    "恢复日志检查点序号 {checkpoint} 未能覆盖丢包起点 {expected_min}"
                )
            }
            Self::InvalidConfig(reason) => {
                write!(f, "规范配置参数无效：{reason}")
            }
        }
    }
}

impl std::error::Error for RtpMidiSpecError {}

pub fn seq_delta_i32(prev: u16, curr: u16) -> i32 {
    let diff = curr.wrapping_sub(prev);
    if diff == 0 {
        0
    } else if diff < 0x8000 {
        diff as i32
    } else {
        (diff as i32) - 0x10000
    }
}

pub fn is_seq_newer(curr: u16, reference: u16) -> bool {
    seq_delta_i32(reference, curr) > 0
}

pub fn is_seq_at_or_after(curr: u16, reference: u16) -> bool {
    seq_delta_i32(reference, curr) >= 0
}

pub fn seq_distance_forward(from: u16, to: u16) -> Option<u16> {
    let delta = seq_delta_i32(from, to);
    if delta >= 0 { Some(delta as u16) } else { None }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AppleMidiCommandCode {
    Invitation,
    InvitationAccepted,
    InvitationRejected,
    ClockSync,
    ReceiverFeedback,
    EndSession,
}

impl AppleMidiCommandCode {
    pub fn to_u16(self) -> u16 {
        match self {
            Self::Invitation => 0x494E,
            Self::InvitationAccepted => 0x4F4B,
            Self::InvitationRejected => 0x4E4F,
            Self::ClockSync => 0x434B,
            Self::ReceiverFeedback => 0x5253,
            Self::EndSession => 0x4259,
        }
    }

    pub fn from_u16(code: u16) -> Result<Self, RtpMidiSpecError> {
        match code {
            0x494E => Ok(Self::Invitation),
            0x4F4B => Ok(Self::InvitationAccepted),
            0x4E4F => Ok(Self::InvitationRejected),
            0x434B => Ok(Self::ClockSync),
            0x5253 => Ok(Self::ReceiverFeedback),
            0x4259 => Ok(Self::EndSession),
            other => Err(RtpMidiSpecError::InvalidCommandCode(other)),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Invitation => "IN",
            Self::InvitationAccepted => "OK",
            Self::InvitationRejected => "NO",
            Self::ClockSync => "CK",
            Self::ReceiverFeedback => "RS",
            Self::EndSession => "BY",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppleMidiChannelKind {
    Control,
    Data,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppleMidiSessionState {
    Idle,
    InvitingControl,
    InvitingData,
    Established,
    Syncing,
    Closed,
    Rejected,
}

impl AppleMidiSessionState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::InvitingControl => "控制端口握手中",
            Self::InvitingData => "数据端口握手中",
            Self::Established => "已建立",
            Self::Syncing => "时钟同步中",
            Self::Closed => "已关闭",
            Self::Rejected => "已拒绝",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppleMidiHandshakePacket {
    pub signature: u16,
    pub command: AppleMidiCommandCode,
    pub protocol_version: u32,
    pub initiator_token: u32,
    pub ssrc: u32,
    pub peer_name: String,
    pub channel: AppleMidiChannelKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppleMidiClockSyncPacket {
    pub signature: u16,
    pub ssrc: u32,
    pub count: u8,
    pub timestamp1_100us: u64,
    pub timestamp2_100us: u64,
    pub timestamp3_100us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppleMidiReceiverFeedbackPacket {
    pub signature: u16,
    pub ssrc: u32,
    pub checkpoint_seq: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockSyncEstimate {
    pub rtt_100us: u64,
    pub clock_offset_100us: i64,
    pub sample_count: u64,
    pub smoothed_rtt_100us: u64,
    pub min_rtt_100us: u64,
    pub max_rtt_100us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppleMidiSessionMachine {
    local_ssrc: u32,
    remote_ssrc: Option<u32>,
    initiator_token: u32,
    local_name: String,
    remote_name: Option<String>,
    state: AppleMidiSessionState,
    control_established: bool,
    data_established: bool,
    last_checkpoint_seq: Option<u16>,
    clock_sync: Option<ClockSyncEstimate>,
    sync_history: Vec<(u64, i64)>,
    history_limit: usize,
}

impl AppleMidiSessionMachine {
    pub fn new(
        local_ssrc: u32,
        initiator_token: u32,
        local_name: String,
        history_limit: usize,
    ) -> Result<Self, RtpMidiSpecError> {
        if local_ssrc == 0 {
            return Err(RtpMidiSpecError::InvalidConfig(
                "本地同步源标识不能为 0".to_string(),
            ));
        }
        if initiator_token == 0 {
            return Err(RtpMidiSpecError::InvalidConfig(
                "握手发起方令牌不能为 0".to_string(),
            ));
        }
        if local_name.trim().is_empty() {
            return Err(RtpMidiSpecError::InvalidConfig(
                "本地会话节点名称不能为空".to_string(),
            ));
        }
        if history_limit == 0 {
            return Err(RtpMidiSpecError::InvalidConfig(
                "时钟同步历史容量必须大于 0".to_string(),
            ));
        }
        Ok(Self {
            local_ssrc,
            remote_ssrc: None,
            initiator_token,
            local_name,
            remote_name: None,
            state: AppleMidiSessionState::Idle,
            control_established: false,
            data_established: false,
            last_checkpoint_seq: None,
            clock_sync: None,
            sync_history: Vec::new(),
            history_limit,
        })
    }

    pub fn state(&self) -> AppleMidiSessionState {
        self.state
    }

    pub fn local_ssrc(&self) -> u32 {
        self.local_ssrc
    }

    pub fn remote_ssrc(&self) -> Option<u32> {
        self.remote_ssrc
    }

    pub fn remote_name(&self) -> Option<&str> {
        self.remote_name.as_deref()
    }

    pub fn last_checkpoint_seq(&self) -> Option<u16> {
        self.last_checkpoint_seq
    }

    pub fn clock_sync_estimate(&self) -> Option<&ClockSyncEstimate> {
        self.clock_sync.as_ref()
    }

    pub fn sync_history(&self) -> &[(u64, i64)] {
        &self.sync_history
    }

    pub fn start_invitation(
        &mut self,
        channel: AppleMidiChannelKind,
    ) -> Result<AppleMidiHandshakePacket, RtpMidiSpecError> {
        match (self.state, channel) {
            (AppleMidiSessionState::Idle, AppleMidiChannelKind::Control) => {
                self.state = AppleMidiSessionState::InvitingControl;
            }
            (AppleMidiSessionState::InvitingData, AppleMidiChannelKind::Data) => {}
            _ => {
                return Err(RtpMidiSpecError::InvalidStateTransition {
                    current: self.state.label().to_string(),
                    command: AppleMidiCommandCode::Invitation.label().to_string(),
                });
            }
        }
        Ok(AppleMidiHandshakePacket {
            signature: APPLE_MIDI_SIGNATURE,
            command: AppleMidiCommandCode::Invitation,
            protocol_version: APPLE_MIDI_PROTOCOL_VERSION,
            initiator_token: self.initiator_token,
            ssrc: self.local_ssrc,
            peer_name: self.local_name.clone(),
            channel,
        })
    }

    pub fn handle_handshake(
        &mut self,
        packet: &AppleMidiHandshakePacket,
    ) -> Result<Option<AppleMidiHandshakePacket>, RtpMidiSpecError> {
        if packet.signature != APPLE_MIDI_SIGNATURE {
            return Err(RtpMidiSpecError::InvalidSignature(packet.signature));
        }
        if packet.protocol_version != APPLE_MIDI_PROTOCOL_VERSION {
            return Err(RtpMidiSpecError::UnsupportedProtocolVersion(
                packet.protocol_version,
            ));
        }
        match packet.command {
            AppleMidiCommandCode::Invitation => self.handle_incoming_invitation(packet),
            AppleMidiCommandCode::InvitationAccepted => self.handle_invitation_accepted(packet),
            AppleMidiCommandCode::InvitationRejected => self.handle_invitation_rejected(packet),
            AppleMidiCommandCode::EndSession => {
                self.handle_bye(packet)?;
                Ok(None)
            }
            other => Err(RtpMidiSpecError::InvalidStateTransition {
                current: self.state.label().to_string(),
                command: other.label().to_string(),
            }),
        }
    }

    fn handle_incoming_invitation(
        &mut self,
        packet: &AppleMidiHandshakePacket,
    ) -> Result<Option<AppleMidiHandshakePacket>, RtpMidiSpecError> {
        match (self.state, packet.channel) {
            (AppleMidiSessionState::Idle, AppleMidiChannelKind::Control) => {
                self.remote_ssrc = Some(packet.ssrc);
                self.remote_name = Some(packet.peer_name.clone());
                self.initiator_token = packet.initiator_token;
                self.control_established = true;
                self.state = AppleMidiSessionState::InvitingData;
            }
            (AppleMidiSessionState::InvitingData, AppleMidiChannelKind::Data) => {
                if let Some(expected_ssrc) = self.remote_ssrc {
                    if packet.ssrc != expected_ssrc {
                        return Err(RtpMidiSpecError::SsrcMismatch {
                            expected: expected_ssrc,
                            actual: packet.ssrc,
                        });
                    }
                }
                if packet.initiator_token != self.initiator_token {
                    return Err(RtpMidiSpecError::TokenMismatch {
                        expected: self.initiator_token,
                        actual: packet.initiator_token,
                    });
                }
                self.data_established = true;
                self.state = AppleMidiSessionState::Established;
            }
            _ => {
                return Err(RtpMidiSpecError::InvalidStateTransition {
                    current: self.state.label().to_string(),
                    command: AppleMidiCommandCode::Invitation.label().to_string(),
                });
            }
        }
        Ok(Some(AppleMidiHandshakePacket {
            signature: APPLE_MIDI_SIGNATURE,
            command: AppleMidiCommandCode::InvitationAccepted,
            protocol_version: APPLE_MIDI_PROTOCOL_VERSION,
            initiator_token: packet.initiator_token,
            ssrc: self.local_ssrc,
            peer_name: self.local_name.clone(),
            channel: packet.channel,
        }))
    }

    fn handle_invitation_accepted(
        &mut self,
        packet: &AppleMidiHandshakePacket,
    ) -> Result<Option<AppleMidiHandshakePacket>, RtpMidiSpecError> {
        if packet.initiator_token != self.initiator_token {
            return Err(RtpMidiSpecError::TokenMismatch {
                expected: self.initiator_token,
                actual: packet.initiator_token,
            });
        }
        match (self.state, packet.channel) {
            (AppleMidiSessionState::InvitingControl, AppleMidiChannelKind::Control) => {
                self.remote_ssrc = Some(packet.ssrc);
                self.remote_name = Some(packet.peer_name.clone());
                self.control_established = true;
                self.state = AppleMidiSessionState::InvitingData;
                let data_inv = self.start_invitation(AppleMidiChannelKind::Data)?;
                Ok(Some(data_inv))
            }
            (AppleMidiSessionState::InvitingData, AppleMidiChannelKind::Data) => {
                if let Some(expected_ssrc) = self.remote_ssrc {
                    if packet.ssrc != expected_ssrc {
                        return Err(RtpMidiSpecError::SsrcMismatch {
                            expected: expected_ssrc,
                            actual: packet.ssrc,
                        });
                    }
                }
                self.data_established = true;
                self.state = AppleMidiSessionState::Established;
                Ok(None)
            }
            _ => Err(RtpMidiSpecError::InvalidStateTransition {
                current: self.state.label().to_string(),
                command: AppleMidiCommandCode::InvitationAccepted.label().to_string(),
            }),
        }
    }

    fn handle_invitation_rejected(
        &mut self,
        packet: &AppleMidiHandshakePacket,
    ) -> Result<Option<AppleMidiHandshakePacket>, RtpMidiSpecError> {
        if packet.initiator_token != self.initiator_token {
            return Err(RtpMidiSpecError::TokenMismatch {
                expected: self.initiator_token,
                actual: packet.initiator_token,
            });
        }
        match self.state {
            AppleMidiSessionState::InvitingControl | AppleMidiSessionState::InvitingData => {
                self.state = AppleMidiSessionState::Rejected;
                Ok(None)
            }
            _ => Err(RtpMidiSpecError::InvalidStateTransition {
                current: self.state.label().to_string(),
                command: AppleMidiCommandCode::InvitationRejected.label().to_string(),
            }),
        }
    }

    pub fn start_clock_sync(
        &mut self,
        t1_100us: u64,
    ) -> Result<AppleMidiClockSyncPacket, RtpMidiSpecError> {
        match self.state {
            AppleMidiSessionState::Established | AppleMidiSessionState::Syncing => {
                self.state = AppleMidiSessionState::Syncing;
                Ok(AppleMidiClockSyncPacket {
                    signature: APPLE_MIDI_SIGNATURE,
                    ssrc: self.local_ssrc,
                    count: 0,
                    timestamp1_100us: t1_100us,
                    timestamp2_100us: 0,
                    timestamp3_100us: 0,
                })
            }
            _ => Err(RtpMidiSpecError::InvalidStateTransition {
                current: self.state.label().to_string(),
                command: AppleMidiCommandCode::ClockSync.label().to_string(),
            }),
        }
    }

    pub fn handle_clock_sync(
        &mut self,
        packet: &AppleMidiClockSyncPacket,
        local_now_100us: u64,
    ) -> Result<Option<AppleMidiClockSyncPacket>, RtpMidiSpecError> {
        if packet.signature != APPLE_MIDI_SIGNATURE {
            return Err(RtpMidiSpecError::InvalidSignature(packet.signature));
        }
        match self.state {
            AppleMidiSessionState::Established | AppleMidiSessionState::Syncing => {}
            _ => {
                return Err(RtpMidiSpecError::InvalidStateTransition {
                    current: self.state.label().to_string(),
                    command: AppleMidiCommandCode::ClockSync.label().to_string(),
                });
            }
        }
        if let Some(expected_ssrc) = self.remote_ssrc {
            if packet.ssrc != expected_ssrc {
                return Err(RtpMidiSpecError::SsrcMismatch {
                    expected: expected_ssrc,
                    actual: packet.ssrc,
                });
            }
        }
        match packet.count {
            0 => {
                self.state = AppleMidiSessionState::Syncing;
                Ok(Some(AppleMidiClockSyncPacket {
                    signature: APPLE_MIDI_SIGNATURE,
                    ssrc: self.local_ssrc,
                    count: 1,
                    timestamp1_100us: packet.timestamp1_100us,
                    timestamp2_100us: local_now_100us,
                    timestamp3_100us: 0,
                }))
            }
            1 => {
                if local_now_100us < packet.timestamp1_100us {
                    return Err(RtpMidiSpecError::InvalidClockTimestampOrder);
                }
                self.record_clock_sample(
                    packet.timestamp1_100us,
                    packet.timestamp2_100us,
                    local_now_100us,
                );
                self.state = AppleMidiSessionState::Established;
                Ok(Some(AppleMidiClockSyncPacket {
                    signature: APPLE_MIDI_SIGNATURE,
                    ssrc: self.local_ssrc,
                    count: 2,
                    timestamp1_100us: packet.timestamp1_100us,
                    timestamp2_100us: packet.timestamp2_100us,
                    timestamp3_100us: local_now_100us,
                }))
            }
            2 => {
                if packet.timestamp3_100us < packet.timestamp1_100us {
                    return Err(RtpMidiSpecError::InvalidClockTimestampOrder);
                }
                self.record_clock_sample(
                    packet.timestamp1_100us,
                    packet.timestamp2_100us,
                    packet.timestamp3_100us,
                );
                self.state = AppleMidiSessionState::Established;
                Ok(None)
            }
            other => Err(RtpMidiSpecError::InvalidClockSyncCount(other)),
        }
    }

    fn record_clock_sample(&mut self, t1: u64, t2: u64, t3: u64) {
        let rtt = t3.saturating_sub(t1);
        let midpoint = ((t1 as i128) + (t3 as i128)) / 2;
        let offset_i128 = midpoint - (t2 as i128);
        let offset = offset_i128.clamp(i64::MIN as i128, i64::MAX as i128) as i64;
        if self.sync_history.len() == self.history_limit {
            self.sync_history.remove(0);
        }
        self.sync_history.push((rtt, offset));
        let updated = match &self.clock_sync {
            None => ClockSyncEstimate {
                rtt_100us: rtt,
                clock_offset_100us: offset,
                sample_count: 1,
                smoothed_rtt_100us: rtt,
                min_rtt_100us: rtt,
                max_rtt_100us: rtt,
            },
            Some(prev) => {
                let smoothed =
                    ((prev.smoothed_rtt_100us.saturating_mul(7)).saturating_add(rtt)) / 8;
                ClockSyncEstimate {
                    rtt_100us: rtt,
                    clock_offset_100us: offset,
                    sample_count: prev.sample_count.saturating_add(1),
                    smoothed_rtt_100us: smoothed,
                    min_rtt_100us: prev.min_rtt_100us.min(rtt),
                    max_rtt_100us: prev.max_rtt_100us.max(rtt),
                }
            }
        };
        self.clock_sync = Some(updated);
    }

    pub fn build_receiver_feedback(
        &self,
        checkpoint_seq: u16,
    ) -> Result<AppleMidiReceiverFeedbackPacket, RtpMidiSpecError> {
        match self.state {
            AppleMidiSessionState::Established | AppleMidiSessionState::Syncing => {
                Ok(AppleMidiReceiverFeedbackPacket {
                    signature: APPLE_MIDI_SIGNATURE,
                    ssrc: self.local_ssrc,
                    checkpoint_seq,
                })
            }
            _ => Err(RtpMidiSpecError::InvalidStateTransition {
                current: self.state.label().to_string(),
                command: AppleMidiCommandCode::ReceiverFeedback.label().to_string(),
            }),
        }
    }

    pub fn handle_receiver_feedback(
        &mut self,
        packet: &AppleMidiReceiverFeedbackPacket,
    ) -> Result<u16, RtpMidiSpecError> {
        if packet.signature != APPLE_MIDI_SIGNATURE {
            return Err(RtpMidiSpecError::InvalidSignature(packet.signature));
        }
        match self.state {
            AppleMidiSessionState::Established | AppleMidiSessionState::Syncing => {}
            _ => {
                return Err(RtpMidiSpecError::InvalidStateTransition {
                    current: self.state.label().to_string(),
                    command: AppleMidiCommandCode::ReceiverFeedback.label().to_string(),
                });
            }
        }
        if let Some(expected_ssrc) = self.remote_ssrc {
            if packet.ssrc != expected_ssrc {
                return Err(RtpMidiSpecError::SsrcMismatch {
                    expected: expected_ssrc,
                    actual: packet.ssrc,
                });
            }
        }
        match self.last_checkpoint_seq {
            None => {
                self.last_checkpoint_seq = Some(packet.checkpoint_seq);
            }
            Some(prev) => {
                if is_seq_newer(packet.checkpoint_seq, prev) {
                    self.last_checkpoint_seq = Some(packet.checkpoint_seq);
                }
            }
        }
        Ok(match self.last_checkpoint_seq {
            Some(seq) => seq,
            None => packet.checkpoint_seq,
        })
    }

    pub fn close_session(&mut self) -> Result<AppleMidiHandshakePacket, RtpMidiSpecError> {
        if self.state == AppleMidiSessionState::Closed {
            return Err(RtpMidiSpecError::InvalidStateTransition {
                current: self.state.label().to_string(),
                command: AppleMidiCommandCode::EndSession.label().to_string(),
            });
        }
        self.state = AppleMidiSessionState::Closed;
        self.control_established = false;
        self.data_established = false;
        Ok(AppleMidiHandshakePacket {
            signature: APPLE_MIDI_SIGNATURE,
            command: AppleMidiCommandCode::EndSession,
            protocol_version: APPLE_MIDI_PROTOCOL_VERSION,
            initiator_token: self.initiator_token,
            ssrc: self.local_ssrc,
            peer_name: self.local_name.clone(),
            channel: AppleMidiChannelKind::Control,
        })
    }

    pub fn handle_bye(
        &mut self,
        packet: &AppleMidiHandshakePacket,
    ) -> Result<(), RtpMidiSpecError> {
        if packet.signature != APPLE_MIDI_SIGNATURE {
            return Err(RtpMidiSpecError::InvalidSignature(packet.signature));
        }
        if packet.command != AppleMidiCommandCode::EndSession {
            return Err(RtpMidiSpecError::InvalidStateTransition {
                current: self.state.label().to_string(),
                command: packet.command.label().to_string(),
            });
        }
        if let Some(expected_ssrc) = self.remote_ssrc {
            if packet.ssrc != expected_ssrc {
                return Err(RtpMidiSpecError::SsrcMismatch {
                    expected: expected_ssrc,
                    actual: packet.ssrc,
                });
            }
        }
        self.state = AppleMidiSessionState::Closed;
        self.control_established = false;
        self.data_established = false;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpMidiCommandHeader {
    pub long_header: bool,
    pub has_journal: bool,
    pub has_initial_delta: bool,
    pub phantom_status: bool,
    pub command_length: u16,
}

impl RtpMidiCommandHeader {
    pub fn validate(&self, actual_byte_len: usize) -> Result<(), RtpMidiSpecError> {
        if !self.long_header && self.command_length > SHORT_COMMAND_LEN_MAX {
            return Err(RtpMidiSpecError::InvalidHeaderFlag(
                "短头部模式 B=0 时命令区长度不得超过 15 字节".to_string(),
            ));
        }
        if self.long_header && self.command_length > LONG_COMMAND_LEN_MAX {
            return Err(RtpMidiSpecError::InvalidHeaderFlag(
                "长头部模式 B=1 时命令区长度不得超过 4095 字节".to_string(),
            ));
        }
        if self.command_length == 0 && (self.has_initial_delta || self.phantom_status) {
            return Err(RtpMidiSpecError::InvalidHeaderFlag(
                "空命令区不允许设置 Z 或 P 标志位".to_string(),
            ));
        }
        if self.command_length as usize != actual_byte_len {
            return Err(RtpMidiSpecError::InvalidPayloadLength {
                declared: self.command_length as usize,
                actual: actual_byte_len,
            });
        }
        Ok(())
    }

    pub fn encode_header_bytes(&self) -> Result<Vec<u8>, RtpMidiSpecError> {
        let mut flags: u8 = 0;
        if self.long_header {
            flags |= 0x80;
        }
        if self.has_journal {
            flags |= 0x40;
        }
        if self.has_initial_delta {
            flags |= 0x20;
        }
        if self.phantom_status {
            flags |= 0x10;
        }
        if self.long_header {
            if self.command_length > LONG_COMMAND_LEN_MAX {
                return Err(RtpMidiSpecError::InvalidHeaderFlag(
                    "长头部命令区长度超过 12 位上限 4095".to_string(),
                ));
            }
            let high = ((self.command_length >> 8) & 0x0F) as u8;
            let low = (self.command_length & 0xFF) as u8;
            Ok(vec![flags | high, low])
        } else {
            if self.command_length > SHORT_COMMAND_LEN_MAX {
                return Err(RtpMidiSpecError::InvalidHeaderFlag(
                    "短头部命令区长度超过 4 位上限 15".to_string(),
                ));
            }
            Ok(vec![flags | (self.command_length as u8 & 0x0F)])
        }
    }

    pub fn decode_header_bytes(bytes: &[u8]) -> Result<(Self, usize), RtpMidiSpecError> {
        let first = match bytes.first() {
            Some(b) => *b,
            None => {
                return Err(RtpMidiSpecError::InvalidHeaderFlag(
                    "RTP-MIDI 命令区头部字节为空".to_string(),
                ));
            }
        };
        let long_header = (first & 0x80) != 0;
        let has_journal = (first & 0x40) != 0;
        let has_initial_delta = (first & 0x20) != 0;
        let phantom_status = (first & 0x10) != 0;
        if long_header {
            let second = match bytes.get(1) {
                Some(b) => *b,
                None => {
                    return Err(RtpMidiSpecError::InvalidHeaderFlag(
                        "长头部模式缺少第二字节长度字段".to_string(),
                    ));
                }
            };
            let command_length = (((first & 0x0F) as u16) << 8) | (second as u16);
            Ok((
                Self {
                    long_header,
                    has_journal,
                    has_initial_delta,
                    phantom_status,
                    command_length,
                },
                2,
            ))
        } else {
            let command_length = (first & 0x0F) as u16;
            Ok((
                Self {
                    long_header,
                    has_journal,
                    has_initial_delta,
                    phantom_status,
                    command_length,
                },
                1,
            ))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiVoiceMessage {
    NoteOff {
        channel: u8,
        pitch: u8,
        velocity: u8,
    },
    NoteOn {
        channel: u8,
        pitch: u8,
        velocity: u8,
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

impl MidiVoiceMessage {
    pub fn validate(&self) -> Result<(), RtpMidiSpecError> {
        let ch = self.channel();
        if ch > MIDI_CHANNEL_MAX {
            return Err(RtpMidiSpecError::InvalidMidiChannel(ch));
        }
        match *self {
            Self::NoteOff {
                pitch, velocity, ..
            }
            | Self::NoteOn {
                pitch, velocity, ..
            } => {
                if pitch > MIDI_DATA_MAX {
                    return Err(RtpMidiSpecError::InvalidMidiDataByte(pitch));
                }
                if velocity > MIDI_DATA_MAX {
                    return Err(RtpMidiSpecError::InvalidMidiDataByte(velocity));
                }
            }
            Self::ControlChange {
                controller, value, ..
            } => {
                if controller > MIDI_DATA_MAX {
                    return Err(RtpMidiSpecError::InvalidMidiDataByte(controller));
                }
                if value > MIDI_DATA_MAX {
                    return Err(RtpMidiSpecError::InvalidMidiDataByte(value));
                }
            }
            Self::ProgramChange { program, .. } => {
                if program > MIDI_DATA_MAX {
                    return Err(RtpMidiSpecError::InvalidMidiDataByte(program));
                }
            }
            Self::ChannelPressure { pressure, .. } => {
                if pressure > MIDI_DATA_MAX {
                    return Err(RtpMidiSpecError::InvalidMidiDataByte(pressure));
                }
            }
            Self::PitchBend { value, .. } => {
                if value > PITCH_BEND_MAX {
                    return Err(RtpMidiSpecError::InvalidPitchBend(value));
                }
            }
        }
        Ok(())
    }

    pub fn channel(&self) -> u8 {
        match *self {
            Self::NoteOff { channel, .. }
            | Self::NoteOn { channel, .. }
            | Self::ControlChange { channel, .. }
            | Self::ProgramChange { channel, .. }
            | Self::ChannelPressure { channel, .. }
            | Self::PitchBend { channel, .. } => channel,
        }
    }

    pub fn encoded_len(&self) -> usize {
        match self {
            Self::ProgramChange { .. } | Self::ChannelPressure { .. } => 2,
            Self::NoteOff { .. }
            | Self::NoteOn { .. }
            | Self::ControlChange { .. }
            | Self::PitchBend { .. } => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimedMidiCommand {
    pub delta_ticks: u32,
    pub message: MidiVoiceMessage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryJournalHeader {
    pub single_packet_loss: bool,
    pub has_system_journal: bool,
    pub has_channel_journal: bool,
    pub enhanced_encoding: bool,
    pub total_channels: u8,
    pub checkpoint_seq: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterCEntry {
    pub controller: u8,
    pub value: u8,
    pub is_toggle: bool,
    pub toggle_count: u8,
    pub last_seq: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChapterCJournal {
    pub controllers: BTreeMap<u8, ChapterCEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterPJournal {
    pub program: u8,
    pub bank_msb: Option<u8>,
    pub bank_lsb: Option<u8>,
    pub last_seq: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterNNoteEntry {
    pub pitch: u8,
    pub velocity: u8,
    pub is_active: bool,
    pub last_seq: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChapterNJournal {
    pub notes: BTreeMap<u8, ChapterNNoteEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterWJournal {
    pub pitch_bend: u16,
    pub last_seq: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterTJournal {
    pub pressure: u8,
    pub last_seq: u16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChannelRecoveryJournal {
    pub channel: u8,
    pub chapter_c: Option<ChapterCJournal>,
    pub chapter_p: Option<ChapterPJournal>,
    pub chapter_n: Option<ChapterNJournal>,
    pub chapter_w: Option<ChapterWJournal>,
    pub chapter_t: Option<ChapterTJournal>,
}

impl ChannelRecoveryJournal {
    pub fn is_empty(&self) -> bool {
        self.chapter_c.is_none()
            && self.chapter_p.is_none()
            && self.chapter_n.is_none()
            && self.chapter_w.is_none()
            && self.chapter_t.is_none()
    }

    pub fn validate(&self) -> Result<(), RtpMidiSpecError> {
        if self.channel > MIDI_CHANNEL_MAX {
            return Err(RtpMidiSpecError::InvalidMidiChannel(self.channel));
        }
        if let Some(ch_c) = &self.chapter_c {
            for (&cc, entry) in &ch_c.controllers {
                if cc > MIDI_DATA_MAX || entry.controller > MIDI_DATA_MAX {
                    return Err(RtpMidiSpecError::InvalidMidiDataByte(
                        cc.max(entry.controller),
                    ));
                }
                if entry.value > MIDI_DATA_MAX {
                    return Err(RtpMidiSpecError::InvalidMidiDataByte(entry.value));
                }
            }
        }
        if let Some(ch_p) = &self.chapter_p {
            if ch_p.program > MIDI_DATA_MAX {
                return Err(RtpMidiSpecError::InvalidMidiDataByte(ch_p.program));
            }
            if let Some(msb) = ch_p.bank_msb {
                if msb > MIDI_DATA_MAX {
                    return Err(RtpMidiSpecError::InvalidMidiDataByte(msb));
                }
            }
            if let Some(lsb) = ch_p.bank_lsb {
                if lsb > MIDI_DATA_MAX {
                    return Err(RtpMidiSpecError::InvalidMidiDataByte(lsb));
                }
            }
        }
        if let Some(ch_n) = &self.chapter_n {
            for (&pitch, entry) in &ch_n.notes {
                if pitch > MIDI_DATA_MAX || entry.pitch > MIDI_DATA_MAX {
                    return Err(RtpMidiSpecError::InvalidMidiDataByte(
                        pitch.max(entry.pitch),
                    ));
                }
                if entry.velocity > MIDI_DATA_MAX {
                    return Err(RtpMidiSpecError::InvalidMidiDataByte(entry.velocity));
                }
            }
        }
        if let Some(ch_w) = &self.chapter_w {
            if ch_w.pitch_bend > PITCH_BEND_MAX {
                return Err(RtpMidiSpecError::InvalidPitchBend(ch_w.pitch_bend));
            }
        }
        if let Some(ch_t) = &self.chapter_t {
            if ch_t.pressure > MIDI_DATA_MAX {
                return Err(RtpMidiSpecError::InvalidMidiDataByte(ch_t.pressure));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryJournalSnapshot {
    pub header: RecoveryJournalHeader,
    pub channels: BTreeMap<u8, ChannelRecoveryJournal>,
}

impl RecoveryJournalSnapshot {
    pub fn validate(&self) -> Result<(), RtpMidiSpecError> {
        if self.header.has_channel_journal {
            if self.header.total_channels == 0 || self.header.total_channels > 16 {
                return Err(RtpMidiSpecError::InvalidHeaderFlag(
                    "通道恢复日志总通道数必须在 1 至 16 之间".to_string(),
                ));
            }
            if self.channels.len() != self.header.total_channels as usize {
                return Err(RtpMidiSpecError::InvalidHeaderFlag(
                    "通道恢复日志声明通道数与实际映射表不一致".to_string(),
                ));
            }
        } else if !self.channels.is_empty() {
            return Err(RtpMidiSpecError::InvalidHeaderFlag(
                "未启用通道日志标志 A 时不得携带通道恢复记录".to_string(),
            ));
        }
        for (&ch, journal) in &self.channels {
            if ch != journal.channel {
                return Err(RtpMidiSpecError::InvalidMidiChannel(ch));
            }
            journal.validate()?;
        }
        Ok(())
    }

    pub fn prune_before(&mut self, checkpoint_seq: u16) -> usize {
        let mut pruned: usize = 0;
        let mut empty_channels = Vec::new();
        for (&ch, cj) in &mut self.channels {
            if let Some(ch_c) = &mut cj.chapter_c {
                let before = ch_c.controllers.len();
                ch_c.controllers
                    .retain(|_, entry| is_seq_newer(entry.last_seq, checkpoint_seq));
                pruned = pruned.saturating_add(before.saturating_sub(ch_c.controllers.len()));
                if ch_c.controllers.is_empty() {
                    cj.chapter_c = None;
                }
            }
            if let Some(ch_p) = &cj.chapter_p {
                if !is_seq_newer(ch_p.last_seq, checkpoint_seq) {
                    cj.chapter_p = None;
                    pruned = pruned.saturating_add(1);
                }
            }
            if let Some(ch_n) = &mut cj.chapter_n {
                let before = ch_n.notes.len();
                ch_n.notes
                    .retain(|_, entry| is_seq_newer(entry.last_seq, checkpoint_seq));
                pruned = pruned.saturating_add(before.saturating_sub(ch_n.notes.len()));
                if ch_n.notes.is_empty() {
                    cj.chapter_n = None;
                }
            }
            if let Some(ch_w) = &cj.chapter_w {
                if !is_seq_newer(ch_w.last_seq, checkpoint_seq) {
                    cj.chapter_w = None;
                    pruned = pruned.saturating_add(1);
                }
            }
            if let Some(ch_t) = &cj.chapter_t {
                if !is_seq_newer(ch_t.last_seq, checkpoint_seq) {
                    cj.chapter_t = None;
                    pruned = pruned.saturating_add(1);
                }
            }
            if cj.is_empty() {
                empty_channels.push(ch);
            }
        }
        for ch in empty_channels {
            self.channels.remove(&ch);
        }
        self.header.checkpoint_seq = checkpoint_seq;
        self.header.total_channels = self.channels.len() as u8;
        self.header.has_channel_journal = !self.channels.is_empty();
        pruned
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpMidiPacket {
    pub ssrc: u32,
    pub sequence_number: u16,
    pub rtp_timestamp_100us: u32,
    pub arrival_time_us: u64,
    pub command_header: RtpMidiCommandHeader,
    pub commands: Vec<TimedMidiCommand>,
    pub recovery_journal: Option<RecoveryJournalSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiverConfig {
    pub expected_ssrc: u32,
    pub max_jitter_us: u64,
    pub max_reorder_window: u16,
    pub replay_window_size: u16,
    pub enforce_jitter_limit: bool,
}

impl ReceiverConfig {
    pub fn validate(&self) -> Result<(), RtpMidiSpecError> {
        if self.expected_ssrc == 0 {
            return Err(RtpMidiSpecError::InvalidConfig(
                "期望的同步源标识不能为 0".to_string(),
            ));
        }
        if self.max_jitter_us == 0 {
            return Err(RtpMidiSpecError::InvalidConfig(
                "最大允许抖动窗口必须大于 0 微秒".to_string(),
            ));
        }
        if self.max_reorder_window == 0 || self.max_reorder_window >= 0x4000 {
            return Err(RtpMidiSpecError::InvalidConfig(
                "乱序窗口大小必须在 1 至 16383 之间".to_string(),
            ));
        }
        if self.replay_window_size == 0 || self.replay_window_size >= 0x4000 {
            return Err(RtpMidiSpecError::InvalidConfig(
                "幂等重放窗口大小必须在 1 至 16383 之间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelLiveState {
    pub active_notes: BTreeMap<u8, u8>,
    pub controllers: BTreeMap<u8, u8>,
    pub program: Option<u8>,
    pub bank_msb: Option<u8>,
    pub bank_lsb: Option<u8>,
    pub pitch_bend: u16,
    pub channel_pressure: u8,
}

impl Default for ChannelLiveState {
    fn default() -> Self {
        Self {
            active_notes: BTreeMap::new(),
            controllers: BTreeMap::new(),
            program: None,
            bank_msb: None,
            bank_lsb: None,
            pitch_bend: PITCH_BEND_CENTER,
            channel_pressure: 0,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JitterMetrics {
    pub estimated_jitter_us: u64,
    pub peak_jitter_us: u64,
    pub last_transit_delta_us: i64,
    pub packets_processed: u64,
    pub packets_lost: u64,
    pub duplicates_ignored: u64,
    pub wraparound_count: u64,
    pub recovered_events_total: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PacketProcessStatus {
    InOrder,
    RecoveredFromLoss {
        lost_count: u16,
        recovered_commands: Vec<MidiVoiceMessage>,
    },
    ReorderedAccepted {
        delta: i32,
    },
    DuplicateIgnored,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacketProcessReport {
    pub sequence_number: u16,
    pub status: PacketProcessStatus,
    pub emitted_commands: Vec<MidiVoiceMessage>,
    pub current_jitter_us: u64,
    pub next_checkpoint_seq: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpMidiJournalReceiver {
    config: ReceiverConfig,
    highest_seq: Option<u16>,
    contiguous_checkpoint_seq: Option<u16>,
    seen_seqs: BTreeSet<u16>,
    channels: BTreeMap<u8, ChannelLiveState>,
    last_arrival_us: Option<u64>,
    last_rtp_ts_100us: Option<u32>,
    metrics: JitterMetrics,
}

impl RtpMidiJournalReceiver {
    pub fn new(config: ReceiverConfig) -> Result<Self, RtpMidiSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            highest_seq: None,
            contiguous_checkpoint_seq: None,
            seen_seqs: BTreeSet::new(),
            channels: BTreeMap::new(),
            last_arrival_us: None,
            last_rtp_ts_100us: None,
            metrics: JitterMetrics::default(),
        })
    }

    pub fn metrics(&self) -> &JitterMetrics {
        &self.metrics
    }

    pub fn highest_seq(&self) -> Option<u16> {
        self.highest_seq
    }

    pub fn contiguous_checkpoint_seq(&self) -> Option<u16> {
        self.contiguous_checkpoint_seq
    }

    pub fn channel_state(&self, channel: u8) -> Option<&ChannelLiveState> {
        self.channels.get(&channel)
    }

    pub fn process_packet(
        &mut self,
        packet: &RtpMidiPacket,
    ) -> Result<PacketProcessReport, RtpMidiSpecError> {
        if packet.ssrc != self.config.expected_ssrc {
            return Err(RtpMidiSpecError::SsrcMismatch {
                expected: self.config.expected_ssrc,
                actual: packet.ssrc,
            });
        }
        let mut actual_cmd_bytes: usize = 0;
        for cmd in &packet.commands {
            cmd.message.validate()?;
            actual_cmd_bytes = actual_cmd_bytes.saturating_add(cmd.message.encoded_len());
        }
        packet.command_header.validate(actual_cmd_bytes)?;
        if packet.command_header.has_journal {
            match &packet.recovery_journal {
                Some(journal) => journal.validate()?,
                None => {
                    return Err(RtpMidiSpecError::InvalidHeaderFlag(
                        "头部声明携带恢复日志 J=1 但负载缺失恢复日志".to_string(),
                    ));
                }
            }
        } else if packet.recovery_journal.is_some() {
            return Err(RtpMidiSpecError::InvalidHeaderFlag(
                "头部未声明恢复日志 J=0 但负载包含恢复日志".to_string(),
            ));
        }

        if self.seen_seqs.contains(&packet.sequence_number) {
            self.metrics.duplicates_ignored = self.metrics.duplicates_ignored.saturating_add(1);
            return Ok(PacketProcessReport {
                sequence_number: packet.sequence_number,
                status: PacketProcessStatus::DuplicateIgnored,
                emitted_commands: Vec::new(),
                current_jitter_us: self.metrics.estimated_jitter_us,
                next_checkpoint_seq: match self.contiguous_checkpoint_seq {
                    Some(seq) => seq,
                    None => packet.sequence_number,
                },
            });
        }

        let (next_jitter, transit_delta) = self.compute_next_jitter(packet);
        if self.config.enforce_jitter_limit && next_jitter > self.config.max_jitter_us {
            return Err(RtpMidiSpecError::JitterWindowExceeded {
                jitter_us: next_jitter,
                limit_us: self.config.max_jitter_us,
            });
        }

        let mut recovered_commands = Vec::new();
        let status = match self.highest_seq {
            None => {
                self.highest_seq = Some(packet.sequence_number);
                self.contiguous_checkpoint_seq = Some(packet.sequence_number);
                PacketProcessStatus::InOrder
            }
            Some(prev_high) => {
                let delta = seq_delta_i32(prev_high, packet.sequence_number);
                if delta < 0 {
                    let abs_gap = (-delta) as u16;
                    if abs_gap > self.config.max_reorder_window {
                        return Err(RtpMidiSpecError::ReorderWindowExceeded {
                            gap: delta,
                            limit: self.config.max_reorder_window,
                        });
                    }
                    PacketProcessStatus::ReorderedAccepted { delta }
                } else {
                    if packet.sequence_number < prev_high {
                        self.metrics.wraparound_count =
                            self.metrics.wraparound_count.saturating_add(1);
                    }
                    if delta == 1 {
                        self.highest_seq = Some(packet.sequence_number);
                        PacketProcessStatus::InOrder
                    } else {
                        let lost_count = (delta - 1) as u16;
                        if let Some(journal) = &packet.recovery_journal {
                            if is_seq_newer(journal.header.checkpoint_seq, prev_high) {
                                return Err(RtpMidiSpecError::JournalCheckpointMismatch {
                                    checkpoint: journal.header.checkpoint_seq,
                                    expected_min: prev_high,
                                });
                            }
                            recovered_commands = self.apply_recovery_journal(journal);
                        }
                        self.metrics.packets_lost =
                            self.metrics.packets_lost.saturating_add(lost_count as u64);
                        self.metrics.recovered_events_total = self
                            .metrics
                            .recovered_events_total
                            .saturating_add(recovered_commands.len() as u64);
                        self.highest_seq = Some(packet.sequence_number);
                        PacketProcessStatus::RecoveredFromLoss {
                            lost_count,
                            recovered_commands: recovered_commands.clone(),
                        }
                    }
                }
            }
        };

        self.metrics.estimated_jitter_us = next_jitter;
        self.metrics.peak_jitter_us = self.metrics.peak_jitter_us.max(next_jitter);
        self.metrics.last_transit_delta_us = transit_delta;
        self.metrics.packets_processed = self.metrics.packets_processed.saturating_add(1);
        self.last_arrival_us = Some(packet.arrival_time_us);
        self.last_rtp_ts_100us = Some(packet.rtp_timestamp_100us);

        let mut emitted = recovered_commands;
        for timed in &packet.commands {
            self.apply_live_message(&timed.message);
            emitted.push(timed.message.clone());
        }

        self.seen_seqs.insert(packet.sequence_number);
        self.prune_replay_window();
        self.advance_contiguous_checkpoint();

        Ok(PacketProcessReport {
            sequence_number: packet.sequence_number,
            status,
            emitted_commands: emitted,
            current_jitter_us: self.metrics.estimated_jitter_us,
            next_checkpoint_seq: match self.contiguous_checkpoint_seq {
                Some(seq) => seq,
                None => packet.sequence_number,
            },
        })
    }

    pub fn reconcile_journal_idempotent(
        &mut self,
        journal: &RecoveryJournalSnapshot,
    ) -> Result<Vec<MidiVoiceMessage>, RtpMidiSpecError> {
        journal.validate()?;
        let recovered = self.apply_recovery_journal(journal);
        self.metrics.recovered_events_total = self
            .metrics
            .recovered_events_total
            .saturating_add(recovered.len() as u64);
        Ok(recovered)
    }

    fn compute_next_jitter(&self, packet: &RtpMidiPacket) -> (u64, i64) {
        match (self.last_arrival_us, self.last_rtp_ts_100us) {
            (Some(prev_arr), Some(prev_rtp)) => {
                let arr_delta = (packet.arrival_time_us as i128) - (prev_arr as i128);
                let rtp_diff_u32 = packet.rtp_timestamp_100us.wrapping_sub(prev_rtp);
                let rtp_diff_ticks = if rtp_diff_u32 < 0x8000_0000 {
                    rtp_diff_u32 as i128
                } else {
                    (rtp_diff_u32 as i128) - 0x1_0000_0000_i128
                };
                let rtp_delta_us = rtp_diff_ticks * 100;
                let transit_diff = arr_delta - rtp_delta_us;
                let abs_diff = transit_diff.unsigned_abs().min(u64::MAX as u128) as u64;
                let prev_j = self.metrics.estimated_jitter_us;
                let updated = if self.metrics.packets_processed <= 1 {
                    abs_diff
                } else {
                    ((prev_j.saturating_mul(15)).saturating_add(abs_diff)) / 16
                };
                let clamped_delta = transit_diff.clamp(i64::MIN as i128, i64::MAX as i128) as i64;
                (updated, clamped_delta)
            }
            _ => (0, 0),
        }
    }

    fn apply_recovery_journal(
        &mut self,
        journal: &RecoveryJournalSnapshot,
    ) -> Vec<MidiVoiceMessage> {
        let mut actions = Vec::new();
        for (&ch, cj) in &journal.channels {
            let state = self.channels.entry(ch).or_default();
            if let Some(ch_p) = &cj.chapter_p {
                if let Some(msb) = ch_p.bank_msb {
                    if state.bank_msb != Some(msb) {
                        state.bank_msb = Some(msb);
                        state.controllers.insert(0, msb);
                        actions.push(MidiVoiceMessage::ControlChange {
                            channel: ch,
                            controller: 0,
                            value: msb,
                        });
                    }
                }
                if let Some(lsb) = ch_p.bank_lsb {
                    if state.bank_lsb != Some(lsb) {
                        state.bank_lsb = Some(lsb);
                        state.controllers.insert(32, lsb);
                        actions.push(MidiVoiceMessage::ControlChange {
                            channel: ch,
                            controller: 32,
                            value: lsb,
                        });
                    }
                }
                if state.program != Some(ch_p.program) {
                    state.program = Some(ch_p.program);
                    actions.push(MidiVoiceMessage::ProgramChange {
                        channel: ch,
                        program: ch_p.program,
                    });
                }
            }
            if let Some(ch_c) = &cj.chapter_c {
                for (&cc, entry) in &ch_c.controllers {
                    let existing = state.controllers.get(&cc).copied();
                    if existing != Some(entry.value) {
                        state.controllers.insert(cc, entry.value);
                        actions.push(MidiVoiceMessage::ControlChange {
                            channel: ch,
                            controller: cc,
                            value: entry.value,
                        });
                    }
                }
            }
            if let Some(ch_w) = &cj.chapter_w {
                if state.pitch_bend != ch_w.pitch_bend {
                    state.pitch_bend = ch_w.pitch_bend;
                    actions.push(MidiVoiceMessage::PitchBend {
                        channel: ch,
                        value: ch_w.pitch_bend,
                    });
                }
            }
            if let Some(ch_t) = &cj.chapter_t {
                if state.channel_pressure != ch_t.pressure {
                    state.channel_pressure = ch_t.pressure;
                    actions.push(MidiVoiceMessage::ChannelPressure {
                        channel: ch,
                        pressure: ch_t.pressure,
                    });
                }
            }
            if let Some(ch_n) = &cj.chapter_n {
                for (&pitch, entry) in &ch_n.notes {
                    if entry.is_active {
                        let current_vel = state.active_notes.get(&pitch).copied();
                        if current_vel != Some(entry.velocity) {
                            state.active_notes.insert(pitch, entry.velocity);
                            actions.push(MidiVoiceMessage::NoteOn {
                                channel: ch,
                                pitch,
                                velocity: entry.velocity,
                            });
                        }
                    } else if state.active_notes.remove(&pitch).is_some() {
                        actions.push(MidiVoiceMessage::NoteOff {
                            channel: ch,
                            pitch,
                            velocity: 0,
                        });
                    }
                }
            }
        }
        actions
    }

    fn apply_live_message(&mut self, msg: &MidiVoiceMessage) {
        let state = self.channels.entry(msg.channel()).or_default();
        match *msg {
            MidiVoiceMessage::NoteOn {
                pitch, velocity, ..
            } => {
                if velocity == 0 {
                    state.active_notes.remove(&pitch);
                } else {
                    state.active_notes.insert(pitch, velocity);
                }
            }
            MidiVoiceMessage::NoteOff { pitch, .. } => {
                state.active_notes.remove(&pitch);
            }
            MidiVoiceMessage::ControlChange {
                controller, value, ..
            } => {
                state.controllers.insert(controller, value);
                if controller == 0 {
                    state.bank_msb = Some(value);
                } else if controller == 32 {
                    state.bank_lsb = Some(value);
                }
            }
            MidiVoiceMessage::ProgramChange { program, .. } => {
                state.program = Some(program);
            }
            MidiVoiceMessage::ChannelPressure { pressure, .. } => {
                state.channel_pressure = pressure;
            }
            MidiVoiceMessage::PitchBend { value, .. } => {
                state.pitch_bend = value;
            }
        }
    }

    fn prune_replay_window(&mut self) {
        let high = match self.highest_seq {
            Some(s) => s,
            None => return,
        };
        let window = self.config.replay_window_size as i32;
        self.seen_seqs.retain(|&seq| {
            let delta = seq_delta_i32(high, seq);
            delta <= 0 && (-delta) <= window
        });
    }

    fn advance_contiguous_checkpoint(&mut self) {
        let mut cursor = match self.contiguous_checkpoint_seq {
            Some(c) => c,
            None => return,
        };
        if let Some(high) = self.highest_seq {
            if let Some(dist) = seq_distance_forward(cursor, high) {
                if dist > self.config.max_reorder_window {
                    cursor = high;
                }
            }
        }
        loop {
            let next = cursor.wrapping_add(1);
            if self.seen_seqs.contains(&next) {
                cursor = next;
            } else {
                break;
            }
        }
        self.contiguous_checkpoint_seq = Some(cursor);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtpMidiJournalSender {
    ssrc: u32,
    next_seq: u16,
    checkpoint_seq: u16,
    journal_channels: BTreeMap<u8, ChannelRecoveryJournal>,
}

impl RtpMidiJournalSender {
    pub fn new(ssrc: u32, initial_seq: u16) -> Result<Self, RtpMidiSpecError> {
        if ssrc == 0 {
            return Err(RtpMidiSpecError::InvalidConfig(
                "发送端同步源标识不能为 0".to_string(),
            ));
        }
        Ok(Self {
            ssrc,
            next_seq: initial_seq,
            checkpoint_seq: initial_seq.wrapping_sub(1),
            journal_channels: BTreeMap::new(),
        })
    }

    pub fn next_seq(&self) -> u16 {
        self.next_seq
    }

    pub fn checkpoint_seq(&self) -> u16 {
        self.checkpoint_seq
    }

    pub fn build_packet(
        &mut self,
        rtp_timestamp_100us: u32,
        arrival_time_us: u64,
        commands: Vec<TimedMidiCommand>,
        include_journal: bool,
    ) -> Result<RtpMidiPacket, RtpMidiSpecError> {
        let mut cmd_bytes: usize = 0;
        for cmd in &commands {
            cmd.message.validate()?;
            cmd_bytes = cmd_bytes.saturating_add(cmd.message.encoded_len());
        }
        if cmd_bytes > LONG_COMMAND_LEN_MAX as usize {
            return Err(RtpMidiSpecError::InvalidHeaderFlag(
                "单包 MIDI 命令区长度超过 4095 字节上限".to_string(),
            ));
        }
        let seq = self.next_seq;
        let snapshot = if include_journal {
            Some(RecoveryJournalSnapshot {
                header: RecoveryJournalHeader {
                    single_packet_loss: false,
                    has_system_journal: false,
                    has_channel_journal: !self.journal_channels.is_empty(),
                    enhanced_encoding: false,
                    total_channels: self.journal_channels.len() as u8,
                    checkpoint_seq: self.checkpoint_seq,
                },
                channels: self.journal_channels.clone(),
            })
        } else {
            None
        };

        for cmd in &commands {
            self.record_command_in_journal(seq, &cmd.message);
        }

        let long_header = cmd_bytes > SHORT_COMMAND_LEN_MAX as usize;
        let has_initial_delta = match commands.first() {
            Some(c) => c.delta_ticks > 0,
            None => false,
        };
        let command_header = RtpMidiCommandHeader {
            long_header,
            has_journal: snapshot.is_some(),
            has_initial_delta,
            phantom_status: false,
            command_length: cmd_bytes as u16,
        };
        self.next_seq = self.next_seq.wrapping_add(1);

        Ok(RtpMidiPacket {
            ssrc: self.ssrc,
            sequence_number: seq,
            rtp_timestamp_100us,
            arrival_time_us,
            command_header,
            commands,
            recovery_journal: snapshot,
        })
    }

    pub fn apply_receiver_feedback(
        &mut self,
        feedback: &AppleMidiReceiverFeedbackPacket,
    ) -> Result<usize, RtpMidiSpecError> {
        if feedback.signature != APPLE_MIDI_SIGNATURE {
            return Err(RtpMidiSpecError::InvalidSignature(feedback.signature));
        }
        let mut temp_snapshot = RecoveryJournalSnapshot {
            header: RecoveryJournalHeader {
                single_packet_loss: false,
                has_system_journal: false,
                has_channel_journal: !self.journal_channels.is_empty(),
                enhanced_encoding: false,
                total_channels: self.journal_channels.len() as u8,
                checkpoint_seq: self.checkpoint_seq,
            },
            channels: self.journal_channels.clone(),
        };
        let pruned = temp_snapshot.prune_before(feedback.checkpoint_seq);
        self.journal_channels = temp_snapshot.channels;
        self.checkpoint_seq = feedback.checkpoint_seq;
        Ok(pruned)
    }

    fn record_command_in_journal(&mut self, seq: u16, msg: &MidiVoiceMessage) {
        let ch = msg.channel();
        let entry = self
            .journal_channels
            .entry(ch)
            .or_insert_with(|| ChannelRecoveryJournal {
                channel: ch,
                ..ChannelRecoveryJournal::default()
            });
        match *msg {
            MidiVoiceMessage::NoteOn {
                pitch, velocity, ..
            } => {
                let ch_n = entry.chapter_n.get_or_insert_with(ChapterNJournal::default);
                ch_n.notes.insert(
                    pitch,
                    ChapterNNoteEntry {
                        pitch,
                        velocity,
                        is_active: velocity > 0,
                        last_seq: seq,
                    },
                );
            }
            MidiVoiceMessage::NoteOff { pitch, .. } => {
                let ch_n = entry.chapter_n.get_or_insert_with(ChapterNJournal::default);
                ch_n.notes.insert(
                    pitch,
                    ChapterNNoteEntry {
                        pitch,
                        velocity: 0,
                        is_active: false,
                        last_seq: seq,
                    },
                );
            }
            MidiVoiceMessage::ControlChange {
                controller, value, ..
            } => {
                let ch_c = entry.chapter_c.get_or_insert_with(ChapterCJournal::default);
                let is_toggle = matches!(controller, 64..=69);
                let prev_count = match ch_c.controllers.get(&controller) {
                    Some(e) => e.toggle_count,
                    None => 0,
                };
                ch_c.controllers.insert(
                    controller,
                    ChapterCEntry {
                        controller,
                        value,
                        is_toggle,
                        toggle_count: if is_toggle {
                            prev_count.wrapping_add(1)
                        } else {
                            0
                        },
                        last_seq: seq,
                    },
                );
                if controller == 0 {
                    if let Some(ch_p) = &mut entry.chapter_p {
                        ch_p.bank_msb = Some(value);
                        ch_p.last_seq = seq;
                    }
                } else if controller == 32 {
                    if let Some(ch_p) = &mut entry.chapter_p {
                        ch_p.bank_lsb = Some(value);
                        ch_p.last_seq = seq;
                    }
                }
            }
            MidiVoiceMessage::ProgramChange { program, .. } => {
                let prev_msb = entry
                    .chapter_p
                    .as_ref()
                    .and_then(|p| p.bank_msb)
                    .or_else(|| {
                        entry
                            .chapter_c
                            .as_ref()
                            .and_then(|c| c.controllers.get(&0).map(|e| e.value))
                    });
                let prev_lsb = entry
                    .chapter_p
                    .as_ref()
                    .and_then(|p| p.bank_lsb)
                    .or_else(|| {
                        entry
                            .chapter_c
                            .as_ref()
                            .and_then(|c| c.controllers.get(&32).map(|e| e.value))
                    });
                entry.chapter_p = Some(ChapterPJournal {
                    program,
                    bank_msb: prev_msb,
                    bank_lsb: prev_lsb,
                    last_seq: seq,
                });
            }
            MidiVoiceMessage::PitchBend { value, .. } => {
                entry.chapter_w = Some(ChapterWJournal {
                    pitch_bend: value,
                    last_seq: seq,
                });
            }
            MidiVoiceMessage::ChannelPressure { pressure, .. } => {
                entry.chapter_t = Some(ChapterTJournal {
                    pressure,
                    last_seq: seq,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;
