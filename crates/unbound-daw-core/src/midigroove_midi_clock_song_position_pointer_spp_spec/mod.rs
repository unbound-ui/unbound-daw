use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const INTERNAL_PPQ: u64 = 960;
const MIDI_CLOCK_PPQN: u64 = 24;
const CLOCKS_PER_SPP: u64 = 6;
const TICKS_PER_SPP: u64 = INTERNAL_PPQ / 4;
const TICKS_PER_CLOCK: u64 = INTERNAL_PPQ / MIDI_CLOCK_PPQN;
const MAX_SPP_VALUE: u16 = 0x3FFF;
const MAX_DATA_BYTE: u8 = 0x7F;
const STATUS_SPP: u8 = 0xF2;
const STATUS_CLOCK: u8 = 0xF8;
const STATUS_START: u8 = 0xFA;
const STATUS_CONTINUE: u8 = 0xFB;
const STATUS_STOP: u8 = 0xFC;
const MAX_AUDIT_EVENTS: usize = 512;
const MAX_BOOKMARKS: usize = 128;

pub fn internal_ppq() -> u64 {
    INTERNAL_PPQ
}

pub fn midi_clock_ppqn() -> u64 {
    MIDI_CLOCK_PPQN
}

pub fn clocks_per_spp() -> u64 {
    CLOCKS_PER_SPP
}

pub fn ticks_per_spp() -> u64 {
    TICKS_PER_SPP
}

pub fn ticks_per_clock() -> u64 {
    TICKS_PER_CLOCK
}

pub fn max_spp_value() -> u16 {
    MAX_SPP_VALUE
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SppSpecError {
    InvalidStatusByte { actual: u8 },
    InvalidDataByte { field: &'static str, actual: u8 },
    InvalidMessageLength { expected: usize, actual: usize },
    SppOutOfRange { value: u16, max: u16 },
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    TickNotAlignedToSpp { ticks: u64, ticks_per_spp: u64 },
    TickOverflow { ticks: u64 },
    BarOutOfRange { bar: u64 },
    BeatOutOfRange { beat: u16, max_beat: u16 },
    SixteenthOutOfRange { sixteenth: u16, max_sixteenth: u16 },
    TimeSignatureNotSppDivisible { numerator: u8, denominator: u8 },
    DuplicateBookmark { id: u64 },
    BookmarkNotFound { id: u64 },
    BookmarkLimitExceeded { limit: usize },
    EmptyBookmarkLabel,
    InvalidContinueState { state: &'static str },
}

impl fmt::Display for SppSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStatusByte { actual } => {
                write!(f, "无效的 MIDI 状态字节：0x{actual:02X}")
            }
            Self::InvalidDataByte { field, actual } => {
                write!(
                    f,
                    "MIDI 数据字节 {field} 超出 7 位范围：0x{actual:02X}（允许 0x00..=0x7F）"
                )
            }
            Self::InvalidMessageLength { expected, actual } => {
                write!(
                    f,
                    "MIDI 消息长度错误：期望 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::SppOutOfRange { value, max } => {
                write!(f, "歌曲位置指针 SPP 超出 14 位范围：{value}（最大 {max}）")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "无效的拍号：{numerator}/{denominator}")
            }
            Self::TickNotAlignedToSpp {
                ticks,
                ticks_per_spp,
            } => {
                write!(
                    f,
                    "Tick 位置 {ticks} 未对齐到十六分音符 SPP 步长（{ticks_per_spp} ticks）"
                )
            }
            Self::TickOverflow { ticks } => {
                write!(f, "Tick 位置 {ticks} 超出 SPP 最大可表示范围")
            }
            Self::BarOutOfRange { bar } => {
                write!(f, "小节号无效：{bar}（必须大于等于 1）")
            }
            Self::BeatOutOfRange { beat, max_beat } => {
                write!(f, "拍号位置 {beat} 超出当前小节范围（1..={max_beat}）")
            }
            Self::SixteenthOutOfRange {
                sixteenth,
                max_sixteenth,
            } => {
                write!(
                    f,
                    "十六分音符位置 {sixteenth} 超出当前拍范围（1..={max_sixteenth}）"
                )
            }
            Self::TimeSignatureNotSppDivisible {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号 {numerator}/{denominator} 的单小节长度无法被 SPP 步长整除"
                )
            }
            Self::DuplicateBookmark { id } => {
                write!(f, "SPP 书签标识已存在：{id}")
            }
            Self::BookmarkNotFound { id } => {
                write!(f, "未找到指定的 SPP 书签：{id}")
            }
            Self::BookmarkLimitExceeded { limit } => {
                write!(f, "SPP 书签数量已达上限：{limit}")
            }
            Self::EmptyBookmarkLabel => write!(f, "SPP 书签标签不能为空"),
            Self::InvalidContinueState { state } => {
                write!(f, "当前传输状态“{state}”不允许执行 Continue 续播")
            }
        }
    }
}

