use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DAW_PPQ: u64 = 960;
const MIDI_CLOCK_PPQN: u64 = 24;
const TICKS_PER_CLOCK_PULSE: u64 = 40;
const SPP_SIXTEENTH_PULSES: u64 = 6;
const TICKS_PER_SPP_UNIT: u64 = 240;

const STATUS_SONG_POSITION: u8 = 0xF2;
const STATUS_SONG_SELECT: u8 = 0xF3;
const STATUS_CLOCK: u8 = 0xF8;
const STATUS_START: u8 = 0xFA;
const STATUS_CONTINUE: u8 = 0xFB;
const STATUS_STOP: u8 = 0xFC;
const STATUS_ACTIVE_SENSING: u8 = 0xFE;
const STATUS_SYSTEM_RESET: u8 = 0xFF;

const MAX_SONG_NUMBER: u8 = 127;
const MAX_SPP_VALUE: u16 = 16_383;
const MAX_SONGS: usize = 128;
const MAX_AUDIT_RECORDS: usize = 1_024;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;

pub fn daw_ppq() -> u32 {
    DAW_PPQ as u32
}

pub fn midi_clock_ppqn() -> u32 {
    MIDI_CLOCK_PPQN as u32
}

pub fn ticks_per_clock_pulse() -> u64 {
    TICKS_PER_CLOCK_PULSE
}

pub fn spp_sixteenth_pulses() -> u64 {
    SPP_SIXTEENTH_PULSES
}

pub fn ticks_per_spp_unit() -> u64 {
    TICKS_PER_SPP_UNIT
}

pub fn max_song_number() -> u8 {
    MAX_SONG_NUMBER
}

