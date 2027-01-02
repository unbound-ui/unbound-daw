use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const UNIVERSAL_NON_REALTIME: u8 = 0x7E;
const BROADCAST_DEVICE_ID: u8 = 0x7F;
const GM_SUB_ID_1: u8 = 0x09;
const GM1_SYSTEM_ON_SUB_ID_2: u8 = 0x01;
const GM_SYSTEM_OFF_SUB_ID_2: u8 = 0x02;
const GM2_SYSTEM_ON_SUB_ID_2: u8 = 0x03;

const ROLAND_MANUFACTURER_ID: u8 = 0x41;
const ROLAND_DEFAULT_DEVICE_ID: u8 = 0x10;
const ROLAND_GS_MODEL_ID: u8 = 0x42;
const ROLAND_DT1_COMMAND: u8 = 0x12;
const ROLAND_GS_RESET_ADDR_MSB: u8 = 0x40;
const ROLAND_GS_RESET_ADDR_MID: u8 = 0x00;
const ROLAND_GS_RESET_ADDR_LSB: u8 = 0x7F;
const ROLAND_GS_RESET_VALUE: u8 = 0x00;

const YAMAHA_MANUFACTURER_ID: u8 = 0x43;
const YAMAHA_XG_MODEL_ID: u8 = 0x4C;
const YAMAHA_XG_PARAM_CHANGE_BASE: u8 = 0x10;
const YAMAHA_XG_RESET_ADDR_MSB: u8 = 0x00;
const YAMAHA_XG_RESET_ADDR_MID: u8 = 0x00;
const YAMAHA_XG_RESET_ADDR_LSB: u8 = 0x7E;
const YAMAHA_XG_RESET_VALUE: u8 = 0x00;

const MIN_GUARD_INTERVAL_MS: u64 = 50;
const MIDI_CHANNEL_COUNT: u8 = 16;
const DRUM_CHANNEL_INDEX: u8 = 9;
const GM2_DRUM_BANK_MSB: u8 = 120;
const DEFAULT_VOLUME_CC7: u8 = 100;
const DEFAULT_PAN_CC10: u8 = 64;
const DEFAULT_EXPRESSION_CC11: u8 = 127;
const DEFAULT_REVERB_CC91: u8 = 40;
const DEFAULT_CHORUS_CC93: u8 = 0;
const RPN_NULL_VALUE: u8 = 127;
const DEFAULT_MASTER_VOLUME: u8 = 127;
const DEFAULT_MASTER_BALANCE: u8 = 64;

const CC_ALL_SOUND_OFF: u8 = 120;
const CC_RESET_ALL_CONTROLLERS: u8 = 121;
const CC_ALL_NOTES_OFF: u8 = 123;
const STATUS_CONTROL_CHANGE_BASE: u8 = 0xB0;