impl std::error::Error for SppSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SppRoundingMode {
    Floor,
    Nearest,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SppPosition {
    value: u16,
}

impl SppPosition {
    pub fn new(value: u16) -> Result<Self, SppSpecError> {
        if value > MAX_SPP_VALUE {
            return Err(SppSpecError::SppOutOfRange {
                value,
                max: MAX_SPP_VALUE,
            });
        }
        Ok(Self { value })
    }

    pub fn zero() -> Self {
        Self { value: 0 }
    }

    pub fn raw(self) -> u16 {
        self.value
    }

    pub fn lsb(self) -> u8 {
        (self.value & u16::from(MAX_DATA_BYTE)) as u8
    }

    pub fn msb(self) -> u8 {
        ((self.value >> 7) & u16::from(MAX_DATA_BYTE)) as u8
    }

    pub fn to_bytes(self) -> [u8; 3] {
        [STATUS_SPP, self.lsb(), self.msb()]
    }

    pub fn from_bytes(status: u8, lsb: u8, msb: u8) -> Result<Self, SppSpecError> {
        if status != STATUS_SPP {
            return Err(SppSpecError::InvalidStatusByte { actual: status });
        }
        if lsb > MAX_DATA_BYTE {
            return Err(SppSpecError::InvalidDataByte {
                field: "LSB",
                actual: lsb,
            });
        }
        if msb > MAX_DATA_BYTE {
            return Err(SppSpecError::InvalidDataByte {
                field: "MSB",
                actual: msb,
            });
        }
        let value = (u16::from(msb) << 7) | u16::from(lsb);
        Self::new(value)
    }

    pub fn from_slice(bytes: &[u8]) -> Result<Self, SppSpecError> {
        if bytes.len() != 3 {
            return Err(SppSpecError::InvalidMessageLength {
                expected: 3,
                actual: bytes.len(),
            });
        }
        Self::from_bytes(bytes[0], bytes[1], bytes[2])
    }

    pub fn to_ticks(self) -> u64 {
        u64::from(self.value) * TICKS_PER_SPP
    }

    pub fn to_clocks(self) -> u64 {
        u64::from(self.value) * CLOCKS_PER_SPP
    }

    pub fn from_ticks_exact(ticks: u64) -> Result<Self, SppSpecError> {
        if !ticks.is_multiple_of(TICKS_PER_SPP) {
            return Err(SppSpecError::TickNotAlignedToSpp {
                ticks,
                ticks_per_spp: TICKS_PER_SPP,
            });
        }
        let spp = ticks / TICKS_PER_SPP;
        let spp_u16 = u16::try_from(spp).map_err(|_| SppSpecError::TickOverflow { ticks })?;
        Self::new(spp_u16).map_err(|_| SppSpecError::TickOverflow { ticks })
    }

    pub fn from_ticks_quantized(ticks: u64, mode: SppRoundingMode) -> Result<Self, SppSpecError> {
        let base = ticks / TICKS_PER_SPP;
        let rem = ticks % TICKS_PER_SPP;
        let spp = match mode {
            SppRoundingMode::Floor => base,
            SppRoundingMode::Nearest => {
                if rem * 2 >= TICKS_PER_SPP {
                    base.saturating_add(1)
                } else {
                    base
                }
            }
            SppRoundingMode::Ceil => {
                if rem > 0 {
                    base.saturating_add(1)
                } else {
                    base
                }
            }
        };
        let spp_u16 = u16::try_from(spp).map_err(|_| SppSpecError::TickOverflow { ticks })?;
        Self::new(spp_u16).map_err(|_| SppSpecError::TickOverflow { ticks })
    }

    pub fn from_clocks_floor(clocks: u64) -> Result<(Self, u8), SppSpecError> {
        let spp = clocks / CLOCKS_PER_SPP;
        let rem = (clocks % CLOCKS_PER_SPP) as u8;
        let spp_u16 = u16::try_from(spp).map_err(|_| SppSpecError::TickOverflow {
            ticks: clocks.saturating_mul(TICKS_PER_CLOCK),
        })?;
        let pos = Self::new(spp_u16).map_err(|_| SppSpecError::TickOverflow {
            ticks: clocks.saturating_mul(TICKS_PER_CLOCK),
        })?;
        Ok((pos, rem))
    }