pub fn max_spp_value() -> u16 {
    MAX_SPP_VALUE
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransportState {
    Stopped,
    Armed,
    Playing,
    Paused,
    WaitingBarAlign,
}

impl TransportState {
    pub fn as_zh(self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::Armed => "预备就绪",
            Self::Playing => "播放中",
            Self::Paused => "已暂停",
            Self::WaitingBarAlign => "等待小节边界对齐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContinueAlignMode {
    Immediate,
    NextBeat,
    NextBar,
    NearestBar,
    ExplicitOffsetTicks { offset_ticks: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartResetPolicy {
    ResetToZero,
    ResetToSelectedSongStart,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, TransportSpecError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn validate(self) -> Result<(), TransportSpecError> {
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || self.numerator > 32 || !valid_denom {
            return Err(TransportSpecError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn ticks_per_beat(self) -> u64 {
        (DAW_PPQ * 4) / u64::from(self.denominator)
    }

    pub fn ticks_per_bar(self) -> u64 {
        self.ticks_per_beat()
            .saturating_mul(u64::from(self.numerator))
    }

    pub fn pulses_per_bar(self) -> u64 {
        self.ticks_per_bar() / TICKS_PER_CLOCK_PULSE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarBeatTick {
    pub bar: u64,
    pub beat: u64,
    pub tick: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongEntry {
    pub song_number: u8,
    pub start_tick: u64,
    pub length_ticks: u64,
    pub time_signature: TimeSignature,
    pub default_bpm_milli: u32,
    pub label: String,
}

impl SongEntry {
    pub fn validate(&self) -> Result<(), TransportSpecError> {
        if self.song_number > MAX_SONG_NUMBER {
            return Err(TransportSpecError::InvalidSongNumber {
                value: self.song_number,
            });
        }
        if self.length_ticks == 0 {
            return Err(TransportSpecError::InvalidSongLength {
                song_number: self.song_number,
            });
        }
        self.time_signature.validate()?;
        if self.default_bpm_milli < MIN_BPM_MILLI || self.default_bpm_milli > MAX_BPM_MILLI {
            return Err(TransportSpecError::InvalidBpmMilli {
                bpm_milli: self.default_bpm_milli,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiTransportMessage {
    TimingClock,
    Start,
    Continue,
    Stop,
    SongSelect { song_number: u8 },
    SongPositionPointer { spp_14bit: u16 },
    ActiveSensing,
    SystemReset,
}

impl MidiTransportMessage {
    pub fn status_byte(self) -> u8 {
        match self {
            Self::SongPositionPointer { .. } => STATUS_SONG_POSITION,
            Self::SongSelect { .. } => STATUS_SONG_SELECT,
            Self::TimingClock => STATUS_CLOCK,
            Self::Start => STATUS_START,
            Self::Continue => STATUS_CONTINUE,
            Self::Stop => STATUS_STOP,
            Self::ActiveSensing => STATUS_ACTIVE_SENSING,
            Self::SystemReset => STATUS_SYSTEM_RESET,
        }
    }

    pub fn kind_zh(self) -> &'static str {
        match self {
            Self::TimingClock => "时钟脉冲",
            Self::Start => "开始",
            Self::Continue => "续播",
            Self::Stop => "停止",
            Self::SongSelect { .. } => "曲目选择",
            Self::SongPositionPointer { .. } => "乐曲位置指针",
            Self::ActiveSensing => "活动检测",
            Self::SystemReset => "系统复位",
        }
    }

    pub fn encode_bytes(self) -> Result<Vec<u8>, TransportSpecError> {
        match self {
            Self::TimingClock => Ok(vec![STATUS_CLOCK]),
            Self::Start => Ok(vec![STATUS_START]),
            Self::Continue => Ok(vec![STATUS_CONTINUE]),
            Self::Stop => Ok(vec![STATUS_STOP]),
            Self::ActiveSensing => Ok(vec![STATUS_ACTIVE_SENSING]),
            Self::SystemReset => Ok(vec![STATUS_SYSTEM_RESET]),
            Self::SongSelect { song_number } => {
                if song_number > MAX_SONG_NUMBER {
                    return Err(TransportSpecError::InvalidSongNumber { value: song_number });
                }
                Ok(vec![STATUS_SONG_SELECT, song_number])
            }
            Self::SongPositionPointer { spp_14bit } => {
                if spp_14bit > MAX_SPP_VALUE {
                    return Err(TransportSpecError::InvalidSongPositionPointer {
                        value: spp_14bit,
                    });
                }
                let lsb = (spp_14bit & 0x7F) as u8;
                let msb = ((spp_14bit >> 7) & 0x7F) as u8;
                Ok(vec![STATUS_SONG_POSITION, lsb, msb])
            }
        }
    }

    pub fn decode_bytes(bytes: &[u8]) -> Result<Self, TransportSpecError> {
        let Some(&status) = bytes.first() else {
            return Err(TransportSpecError::IncompleteMessage {
                status: 0,
                expected: 1,
                actual: 0,
            });
        };
        match status {
            STATUS_CLOCK => Ok(Self::TimingClock),
            STATUS_START => Ok(Self::Start),
            STATUS_CONTINUE => Ok(Self::Continue),
            STATUS_STOP => Ok(Self::Stop),
            STATUS_ACTIVE_SENSING => Ok(Self::ActiveSensing),
            STATUS_SYSTEM_RESET => Ok(Self::SystemReset),
            STATUS_SONG_SELECT => {
                if bytes.len() < 2 {
                    return Err(TransportSpecError::IncompleteMessage {
                        status,
                        expected: 2,
                        actual: bytes.len(),
                    });
                }
                let song_number = bytes[1];
                if song_number > MAX_SONG_NUMBER {
                    return Err(TransportSpecError::InvalidDataByte {
                        status,
                        byte: song_number,
                    });
                }
                Ok(Self::SongSelect { song_number })
            }
            STATUS_SONG_POSITION => {
                if bytes.len() < 3 {
                    return Err(TransportSpecError::IncompleteMessage {
                        status,
                        expected: 3,
                        actual: bytes.len(),
                    });
                }
                let lsb = bytes[1];
                let msb = bytes[2];
                if lsb > MAX_SONG_NUMBER {
                    return Err(TransportSpecError::InvalidDataByte { status, byte: lsb });
                }
                if msb > MAX_SONG_NUMBER {
                    return Err(TransportSpecError::InvalidDataByte { status, byte: msb });
                }
                let spp_14bit = u16::from(lsb) | (u16::from(msb) << 7);
                Ok(Self::SongPositionPointer { spp_14bit })
            }
            _ => Err(TransportSpecError::InvalidStatusByte { status }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportConfig {
    pub start_reset_policy: StartResetPolicy,
    pub continue_align_mode: ContinueAlignMode,
    pub require_stopped_for_song_select: bool,
    pub ignore_duplicate_start_while_playing: bool,
    pub ignore_continue_while_playing: bool,
    pub allow_continue_from_stopped: bool,
    pub allow_implicit_song_select_fallback: bool,
    pub default_time_signature: TimeSignature,
}

impl Default for TransportConfig {
    fn default() -> Self {
        Self {
            start_reset_policy: StartResetPolicy::ResetToSelectedSongStart,
            continue_align_mode: ContinueAlignMode::NextBar,
            require_stopped_for_song_select: true,
            ignore_duplicate_start_while_playing: false,
            ignore_continue_while_playing: true,
            allow_continue_from_stopped: true,
            allow_implicit_song_select_fallback: false,
            default_time_signature: TimeSignature::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportTransition {
    pub previous_state: TransportState,
    pub next_state: TransportState,
    pub previous_tick: u64,
    pub next_tick: u64,
    pub target_align_tick: Option<u64>,
    pub active_song_number: u8,
    pub emitted_clock_pulse: bool,
    pub reset_applied: bool,
    pub deferred_bar_align: bool,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportAuditRecord {
    pub seq: u64,
    pub message_kind: String,
    pub from_state: TransportState,
    pub to_state: TransportState,
    pub tick_before: u64,
    pub tick_after: u64,
    pub song_number: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportSpecError {
    InvalidSongNumber {
        value: u8,
    },
    SongNotFound {
        song_number: u8,
    },
    SongAlreadyExists {
        song_number: u8,
    },
    SongCatalogFull {
        limit: usize,
    },
    SongSelectWhilePlaying {
        current_state: String,
    },
    InvalidSongPositionPointer {
        value: u16,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidBpmMilli {
        bpm_milli: u32,
    },
    InvalidSongLength {
        song_number: u8,
    },
    InvalidStatusByte {
        status: u8,
    },
    IncompleteMessage {
        status: u8,
        expected: usize,
        actual: usize,
    },
    InvalidDataByte {
        status: u8,
        byte: u8,
    },
    InvalidContinueState {
        current_state: String,
    },
    InvalidClockAdvance {
        delta_pulses: u64,
    },
    TickOverflow,
    BarAlignNotPending,
}

impl fmt::Display for TransportSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSongNumber { value } => {
                write!(f, "曲目编号超出范围：{}（合法范围 0..=127）", value)
            }
            Self::SongNotFound { song_number } => {
                write!(f, "未找到已注册的曲目编号：{}", song_number)
            }
            Self::SongAlreadyExists { song_number } => {
                write!(f, "曲目编号已存在，禁止重复注册：{}", song_number)
            }
            Self::SongCatalogFull { limit } => {
                write!(f, "曲目目录已达上限：{} 首", limit)
            }
            Self::SongSelectWhilePlaying { current_state } => {
                write!(f, "当前状态为「{}」，不允许切换曲目", current_state)
            }
            Self::InvalidSongPositionPointer { value } => {
                write!(
                    f,
                    "乐曲位置指针超出 14 位范围：{}（合法范围 0..=16383）",
                    value
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "非法拍号：{}/{}", numerator, denominator)
            }
            Self::InvalidBpmMilli { bpm_milli } => {
                write!(f, "非法速度毫值：{}（合法范围 20000..=400000）", bpm_milli)
            }
            Self::InvalidSongLength { song_number } => {
                write!(f, "曲目 {} 长度必须大于 0 ticks", song_number)
            }
            Self::InvalidStatusByte { status } => {
                write!(f, "不支持的 MIDI 实时或系统公共状态字节：0x{:02X}", status)
            }
            Self::IncompleteMessage {
                status,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "MIDI 消息 0x{:02X} 长度不足：期望 {} 字节，实际 {} 字节",
                    status, expected, actual
                )
            }
            Self::InvalidDataByte { status, byte } => {
                write!(f, "MIDI 消息 0x{:02X} 数据字节非法：0x{:02X}", status, byte)
            }
            Self::InvalidContinueState { current_state } => {
                write!(f, "当前状态为「{}」，不允许执行续播", current_state)
            }
            Self::InvalidClockAdvance { delta_pulses } => {
                write!(f, "非法时钟推进脉冲数：{}", delta_pulses)
            }
            Self::TickOverflow => write!(f, "时间轴 tick 发生整数溢出"),
            Self::BarAlignNotPending => write!(f, "当前不存在待提交的小节边界对齐目标"),
        }
    }
}

impl Error for TransportSpecError {}

pub fn spp_to_ticks(spp_14bit: u16) -> Result<u64, TransportSpecError> {
    if spp_14bit > MAX_SPP_VALUE {
        return Err(TransportSpecError::InvalidSongPositionPointer { value: spp_14bit });
    }
    u64::from(spp_14bit)
        .checked_mul(TICKS_PER_SPP_UNIT)
        .ok_or(TransportSpecError::TickOverflow)
}

pub fn ticks_to_spp(ticks: u64) -> Result<u16, TransportSpecError> {
    let spp = ticks / TICKS_PER_SPP_UNIT;
    if spp > u64::from(MAX_SPP_VALUE) {
        return Err(TransportSpecError::InvalidSongPositionPointer {
            value: MAX_SPP_VALUE.saturating_add(1),
        });
    }
    Ok(spp as u16)
}

pub fn tick_to_bar_beat_tick(tick: u64, song_start: u64, sig: TimeSignature) -> BarBeatTick {
    let rel = tick.saturating_sub(song_start);
    let ticks_per_beat = sig.ticks_per_beat().max(1);
    let ticks_per_bar = sig.ticks_per_bar().max(ticks_per_beat);
    let bar = (rel / ticks_per_bar) + 1;
    let in_bar = rel % ticks_per_bar;
    let beat = (in_bar / ticks_per_beat) + 1;
    let sub_tick = in_bar % ticks_per_beat;
    BarBeatTick {
        bar,
        beat,
        tick: sub_tick,
    }
}

pub fn align_tick_to_next_bar(
    tick: u64,
    song_start: u64,
    sig: TimeSignature,
) -> Result<u64, TransportSpecError> {
    sig.validate()?;
    let bar_ticks = sig.ticks_per_bar();
    if tick <= song_start {
        return Ok(song_start);
    }
    let rel = tick - song_start;
    let rem = rel % bar_ticks;
    if rem == 0 {
        return Ok(tick);
    }
    let delta = bar_ticks - rem;
    tick.checked_add(delta)
        .ok_or(TransportSpecError::TickOverflow)
}

pub fn align_tick_to_next_beat(
    tick: u64,
    song_start: u64,
    sig: TimeSignature,
) -> Result<u64, TransportSpecError> {
    sig.validate()?;
    let beat_ticks = sig.ticks_per_beat();
    if tick <= song_start {
        return Ok(song_start);
    }
    let rel = tick - song_start;
    let rem = rel % beat_ticks;
    if rem == 0 {
        return Ok(tick);
    }
    let delta = beat_ticks - rem;
    tick.checked_add(delta)
        .ok_or(TransportSpecError::TickOverflow)
}

pub fn align_tick_to_nearest_bar(
    tick: u64,
    song_start: u64,
    sig: TimeSignature,
) -> Result<u64, TransportSpecError> {
    sig.validate()?;
    let bar_ticks = sig.ticks_per_bar();
    if tick <= song_start {
        return Ok(song_start);
    }
    let rel = tick - song_start;
    let rem = rel % bar_ticks;
    if rem == 0 {
        return Ok(tick);
    }
    let half = bar_ticks / 2;
    if rem >= half {
        tick.checked_add(bar_ticks - rem)
            .ok_or(TransportSpecError::TickOverflow)
    } else {
        Ok(tick - rem)
    }
}

pub fn estimate_wait_pulses(current_tick: u64, target_tick: u64) -> u64 {
    if target_tick <= current_tick {
        return 0;
    }
    let delta = target_tick - current_tick;
    let pulses = delta / TICKS_PER_CLOCK_PULSE;
    if delta % TICKS_PER_CLOCK_PULSE == 0 {
        pulses
    } else {
        pulses.saturating_add(1)
    }
}

pub fn spec_metadata_summary() -> BTreeMap<&'static str, String> {
    let mut map = BTreeMap::new();
    map.insert("wave", "MIDIGROOVE-W210".to_string());
    map.insert("issue", "#1701".to_string());
    map.insert("daw_ppq", DAW_PPQ.to_string());
    map.insert("midi_clock_ppqn", MIDI_CLOCK_PPQN.to_string());
    map.insert("ticks_per_clock_pulse", TICKS_PER_CLOCK_PULSE.to_string());
    map.insert("ticks_per_spp_unit", TICKS_PER_SPP_UNIT.to_string());
    map.insert("locale", "zh-CN".to_string());
    map
}

#[derive(Debug, Clone)]
pub struct MidiTransportStateMachine {
    config: TransportConfig,
    songs: BTreeMap<u8, SongEntry>,
    selected_history: BTreeSet<u8>,
    state: TransportState,
    current_tick: u64,
    pending_align_tick: Option<u64>,
    active_song_number: u8,
    clock_pulse_count: u64,
    next_audit_seq: u64,
    audit_log: Vec<TransportAuditRecord>,
    active_sensing_count: u64,
    system_reset_count: u64,
}

impl MidiTransportStateMachine {
    pub fn new(config: TransportConfig) -> Result<Self, TransportSpecError> {
        config.default_time_signature.validate()?;
        Ok(Self {
            config,
            songs: BTreeMap::new(),
            selected_history: BTreeSet::new(),
            state: TransportState::Stopped,
            current_tick: 0,
            pending_align_tick: None,
            active_song_number: 0,
            clock_pulse_count: 0,
            next_audit_seq: 1,
            audit_log: Vec::new(),
            active_sensing_count: 0,
            system_reset_count: 0,
        })
    }

    pub fn config(&self) -> TransportConfig {
        self.config
    }

    pub fn register_song(&mut self, entry: SongEntry) -> Result<(), TransportSpecError> {
        entry.validate()?;
        if self.songs.len() >= MAX_SONGS && !self.songs.contains_key(&entry.song_number) {
            return Err(TransportSpecError::SongCatalogFull { limit: MAX_SONGS });
        }
        if self.songs.contains_key(&entry.song_number) {
            return Err(TransportSpecError::SongAlreadyExists {
                song_number: entry.song_number,
            });
        }
        self.songs.insert(entry.song_number, entry);
        Ok(())
    }

    pub fn registered_songs(&self) -> &BTreeMap<u8, SongEntry> {
        &self.songs
    }

    pub fn selected_history(&self) -> &BTreeSet<u8> {
        &self.selected_history
    }

    pub fn state(&self) -> TransportState {
        self.state
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn pending_align_tick(&self) -> Option<u64> {
        self.pending_align_tick
    }

    pub fn active_song_number(&self) -> u8 {
        self.active_song_number
    }

    pub fn clock_pulse_count(&self) -> u64 {
        self.clock_pulse_count
    }

    pub fn active_sensing_count(&self) -> u64 {
        self.active_sensing_count
    }

    pub fn system_reset_count(&self) -> u64 {
        self.system_reset_count
    }

    pub fn audit_log(&self) -> &[TransportAuditRecord] {
        &self.audit_log
    }

    pub fn clear_audit_log(&mut self) {
        self.audit_log.clear();
    }

    pub fn active_song_start_tick(&self) -> u64 {
        self.songs
            .get(&self.active_song_number)
            .map(|song| song.start_tick)
            .unwrap_or(0)
    }

    pub fn active_time_signature(&self) -> TimeSignature {
        self.songs
            .get(&self.active_song_number)
            .map(|song| song.time_signature)
            .unwrap_or(self.config.default_time_signature)
    }

    pub fn current_bar_beat_tick(&self) -> BarBeatTick {
        tick_to_bar_beat_tick(
            self.current_tick,
            self.active_song_start_tick(),
            self.active_time_signature(),
        )
    }

    pub fn current_spp_14bit(&self) -> Result<u16, TransportSpecError> {
        ticks_to_spp(self.current_tick)
    }

    pub fn compute_continue_target_tick(
        &self,
        current_tick: u64,
        song_start: u64,
        sig: TimeSignature,
    ) -> Result<u64, TransportSpecError> {
        match self.config.continue_align_mode {
            ContinueAlignMode::Immediate => Ok(current_tick),
            ContinueAlignMode::NextBeat => align_tick_to_next_beat(current_tick, song_start, sig),
            ContinueAlignMode::NextBar => align_tick_to_next_bar(current_tick, song_start, sig),
            ContinueAlignMode::NearestBar => {
                align_tick_to_nearest_bar(current_tick, song_start, sig)
            }
            ContinueAlignMode::ExplicitOffsetTicks { offset_ticks } => current_tick
                .checked_add(offset_ticks)
                .ok_or(TransportSpecError::TickOverflow),
        }
    }

    pub fn handle_message(
        &mut self,
        msg: MidiTransportMessage,
    ) -> Result<TransportTransition, TransportSpecError> {
        let prev_state = self.state;
        let prev_tick = self.current_tick;
        let mut emitted_clock_pulse = false;
        let mut reset_applied = false;
        let mut deferred_bar_align = false;
        let summary: String;

        match msg {
            MidiTransportMessage::Start => {
                if prev_state == TransportState::Playing
                    && self.config.ignore_duplicate_start_while_playing
                {
                    summary = "播放中忽略重复开始指令".to_string();
                } else {
                    let target_tick = match self.config.start_reset_policy {
                        StartResetPolicy::ResetToZero => 0,
                        StartResetPolicy::ResetToSelectedSongStart => self.active_song_start_tick(),
                    };
                    self.current_tick = target_tick;
                    self.clock_pulse_count = 0;
                    self.pending_align_tick = None;
                    self.state = TransportState::Playing;
                    reset_applied = true;
                    summary = format!("收到开始指令，已复位至 {} ticks 并进入播放中", target_tick);
                }
            }
            MidiTransportMessage::Continue => {
                if prev_state == TransportState::Playing
                    && self.config.ignore_continue_while_playing
                {
                    summary = "播放中忽略重复续播指令".to_string();
                } else if prev_state == TransportState::Stopped
                    && !self.config.allow_continue_from_stopped
                {
                    return Err(TransportSpecError::InvalidContinueState {
                        current_state: prev_state.as_zh().to_string(),
                    });
                } else {
                    let song_start = self.active_song_start_tick();
                    let sig = self.active_time_signature();
                    let target =
                        self.compute_continue_target_tick(self.current_tick, song_start, sig)?;
                    if target > self.current_tick
                        && matches!(
                            self.config.continue_align_mode,
                            ContinueAlignMode::NextBar
                                | ContinueAlignMode::NextBeat
                                | ContinueAlignMode::NearestBar
                                | ContinueAlignMode::ExplicitOffsetTicks { .. }
                        )
                    {
                        self.pending_align_tick = Some(target);
                        self.state = TransportState::WaitingBarAlign;
                        deferred_bar_align = true;
                        summary = format!(
                            "收到续播指令，当前 {} ticks，等待对齐至 {} ticks",
                            self.current_tick, target
                        );
                    } else {
                        self.current_tick = target;
                        self.pending_align_tick = None;
                        self.state = TransportState::Playing;
                        summary = format!("收到续播指令，已于 {} ticks 立即恢复播放", target);
                    }
                }
            }
            MidiTransportMessage::Stop => {
                self.pending_align_tick = None;
                self.state = match prev_state {
                    TransportState::Playing | TransportState::WaitingBarAlign => {
                        TransportState::Paused
                    }
                    TransportState::Paused => TransportState::Stopped,
                    TransportState::Armed | TransportState::Stopped => TransportState::Stopped,
                };
                summary = format!(
                    "收到停止指令，状态由「{}」切换至「{}」，位置保持 {} ticks",
                    prev_state.as_zh(),
                    self.state.as_zh(),
                    self.current_tick
                );
            }
            MidiTransportMessage::SongSelect { song_number } => {
                if song_number > MAX_SONG_NUMBER {
                    return Err(TransportSpecError::InvalidSongNumber { value: song_number });
                }
                if self.config.require_stopped_for_song_select
                    && matches!(
                        prev_state,
                        TransportState::Playing | TransportState::WaitingBarAlign
                    )
                {
                    return Err(TransportSpecError::SongSelectWhilePlaying {
                        current_state: prev_state.as_zh().to_string(),
                    });
                }
                let start_tick = if let Some(song) = self.songs.get(&song_number) {
                    song.start_tick
                } else if self.config.allow_implicit_song_select_fallback {
                    0
                } else {
                    return Err(TransportSpecError::SongNotFound { song_number });
                };
                self.active_song_number = song_number;
                self.selected_history.insert(song_number);
                self.current_tick = start_tick;
                self.clock_pulse_count = 0;
                self.pending_align_tick = None;
                self.state = TransportState::Armed;
                reset_applied = true;
                summary = format!(
                    "已选择曲目 {}，位置复位至 {} ticks 并进入预备就绪",
                    song_number, start_tick
                );
            }
            MidiTransportMessage::SongPositionPointer { spp_14bit } => {
                let target_tick = spp_to_ticks(spp_14bit)?;
                self.current_tick = target_tick;
                self.pending_align_tick = None;
                if matches!(prev_state, TransportState::Stopped | TransportState::Armed) {
                    self.state = TransportState::Paused;
                }
                summary = format!(
                    "收到乐曲位置指针 {}，已定位至 {} ticks",
                    spp_14bit, target_tick
                );
            }
            MidiTransportMessage::TimingClock => {
                emitted_clock_pulse = true;
                match prev_state {
                    TransportState::Playing => {
                        self.current_tick = self
                            .current_tick
                            .checked_add(TICKS_PER_CLOCK_PULSE)
                            .ok_or(TransportSpecError::TickOverflow)?;
                        self.clock_pulse_count = self
                            .clock_pulse_count
                            .checked_add(1)
                            .ok_or(TransportSpecError::TickOverflow)?;
                        summary = format!("收到时钟脉冲，推进至 {} ticks", self.current_tick);
                    }
                    TransportState::WaitingBarAlign => {
                        self.current_tick = self
                            .current_tick
                            .checked_add(TICKS_PER_CLOCK_PULSE)
                            .ok_or(TransportSpecError::TickOverflow)?;
                        self.clock_pulse_count = self
                            .clock_pulse_count
                            .checked_add(1)
                            .ok_or(TransportSpecError::TickOverflow)?;
                        if let Some(target) = self.pending_align_tick {
                            if self.current_tick >= target {
                                self.pending_align_tick = None;
                                self.state = TransportState::Playing;
                                summary = format!(
                                    "已抵达对齐边界 {} ticks，自动切换至播放中",
                                    self.current_tick
                                );
                            } else {
                                deferred_bar_align = true;
                                summary = format!(
                                    "等待对齐中，当前 {} ticks，目标 {} ticks",
                                    self.current_tick, target
                                );
                            }
                        } else {
                            self.state = TransportState::Playing;
                            summary = "对齐目标已清空，恢复播放中".to_string();
                        }
                    }
                    _ => {
                        summary = format!(
                            "当前状态「{}」下收到时钟脉冲，保持位置不变",
                            prev_state.as_zh()
                        );
                    }
                }
            }
            MidiTransportMessage::ActiveSensing => {
                self.active_sensing_count = self.active_sensing_count.saturating_add(1);
                summary = "收到活动检测心跳".to_string();
            }
            MidiTransportMessage::SystemReset => {
                self.system_reset_count = self.system_reset_count.saturating_add(1);
                self.state = TransportState::Stopped;
                self.current_tick = 0;
                self.clock_pulse_count = 0;
                self.pending_align_tick = None;
                self.active_song_number = 0;
                reset_applied = true;
                summary = "收到系统复位指令，已回到已停止并清零位置".to_string();
            }
        }

        self.push_audit(
            msg.kind_zh(),
            prev_state,
            self.state,
            prev_tick,
            self.current_tick,
        );

        Ok(TransportTransition {
            previous_state: prev_state,
            next_state: self.state,
            previous_tick: prev_tick,
            next_tick: self.current_tick,
            target_align_tick: self.pending_align_tick,
            active_song_number: self.active_song_number,
            emitted_clock_pulse,
            reset_applied,
            deferred_bar_align,
            summary,
        })
    }

    pub fn advance_clock_pulses(
        &mut self,
        pulses: u64,
    ) -> Result<TransportTransition, TransportSpecError> {
        if pulses == 0 {
            return Err(TransportSpecError::InvalidClockAdvance { delta_pulses: 0 });
        }
        let prev_state = self.state;
        let prev_tick = self.current_tick;
        let mut last = TransportTransition {
            previous_state: prev_state,
            next_state: prev_state,
            previous_tick: prev_tick,
            next_tick: prev_tick,
            target_align_tick: self.pending_align_tick,
            active_song_number: self.active_song_number,
            emitted_clock_pulse: true,
            reset_applied: false,
            deferred_bar_align: self.state == TransportState::WaitingBarAlign,
            summary: String::new(),
        };
        for _ in 0..pulses {
            last = self.handle_message(MidiTransportMessage::TimingClock)?;
        }
        last.previous_state = prev_state;
        last.previous_tick = prev_tick;
        Ok(last)
    }

    pub fn force_align_commit(&mut self) -> Result<TransportTransition, TransportSpecError> {
        let Some(target) = self.pending_align_tick else {
            return Err(TransportSpecError::BarAlignNotPending);
        };
        let prev_state = self.state;
        let prev_tick = self.current_tick;
        self.current_tick = target;
        self.pending_align_tick = None;
        self.state = TransportState::Playing;
        let summary = format!("已强制提交对齐至 {} ticks 并开始播放", target);
        self.push_audit(
            "强制对齐提交",
            prev_state,
            self.state,
            prev_tick,
            self.current_tick,
        );
        Ok(TransportTransition {
            previous_state: prev_state,
            next_state: self.state,
            previous_tick: prev_tick,
            next_tick: self.current_tick,
            target_align_tick: None,
            active_song_number: self.active_song_number,
            emitted_clock_pulse: false,
            reset_applied: false,
            deferred_bar_align: false,
            summary,
        })
    }

    pub fn verify_invariants(&self) -> Result<(), TransportSpecError> {
        if self.active_song_number > MAX_SONG_NUMBER {
            return Err(TransportSpecError::InvalidSongNumber {
                value: self.active_song_number,
            });
        }
        self.config.default_time_signature.validate()?;
        for song in self.songs.values() {
            song.validate()?;
        }
        if self.state == TransportState::WaitingBarAlign && self.pending_align_tick.is_none() {
            return Err(TransportSpecError::BarAlignNotPending);
        }
        Ok(())
    }

    fn push_audit(
        &mut self,
        message_kind: &str,
        from_state: TransportState,
        to_state: TransportState,
        tick_before: u64,
        tick_after: u64,
    ) {
        if self.audit_log.len() >= MAX_AUDIT_RECORDS {
            self.audit_log.remove(0);
        }
        self.audit_log.push(TransportAuditRecord {
            seq: self.next_audit_seq,
            message_kind: message_kind.to_string(),
            from_state,
            to_state,
            tick_before,
            tick_after,
            song_number: self.active_song_number,
        });
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
    }
}

#[cfg(test)]
mod tests;