pub fn min_guard_interval_ms() -> u64 {
    MIN_GUARD_INTERVAL_MS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ResetStandard {
    Gm1On,
    Gm2On,
    GmOff,
    RolandGsReset,
    YamahaXgOn,
}

impl ResetStandard {
    pub fn label(self) -> &'static str {
        match self {
            Self::Gm1On => "GM1 系统开启",
            Self::Gm2On => "GM2 系统开启",
            Self::GmOff => "GM 系统关闭",
            Self::RolandGsReset => "Roland GS 复位",
            Self::YamahaXgOn => "Yamaha XG 系统开启",
        }
    }

    pub fn requires_checksum(self) -> bool {
        matches!(self, Self::RolandGsReset)
    }

    pub fn default_device_id(self) -> u8 {
        match self {
            Self::Gm1On | Self::Gm2On | Self::GmOff => BROADCAST_DEVICE_ID,
            Self::RolandGsReset => ROLAND_DEFAULT_DEVICE_ID,
            Self::YamahaXgOn => 0x00,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResetSpecError {
    InvalidDeviceId {
        standard: ResetStandard,
        device_id: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    GuardIntervalTooShort {
        requested_ms: u64,
        minimum_ms: u64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    ArithmeticOverflow,
    EmptyFrame,
    InvalidFrameBoundary,
    InvalidDataByte {
        index: usize,
        byte: u8,
    },
    UnknownResetFrame,
    ChecksumMismatch {
        expected: u8,
        actual: u8,
    },
    EmptyHandshakeSequence,
    InvalidPhaseTransition {
        from: &'static str,
        to: &'static str,
    },
    GuardWindowActive {
        now_ms: u64,
        ends_at_ms: u64,
    },
    ClockRegression {
        previous_ms: u64,
        current_ms: u64,
    },
    StateVerificationFailed {
        channel: u8,
        reason: &'static str,
    },
}

impl fmt::Display for ResetSpecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDeviceId {
                standard,
                device_id,
            } => write!(
                formatter,
                "{} 的设备编号无效：0x{:02X}",
                standard.label(),
                device_id
            ),
            Self::InvalidChannel { channel } => {
                write!(formatter, "MIDI 通道超出 0..=15 范围：{}", channel)
            }
            Self::GuardIntervalTooShort {
                requested_ms,
                minimum_ms,
            } => write!(
                formatter,
                "保护间隔过短：{} ms，最低要求 {} ms",
                requested_ms, minimum_ms
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(formatter, "采样率必须大于 0：{} Hz", sample_rate_hz)
            }
            Self::ArithmeticOverflow => write!(formatter, "数值计算发生溢出"),
            Self::EmptyFrame => write!(formatter, "SysEx 报文为空"),
            Self::InvalidFrameBoundary => {
                write!(formatter, "SysEx 报文必须以 0xF0 起始并以 0xF7 结束")
            }
            Self::InvalidDataByte { index, byte } => write!(
                formatter,
                "SysEx 数据字节越界：索引 {} 处字节 0x{:02X} 大于 0x7F",
                index, byte
            ),
            Self::UnknownResetFrame => write!(formatter, "未识别的 GM/GM2/GS/XG 复位报文"),
            Self::ChecksumMismatch { expected, actual } => write!(
                formatter,
                "Roland 校验和错误：期望 0x{:02X}，实际 0x{:02X}",
                expected, actual
            ),
            Self::EmptyHandshakeSequence => write!(formatter, "复位握手序列不能为空"),
            Self::InvalidPhaseTransition { from, to } => {
                write!(formatter, "非法的握手状态转移：{} -> {}", from, to)
            }
            Self::GuardWindowActive { now_ms, ends_at_ms } => write!(
                formatter,
                "保护间隔尚未结束：当前 {} ms，需等待至 {} ms",
                now_ms, ends_at_ms
            ),
            Self::ClockRegression {
                previous_ms,
                current_ms,
            } => write!(
                formatter,
                "单调时钟回退：上次 {} ms，本次 {} ms",
                previous_ms, current_ms
            ),
            Self::StateVerificationFailed { channel, reason } => {
                write!(formatter, "通道 {} 初始化状态校验失败：{}", channel, reason)
            }
        }
    }
}

impl std::error::Error for ResetSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysexResetFrame {
    pub standard: ResetStandard,
    pub device_id: u8,
    pub bytes: Vec<u8>,
    pub guard_interval_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardIntervalSpec {
    pub duration_ms: u64,
}

impl GuardIntervalSpec {
    pub fn new(duration_ms: u64) -> Result<Self, ResetSpecError> {
        if duration_ms < MIN_GUARD_INTERVAL_MS {
            return Err(ResetSpecError::GuardIntervalTooShort {
                requested_ms: duration_ms,
                minimum_ms: MIN_GUARD_INTERVAL_MS,
            });
        }
        Ok(Self { duration_ms })
    }

    pub fn standard_default() -> Self {
        Self {
            duration_ms: MIN_GUARD_INTERVAL_MS,
        }
    }

    pub fn to_samples_ceil(&self, sample_rate_hz: u32) -> Result<u64, ResetSpecError> {
        if sample_rate_hz == 0 {
            return Err(ResetSpecError::InvalidSampleRate { sample_rate_hz });
        }
        let numerator = (sample_rate_hz as u128)
            .checked_mul(self.duration_ms as u128)
            .ok_or(ResetSpecError::ArithmeticOverflow)?;
        let rounded = numerator
            .checked_add(999)
            .ok_or(ResetSpecError::ArithmeticOverflow)?;
        let samples = rounded / 1000;
        u64::try_from(samples).map_err(|_| ResetSpecError::ArithmeticOverflow)
    }

    pub fn to_microseconds(&self) -> Result<u64, ResetSpecError> {
        self.duration_ms
            .checked_mul(1000)
            .ok_or(ResetSpecError::ArithmeticOverflow)
    }
}

pub fn roland_checksum(payload: &[u8]) -> u8 {
    let mut sum: u32 = 0;
    for byte in payload {
        sum = sum.wrapping_add(*byte as u32);
    }
    let remainder = (sum % 128) as u8;
    (128 - remainder) % 128
}

pub fn build_reset_frame(
    standard: ResetStandard,
    device_id: u8,
    guard: &GuardIntervalSpec,
) -> Result<SysexResetFrame, ResetSpecError> {
    if device_id > 0x7F {
        return Err(ResetSpecError::InvalidDeviceId {
            standard,
            device_id,
        });
    }
    let bytes = match standard {
        ResetStandard::Gm1On => vec![
            SYSEX_START,
            UNIVERSAL_NON_REALTIME,
            device_id,
            GM_SUB_ID_1,
            GM1_SYSTEM_ON_SUB_ID_2,
            SYSEX_END,
        ],
        ResetStandard::Gm2On => vec![
            SYSEX_START,
            UNIVERSAL_NON_REALTIME,
            device_id,
            GM_SUB_ID_1,
            GM2_SYSTEM_ON_SUB_ID_2,
            SYSEX_END,
        ],
        ResetStandard::GmOff => vec![
            SYSEX_START,
            UNIVERSAL_NON_REALTIME,
            device_id,
            GM_SUB_ID_1,
            GM_SYSTEM_OFF_SUB_ID_2,
            SYSEX_END,
        ],
        ResetStandard::RolandGsReset => {
            let body = [
                ROLAND_GS_RESET_ADDR_MSB,
                ROLAND_GS_RESET_ADDR_MID,
                ROLAND_GS_RESET_ADDR_LSB,
                ROLAND_GS_RESET_VALUE,
            ];
            let sum = roland_checksum(&body);
            vec![
                SYSEX_START,
                ROLAND_MANUFACTURER_ID,
                device_id,
                ROLAND_GS_MODEL_ID,
                ROLAND_DT1_COMMAND,
                body[0],
                body[1],
                body[2],
                body[3],
                sum,
                SYSEX_END,
            ]
        }
        ResetStandard::YamahaXgOn => {
            if device_id > 0x0F {
                return Err(ResetSpecError::InvalidDeviceId {
                    standard,
                    device_id,
                });
            }
            vec![
                SYSEX_START,
                YAMAHA_MANUFACTURER_ID,
                YAMAHA_XG_PARAM_CHANGE_BASE | device_id,
                YAMAHA_XG_MODEL_ID,
                YAMAHA_XG_RESET_ADDR_MSB,
                YAMAHA_XG_RESET_ADDR_MID,
                YAMAHA_XG_RESET_ADDR_LSB,
                YAMAHA_XG_RESET_VALUE,
                SYSEX_END,
            ]
        }
    };
    Ok(SysexResetFrame {
        standard,
        device_id,
        bytes,
        guard_interval_ms: guard.duration_ms,
    })
}

pub fn build_default_reset_frame(
    standard: ResetStandard,
) -> Result<SysexResetFrame, ResetSpecError> {
    build_reset_frame(
        standard,
        standard.default_device_id(),
        &GuardIntervalSpec::standard_default(),
    )
}

pub fn parse_reset_frame(bytes: &[u8]) -> Result<(ResetStandard, u8), ResetSpecError> {
    if bytes.is_empty() {
        return Err(ResetSpecError::EmptyFrame);
    }
    let first = bytes.first().copied().unwrap_or(0);
    let last = bytes.last().copied().unwrap_or(0);
    if bytes.len() < 2 || first != SYSEX_START || last != SYSEX_END {
        return Err(ResetSpecError::InvalidFrameBoundary);
    }
    for (offset, byte) in bytes[1..bytes.len() - 1].iter().enumerate() {
        if *byte > 0x7F {
            return Err(ResetSpecError::InvalidDataByte {
                index: offset + 1,
                byte: *byte,
            });
        }
    }
    if bytes.len() == 6 && bytes[1] == UNIVERSAL_NON_REALTIME && bytes[3] == GM_SUB_ID_1 {
        let standard = match bytes[4] {
            GM1_SYSTEM_ON_SUB_ID_2 => ResetStandard::Gm1On,
            GM_SYSTEM_OFF_SUB_ID_2 => ResetStandard::GmOff,
            GM2_SYSTEM_ON_SUB_ID_2 => ResetStandard::Gm2On,
            _ => return Err(ResetSpecError::UnknownResetFrame),
        };
        return Ok((standard, bytes[2]));
    }
    if bytes.len() == 11
        && bytes[1] == ROLAND_MANUFACTURER_ID
        && bytes[3] == ROLAND_GS_MODEL_ID
        && bytes[4] == ROLAND_DT1_COMMAND
        && bytes[5] == ROLAND_GS_RESET_ADDR_MSB
        && bytes[6] == ROLAND_GS_RESET_ADDR_MID
        && bytes[7] == ROLAND_GS_RESET_ADDR_LSB
        && bytes[8] == ROLAND_GS_RESET_VALUE
    {
        let expected = roland_checksum(&bytes[5..9]);
        let actual = bytes[9];
        if actual != expected {
            return Err(ResetSpecError::ChecksumMismatch { expected, actual });
        }
        return Ok((ResetStandard::RolandGsReset, bytes[2]));
    }
    if bytes.len() == 9
        && bytes[1] == YAMAHA_MANUFACTURER_ID
        && (bytes[2] & 0xF0) == YAMAHA_XG_PARAM_CHANGE_BASE
        && bytes[3] == YAMAHA_XG_MODEL_ID
        && bytes[4] == YAMAHA_XG_RESET_ADDR_MSB
        && bytes[5] == YAMAHA_XG_RESET_ADDR_MID
        && bytes[6] == YAMAHA_XG_RESET_ADDR_LSB
        && bytes[7] == YAMAHA_XG_RESET_VALUE
    {
        return Ok((ResetStandard::YamahaXgOn, bytes[2] & 0x0F));
    }
    Err(ResetSpecError::UnknownResetFrame)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelInitState {
    pub channel: u8,
    pub bank_msb: u8,
    pub bank_lsb: u8,
    pub program: u8,
    pub volume_cc7: u8,
    pub pan_cc10: u8,
    pub expression_cc11: u8,
    pub reverb_send_cc91: u8,
    pub chorus_send_cc93: u8,
    pub modulation_cc1: u8,
    pub sustain_cc64: u8,
    pub pitch_bend: i16,
    pub rpn_msb: u8,
    pub rpn_lsb: u8,
    pub nrpn_msb: u8,
    pub nrpn_lsb: u8,
    pub active_notes: BTreeSet<u8>,
}

impl ChannelInitState {
    pub fn zeroed_for(channel: u8, standard: ResetStandard) -> Result<Self, ResetSpecError> {
        if channel >= MIDI_CHANNEL_COUNT {
            return Err(ResetSpecError::InvalidChannel { channel });
        }
        let bank_msb = if standard == ResetStandard::Gm2On && channel == DRUM_CHANNEL_INDEX {
            GM2_DRUM_BANK_MSB
        } else {
            0
        };
        Ok(Self {
            channel,
            bank_msb,
            bank_lsb: 0,
            program: 0,
            volume_cc7: DEFAULT_VOLUME_CC7,
            pan_cc10: DEFAULT_PAN_CC10,
            expression_cc11: DEFAULT_EXPRESSION_CC11,
            reverb_send_cc91: DEFAULT_REVERB_CC91,
            chorus_send_cc93: DEFAULT_CHORUS_CC93,
            modulation_cc1: 0,
            sustain_cc64: 0,
            pitch_bend: 0,
            rpn_msb: RPN_NULL_VALUE,
            rpn_lsb: RPN_NULL_VALUE,
            nrpn_msb: RPN_NULL_VALUE,
            nrpn_lsb: RPN_NULL_VALUE,
            active_notes: BTreeSet::new(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetEventRecord {
    pub sequence: u64,
    pub standard: ResetStandard,
    pub timestamp_ms: u64,
    pub guard_interval_ms: u64,
    pub frame_len: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundModuleState {
    pub channels: BTreeMap<u8, ChannelInitState>,
    pub active_standard: Option<ResetStandard>,
    pub master_volume: u8,
    pub master_balance: u8,
    pub initialized_at_ms: Option<u64>,
    pub reset_count: u64,
    pub history: Vec<ResetEventRecord>,
}

impl SoundModuleState {
    pub fn new_uninitialized() -> Self {
        let mut channels = BTreeMap::new();
        for ch in 0..MIDI_CHANNEL_COUNT {
            if let Ok(state) = ChannelInitState::zeroed_for(ch, ResetStandard::Gm1On) {
                channels.insert(ch, state);
            }
        }
        Self {
            channels,
            active_standard: None,
            master_volume: DEFAULT_MASTER_VOLUME,
            master_balance: DEFAULT_MASTER_BALANCE,
            initialized_at_ms: None,
            reset_count: 0,
            history: Vec::new(),
        }
    }

    pub fn apply_reset(
        &mut self,
        standard: ResetStandard,
        timestamp_ms: u64,
        guard_interval_ms: u64,
        frame_len: usize,
    ) -> Result<(), ResetSpecError> {
        let mut cleared = BTreeMap::new();
        for ch in 0..MIDI_CHANNEL_COUNT {
            let entry = ChannelInitState::zeroed_for(ch, standard)?;
            cleared.insert(ch, entry);
        }
        self.channels = cleared;
        self.active_standard = Some(standard);
        self.master_volume = DEFAULT_MASTER_VOLUME;
        self.master_balance = DEFAULT_MASTER_BALANCE;
        self.initialized_at_ms = Some(timestamp_ms);
        self.reset_count = self
            .reset_count
            .checked_add(1)
            .ok_or(ResetSpecError::ArithmeticOverflow)?;
        self.history.push(ResetEventRecord {
            sequence: self.reset_count,
            standard,
            timestamp_ms,
            guard_interval_ms,
            frame_len,
        });
        Ok(())
    }

    pub fn verify_zeroed(&self, standard: ResetStandard) -> Result<(), ResetSpecError> {
        for ch in 0..MIDI_CHANNEL_COUNT {
            let state = self
                .channels
                .get(&ch)
                .ok_or(ResetSpecError::StateVerificationFailed {
                    channel: ch,
                    reason: "缺失通道状态记录",
                })?;
            let expected_bank_msb = if standard == ResetStandard::Gm2On && ch == DRUM_CHANNEL_INDEX
            {
                GM2_DRUM_BANK_MSB
            } else {
                0
            };
            if state.bank_msb != expected_bank_msb {
                return Err(ResetSpecError::StateVerificationFailed {
                    channel: ch,
                    reason: "Bank MSB 未复位至规范默认值",
                });
            }
            if state.bank_lsb != 0 || state.program != 0 {
                return Err(ResetSpecError::StateVerificationFailed {
                    channel: ch,
                    reason: "Bank LSB 或音色号未清零",
                });
            }
            if state.volume_cc7 != DEFAULT_VOLUME_CC7
                || state.pan_cc10 != DEFAULT_PAN_CC10
                || state.expression_cc11 != DEFAULT_EXPRESSION_CC11
                || state.reverb_send_cc91 != DEFAULT_REVERB_CC91
                || state.chorus_send_cc93 != DEFAULT_CHORUS_CC93
            {
                return Err(ResetSpecError::StateVerificationFailed {
                    channel: ch,
                    reason: "核心控制器默认值未对齐",
                });
            }
            if state.modulation_cc1 != 0 || state.sustain_cc64 != 0 || state.pitch_bend != 0 {
                return Err(ResetSpecError::StateVerificationFailed {
                    channel: ch,
                    reason: "调制、延音或弯音未清零",
                });
            }
            if state.rpn_msb != RPN_NULL_VALUE
                || state.rpn_lsb != RPN_NULL_VALUE
                || state.nrpn_msb != RPN_NULL_VALUE
                || state.nrpn_lsb != RPN_NULL_VALUE
            {
                return Err(ResetSpecError::StateVerificationFailed {
                    channel: ch,
                    reason: "RPN/NRPN 未复位为空指针",
                });
            }
            if !state.active_notes.is_empty() {
                return Err(ResetSpecError::StateVerificationFailed {
                    channel: ch,
                    reason: "存在未释放的活动音符",
                });
            }
        }
        Ok(())
    }
}

pub fn build_channel_cleanup_messages(channel: u8) -> Result<Vec<[u8; 3]>, ResetSpecError> {
    if channel >= MIDI_CHANNEL_COUNT {
        return Err(ResetSpecError::InvalidChannel { channel });
    }
    let status = STATUS_CONTROL_CHANGE_BASE | channel;
    Ok(vec![
        [status, CC_ALL_SOUND_OFF, 0],
        [status, CC_ALL_NOTES_OFF, 0],
        [status, CC_RESET_ALL_CONTROLLERS, 0],
    ])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandshakePhase {
    Idle,
    SendingFrame {
        index: usize,
    },
    GuardWaiting {
        index: usize,
        started_at_ms: u64,
        ends_at_ms: u64,
    },
    ClearingState,
    Ready,
}

impl HandshakePhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::SendingFrame { .. } => "发送复位报文",
            Self::GuardWaiting { .. } => "等待保护间隔",
            Self::ClearingState => "清零初始化状态",
            Self::Ready => "就绪",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetHandshakePlan {
    pub frames: Vec<SysexResetFrame>,
}

impl ResetHandshakePlan {
    pub fn new(frames: Vec<SysexResetFrame>) -> Result<Self, ResetSpecError> {
        if frames.is_empty() {
            return Err(ResetSpecError::EmptyHandshakeSequence);
        }
        for frame in &frames {
            if frame.guard_interval_ms < MIN_GUARD_INTERVAL_MS {
                return Err(ResetSpecError::GuardIntervalTooShort {
                    requested_ms: frame.guard_interval_ms,
                    minimum_ms: MIN_GUARD_INTERVAL_MS,
                });
            }
            parse_reset_frame(&frame.bytes)?;
        }
        Ok(Self { frames })
    }

    pub fn single_default(standard: ResetStandard) -> Result<Self, ResetSpecError> {
        let frame = build_default_reset_frame(standard)?;
        Self::new(vec![frame])
    }

    pub fn total_guard_duration_ms(&self) -> Result<u64, ResetSpecError> {
        let mut total: u64 = 0;
        for frame in &self.frames {
            total = total
                .checked_add(frame.guard_interval_ms)
                .ok_or(ResetSpecError::ArithmeticOverflow)?;
        }
        Ok(total)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResetHandshakeController {
    plan: ResetHandshakePlan,
    phase: HandshakePhase,
    last_clock_ms: Option<u64>,
    state: SoundModuleState,
}

impl ResetHandshakeController {
    pub fn new(plan: ResetHandshakePlan) -> Self {
        Self {
            plan,
            phase: HandshakePhase::Idle,
            last_clock_ms: None,
            state: SoundModuleState::new_uninitialized(),
        }
    }

    pub fn phase(&self) -> HandshakePhase {
        self.phase
    }

    pub fn state(&self) -> &SoundModuleState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut SoundModuleState {
        &mut self.state
    }

    fn advance_clock(&mut self, now_ms: u64) -> Result<(), ResetSpecError> {
        if let Some(prev) = self.last_clock_ms
            && now_ms < prev
        {
            return Err(ResetSpecError::ClockRegression {
                previous_ms: prev,
                current_ms: now_ms,
            });
        }
        self.last_clock_ms = Some(now_ms);
        Ok(())
    }

    pub fn start(&mut self, now_ms: u64) -> Result<&SysexResetFrame, ResetSpecError> {
        self.advance_clock(now_ms)?;
        if self.phase != HandshakePhase::Idle && self.phase != HandshakePhase::Ready {
            return Err(ResetSpecError::InvalidPhaseTransition {
                from: self.phase.label(),
                to: HandshakePhase::SendingFrame { index: 0 }.label(),
            });
        }
        self.phase = HandshakePhase::SendingFrame { index: 0 };
        self.plan
            .frames
            .first()
            .ok_or(ResetSpecError::EmptyHandshakeSequence)
    }

    pub fn mark_frame_sent(&mut self, now_ms: u64) -> Result<HandshakePhase, ResetSpecError> {
        self.advance_clock(now_ms)?;
        let index = match self.phase {
            HandshakePhase::SendingFrame { index } => index,
            other => {
                return Err(ResetSpecError::InvalidPhaseTransition {
                    from: other.label(),
                    to: HandshakePhase::GuardWaiting {
                        index: 0,
                        started_at_ms: now_ms,
                        ends_at_ms: now_ms,
                    }
                    .label(),
                });
            }
        };
        let frame = self
            .plan
            .frames
            .get(index)
            .ok_or(ResetSpecError::EmptyHandshakeSequence)?;
        let ends_at_ms = now_ms
            .checked_add(frame.guard_interval_ms)
            .ok_or(ResetSpecError::ArithmeticOverflow)?;
        let next = HandshakePhase::GuardWaiting {
            index,
            started_at_ms: now_ms,
            ends_at_ms,
        };
        self.phase = next;
        Ok(next)
    }

    pub fn poll_guard(&mut self, now_ms: u64) -> Result<HandshakePhase, ResetSpecError> {
        self.advance_clock(now_ms)?;
        let (index, ends_at_ms) = match self.phase {
            HandshakePhase::GuardWaiting {
                index, ends_at_ms, ..
            } => (index, ends_at_ms),
            other => {
                return Err(ResetSpecError::InvalidPhaseTransition {
                    from: other.label(),
                    to: HandshakePhase::ClearingState.label(),
                });
            }
        };
        if now_ms < ends_at_ms {
            return Err(ResetSpecError::GuardWindowActive { now_ms, ends_at_ms });
        }
        let next_index = index + 1;
        if next_index < self.plan.frames.len() {
            self.phase = HandshakePhase::SendingFrame { index: next_index };
        } else {
            self.phase = HandshakePhase::ClearingState;
        }
        Ok(self.phase)
    }

    pub fn complete_state_clear(&mut self, now_ms: u64) -> Result<(), ResetSpecError> {
        self.advance_clock(now_ms)?;
        if self.phase != HandshakePhase::ClearingState {
            return Err(ResetSpecError::InvalidPhaseTransition {
                from: self.phase.label(),
                to: HandshakePhase::Ready.label(),
            });
        }
        let last_frame = self
            .plan
            .frames
            .last()
            .ok_or(ResetSpecError::EmptyHandshakeSequence)?;
        self.state.apply_reset(
            last_frame.standard,
            now_ms,
            last_frame.guard_interval_ms,
            last_frame.bytes.len(),
        )?;
        self.state.verify_zeroed(last_frame.standard)?;
        self.phase = HandshakePhase::Ready;
        Ok(())
    }

    pub fn can_admit_channel_message(&self, now_ms: u64) -> bool {
        match self.phase {
            HandshakePhase::Ready => self.last_clock_ms.is_none_or(|prev| now_ms >= prev),
            _ => false,
        }
    }

    pub fn current_frame(&self) -> Option<&SysexResetFrame> {
        match self.phase {
            HandshakePhase::SendingFrame { index } => self.plan.frames.get(index),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