    pub fn checked_add(self, delta: u16) -> Result<Self, SppSpecError> {
        let next = self
            .value
            .checked_add(delta)
            .ok_or(SppSpecError::SppOutOfRange {
                value: u16::MAX,
                max: MAX_SPP_VALUE,
            })?;
        Self::new(next)
    }

    pub fn saturating_sub(self, delta: u16) -> Self {
        Self {
            value: self.value.saturating_sub(delta),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SppTimeSignature {
    numerator: u8,
    denominator: u8,
}

impl SppTimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SppSpecError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_denom {
            return Err(SppSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn common_four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn numerator(self) -> u8 {
        self.numerator
    }

    pub fn denominator(self) -> u8 {
        self.denominator
    }

    pub fn ticks_per_beat(self) -> u64 {
        (INTERNAL_PPQ * 4) / u64::from(self.denominator)
    }

    pub fn ticks_per_bar(self) -> u64 {
        self.ticks_per_beat() * u64::from(self.numerator)
    }

    pub fn spp_per_bar(self) -> Option<u64> {
        let bar_ticks = self.ticks_per_bar();
        if bar_ticks.is_multiple_of(TICKS_PER_SPP) {
            Some(bar_ticks / TICKS_PER_SPP)
        } else {
            None
        }
    }

    pub fn clocks_per_bar(self) -> Option<u64> {
        self.spp_per_bar().map(|s| s * CLOCKS_PER_SPP)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarBeatSixteenth {
    pub bar: u64,
    pub beat: u16,
    pub sixteenth: u16,
    pub residual_ticks: u64,
}

pub fn align_ticks_to_bar(
    ticks: u64,
    sig: SppTimeSignature,
    mode: SppRoundingMode,
) -> Result<u64, SppSpecError> {
    let bar_ticks = sig.ticks_per_bar();
    let base = ticks / bar_ticks;
    let rem = ticks % bar_ticks;
    let target_bars = match mode {
        SppRoundingMode::Floor => base,
        SppRoundingMode::Nearest => {
            if rem * 2 >= bar_ticks {
                base.saturating_add(1)
            } else {
                base
            }
        }
        SppRoundingMode::Ceil => {
            if rem > 0 {
                base.saturating_add(1)
            } else {
                base
            }
        }
    };
    target_bars
        .checked_mul(bar_ticks)
        .ok_or(SppSpecError::TickOverflow { ticks })
}

pub fn align_spp_to_bar(
    spp: SppPosition,
    sig: SppTimeSignature,
    mode: SppRoundingMode,
) -> Result<SppPosition, SppSpecError> {
    if sig.spp_per_bar().is_none() {
        return Err(SppSpecError::TimeSignatureNotSppDivisible {
            numerator: sig.numerator(),
            denominator: sig.denominator(),
        });
    }
    let aligned_ticks = align_ticks_to_bar(spp.to_ticks(), sig, mode)?;
    SppPosition::from_ticks_exact(aligned_ticks)
}

pub fn is_bar_aligned_spp(spp: SppPosition, sig: SppTimeSignature) -> bool {
    match sig.spp_per_bar() {
        Some(step) => u64::from(spp.raw()).is_multiple_of(step),
        None => false,
    }
}

pub fn next_bar_start_spp(
    spp: SppPosition,
    sig: SppTimeSignature,
) -> Result<SppPosition, SppSpecError> {
    let bar_spps = sig
        .spp_per_bar()
        .ok_or(SppSpecError::TimeSignatureNotSppDivisible {
            numerator: sig.numerator(),
            denominator: sig.denominator(),
        })?;
    let current = u64::from(spp.raw());
    let next_bar = (current / bar_spps).saturating_add(1);
    let target = next_bar
        .checked_mul(bar_spps)
        .ok_or(SppSpecError::TickOverflow {
            ticks: spp.to_ticks(),
        })?;
    let target_u16 = u16::try_from(target).map_err(|_| SppSpecError::TickOverflow {
        ticks: target.saturating_mul(TICKS_PER_SPP),
    })?;
    SppPosition::new(target_u16)
}

pub fn previous_bar_start_spp(spp: SppPosition, sig: SppTimeSignature) -> SppPosition {
    match sig.spp_per_bar() {
        Some(bar_spps) => {
            let current = u64::from(spp.raw());
            let aligned = (current / bar_spps) * bar_spps;
            SppPosition {
                value: aligned as u16,
            }
        }
        None => SppPosition::zero(),
    }
}

pub fn ticks_to_bar_beat(ticks: u64, sig: SppTimeSignature) -> BarBeatSixteenth {
    let bar_ticks = sig.ticks_per_bar();
    let beat_ticks = sig.ticks_per_beat();
    let bar_idx = ticks / bar_ticks;
    let in_bar = ticks % bar_ticks;
    let beat_idx = in_bar / beat_ticks;
    let in_beat = in_bar % beat_ticks;
    let sixteenth_idx = in_beat / TICKS_PER_SPP;
    let residual = in_beat % TICKS_PER_SPP;
    BarBeatSixteenth {
        bar: bar_idx.saturating_add(1),
        beat: (beat_idx as u16).saturating_add(1),
        sixteenth: (sixteenth_idx as u16).saturating_add(1),
        residual_ticks: residual,
    }
}

pub fn bar_beat_to_spp(
    bar: u64,
    beat: u16,
    sixteenth: u16,
    sig: SppTimeSignature,
) -> Result<SppPosition, SppSpecError> {
    if bar == 0 {
        return Err(SppSpecError::BarOutOfRange { bar });
    }
    let max_beat = u16::from(sig.numerator());
    if beat == 0 || beat > max_beat {
        return Err(SppSpecError::BeatOutOfRange { beat, max_beat });
    }
    let beat_ticks = sig.ticks_per_beat();
    if !beat_ticks.is_multiple_of(TICKS_PER_SPP) {
        return Err(SppSpecError::TimeSignatureNotSppDivisible {
            numerator: sig.numerator(),
            denominator: sig.denominator(),
        });
    }
    let max_sixteenth = (beat_ticks / TICKS_PER_SPP) as u16;
    if sixteenth == 0 || sixteenth > max_sixteenth {
        return Err(SppSpecError::SixteenthOutOfRange {
            sixteenth,
            max_sixteenth,
        });
    }
    let total_ticks = (bar - 1)
        .checked_mul(sig.ticks_per_bar())
        .and_then(|v| v.checked_add(u64::from(beat - 1).saturating_mul(beat_ticks)))
        .and_then(|v| v.checked_add(u64::from(sixteenth - 1).saturating_mul(TICKS_PER_SPP)))
        .ok_or(SppSpecError::TickOverflow { ticks: u64::MAX })?;
    SppPosition::from_ticks_exact(total_ticks)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportRunState {
    Stopped,
    ArmedForContinue,
    Playing,
}

impl TransportRunState {
    pub fn as_zh(self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::ArmedForContinue => "待续播",
            Self::Playing => "播放中",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContinueResumePolicy {
    Immediate,
    NextClockPulse,
    NextBarBoundary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiTransportMessage {
    TimingClock,
    Start,
    Continue,
    Stop,
    SongPosition(SppPosition),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SppBookmark {
    pub id: u64,
    pub label: String,
    pub position: SppPosition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportAuditEvent {
    pub seq: u64,
    pub kind: &'static str,
    pub position_ticks: u64,
    pub spp_raw: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SppTransportSnapshot {
    pub state: TransportRunState,
    pub current_ticks: u64,
    pub current_spp: SppPosition,
    pub clock_sub_step: u8,
    pub pending_continue_ticks: Option<u64>,
    pub bar_beat: BarBeatSixteenth,
    pub total_clocks_received: u64,
    pub continue_count: u64,
    pub spp_updates: u64,
    pub bookmark_count: usize,
    pub aligned_bar_spps: BTreeSet<u16>,
}

pub struct SppTransportState {
    state: TransportRunState,
    current_ticks: u64,
    clock_sub_step: u8,
    pending_continue_target: Option<u64>,
    policy: ContinueResumePolicy,
    time_signature: SppTimeSignature,
    bookmarks: BTreeMap<u64, SppBookmark>,
    audit_log: Vec<TransportAuditEvent>,
    event_seq: u64,
    total_clocks_received: u64,
    continue_count: u64,
    spp_updates: u64,
}

impl SppTransportState {
    pub fn new(time_signature: SppTimeSignature, policy: ContinueResumePolicy) -> Self {
        Self {
            state: TransportRunState::Stopped,
            current_ticks: 0,
            clock_sub_step: 0,
            pending_continue_target: None,
            policy,
            time_signature,
            bookmarks: BTreeMap::new(),
            audit_log: Vec::new(),
            event_seq: 0,
            total_clocks_received: 0,
            continue_count: 0,
            spp_updates: 0,
        }
    }

    pub fn set_time_signature(&mut self, sig: SppTimeSignature) {
        self.time_signature = sig;
    }

    pub fn set_continue_policy(&mut self, policy: ContinueResumePolicy) {
        self.policy = policy;
    }

    pub fn current_spp(&self) -> SppPosition {
        SppPosition::from_ticks_quantized(self.current_ticks, SppRoundingMode::Floor)
            .unwrap_or_else(|_| SppPosition {
                value: MAX_SPP_VALUE,
            })
    }

    pub fn run_state(&self) -> TransportRunState {
        self.state
    }

    pub fn current_ticks(&self) -> u64 {
        self.current_ticks
    }

    pub fn pending_continue_ticks(&self) -> Option<u64> {
        self.pending_continue_target
    }

    pub fn audit_log(&self) -> &[TransportAuditEvent] {
        &self.audit_log
    }

    fn record_event(&mut self, kind: &'static str) {
        self.event_seq = self.event_seq.saturating_add(1);
        let spp_raw = self.current_spp().raw();
        let entry = TransportAuditEvent {
            seq: self.event_seq,
            kind,
            position_ticks: self.current_ticks,
            spp_raw,
        };
        if self.audit_log.len() >= MAX_AUDIT_EVENTS {
            self.audit_log.remove(0);
        }
        self.audit_log.push(entry);
    }

    pub fn handle_message(
        &mut self,
        msg: MidiTransportMessage,
    ) -> Result<SppPosition, SppSpecError> {
        match msg {
            MidiTransportMessage::Start => {
                self.current_ticks = 0;
                self.clock_sub_step = 0;
                self.pending_continue_target = None;
                self.state = TransportRunState::Playing;
                self.record_event("start");
                Ok(SppPosition::zero())
            }
            MidiTransportMessage::Stop => {
                self.state = TransportRunState::Stopped;
                self.pending_continue_target = None;
                self.record_event("stop");
                Ok(self.current_spp())
            }
            MidiTransportMessage::SongPosition(pos) => {
                self.current_ticks = pos.to_ticks();
                self.clock_sub_step = 0;
                self.spp_updates = self.spp_updates.saturating_add(1);
                self.record_event("spp");
                Ok(pos)
            }
            MidiTransportMessage::Continue => {
                if self.state == TransportRunState::Playing {
                    return Err(SppSpecError::InvalidContinueState {
                        state: self.state.as_zh(),
                    });
                }
                self.continue_count = self.continue_count.saturating_add(1);
                match self.policy {
                    ContinueResumePolicy::Immediate => {
                        self.state = TransportRunState::Playing;
                        self.pending_continue_target = None;
                        self.record_event("continue_immediate");
                    }
                    ContinueResumePolicy::NextClockPulse => {
                        self.state = TransportRunState::ArmedForContinue;
                        self.pending_continue_target = Some(self.current_ticks);
                        self.record_event("continue_arm_clock");
                    }
                    ContinueResumePolicy::NextBarBoundary => {
                        let current_spp = self.current_spp();
                        let target_spp = if is_bar_aligned_spp(current_spp, self.time_signature) {
                            current_spp
                        } else {
                            next_bar_start_spp(current_spp, self.time_signature)?
                        };
                        let target_ticks = target_spp.to_ticks();
                        if target_ticks == self.current_ticks {
                            self.state = TransportRunState::Playing;
                            self.pending_continue_target = None;
                            self.record_event("continue_bar_ready");
                        } else {
                            self.state = TransportRunState::ArmedForContinue;
                            self.pending_continue_target = Some(target_ticks);
                            self.record_event("continue_arm_bar");
                        }
                    }
                }
                Ok(self.current_spp())
            }
            MidiTransportMessage::TimingClock => {
                self.total_clocks_received = self.total_clocks_received.saturating_add(1);
                if self.state == TransportRunState::ArmedForContinue {
                    if let Some(target) = self.pending_continue_target {
                        self.current_ticks = target;
                    }
                    self.clock_sub_step = 0;
                    self.pending_continue_target = None;
                    self.state = TransportRunState::Playing;
                    self.record_event("clock_resume");
                    return Ok(self.current_spp());
                }
                if self.state == TransportRunState::Playing {
                    let max_ticks = u64::from(MAX_SPP_VALUE) * TICKS_PER_SPP;
                    self.current_ticks = self
                        .current_ticks
                        .saturating_add(TICKS_PER_CLOCK)
                        .min(max_ticks);
                    self.clock_sub_step =
                        ((u64::from(self.clock_sub_step) + 1) % CLOCKS_PER_SPP) as u8;
                    self.record_event("clock");
                }
                Ok(self.current_spp())
            }
        }
    }

    pub fn handle_raw_message(&mut self, bytes: &[u8]) -> Result<SppPosition, SppSpecError> {
        let Some(&status) = bytes.first() else {
            return Err(SppSpecError::InvalidMessageLength {
                expected: 1,
                actual: 0,
            });
        };
        let msg = match status {
            STATUS_CLOCK => {
                if bytes.len() != 1 {
                    return Err(SppSpecError::InvalidMessageLength {
                        expected: 1,
                        actual: bytes.len(),
                    });
                }
                MidiTransportMessage::TimingClock
            }
            STATUS_START => {
                if bytes.len() != 1 {
                    return Err(SppSpecError::InvalidMessageLength {
                        expected: 1,
                        actual: bytes.len(),
                    });
                }
                MidiTransportMessage::Start
            }
            STATUS_CONTINUE => {
                if bytes.len() != 1 {
                    return Err(SppSpecError::InvalidMessageLength {
                        expected: 1,
                        actual: bytes.len(),
                    });
                }
                MidiTransportMessage::Continue
            }
            STATUS_STOP => {
                if bytes.len() != 1 {
                    return Err(SppSpecError::InvalidMessageLength {
                        expected: 1,
                        actual: bytes.len(),
                    });
                }
                MidiTransportMessage::Stop
            }
            STATUS_SPP => MidiTransportMessage::SongPosition(SppPosition::from_slice(bytes)?),
            other => return Err(SppSpecError::InvalidStatusByte { actual: other }),
        };
        self.handle_message(msg)
    }

    pub fn add_bookmark(
        &mut self,
        id: u64,
        label: String,
        position: SppPosition,
    ) -> Result<(), SppSpecError> {
        if label.trim().is_empty() {
            return Err(SppSpecError::EmptyBookmarkLabel);
        }
        if self.bookmarks.contains_key(&id) {
            return Err(SppSpecError::DuplicateBookmark { id });
        }
        if self.bookmarks.len() >= MAX_BOOKMARKS {
            return Err(SppSpecError::BookmarkLimitExceeded {
                limit: MAX_BOOKMARKS,
            });
        }
        self.bookmarks.insert(
            id,
            SppBookmark {
                id,
                label,
                position,
            },
        );
        Ok(())
    }

    pub fn jump_to_bookmark(&mut self, id: u64) -> Result<SppPosition, SppSpecError> {
        let Some(bookmark) = self.bookmarks.get(&id) else {
            return Err(SppSpecError::BookmarkNotFound { id });
        };
        let pos = bookmark.position;
        self.handle_message(MidiTransportMessage::SongPosition(pos))
    }

    pub fn remove_bookmark(&mut self, id: u64) -> Result<SppBookmark, SppSpecError> {
        self.bookmarks
            .remove(&id)
            .ok_or(SppSpecError::BookmarkNotFound { id })
    }

    pub fn list_bookmarks(&self) -> Vec<SppBookmark> {
        self.bookmarks.values().cloned().collect()
    }

    pub fn snapshot(&self) -> SppTransportSnapshot {
        let aligned_bar_spps: BTreeSet<u16> = self
            .bookmarks
            .values()
            .filter(|b| is_bar_aligned_spp(b.position, self.time_signature))
            .map(|b| b.position.raw())
            .collect();
        SppTransportSnapshot {
            state: self.state,
            current_ticks: self.current_ticks,
            current_spp: self.current_spp(),
            clock_sub_step: self.clock_sub_step,
            pending_continue_ticks: self.pending_continue_target,
            bar_beat: ticks_to_bar_beat(self.current_ticks, self.time_signature),
            total_clocks_received: self.total_clocks_received,
            continue_count: self.continue_count,
            spp_updates: self.spp_updates,
            bookmark_count: self.bookmarks.len(),
            aligned_bar_spps,
        }
    }
}

#[cfg(test)]
mod tests;
