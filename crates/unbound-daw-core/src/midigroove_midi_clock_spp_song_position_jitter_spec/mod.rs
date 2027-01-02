use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const MIDI_CLOCK_PPQN: u32 = 24;
const MIDI_CLOCKS_PER_SPP: u32 = 6;
const SPP_MAX_VALUE: u16 = 16_383;
const SONG_SELECT_MAX_VALUE: u8 = 127;
const DATA_BYTE_MASK: u8 = 0x7F;
const STATUS_SONG_POSITION: u8 = 0xF2;
const STATUS_SONG_SELECT: u8 = 0xF3;
const STATUS_TIMING_CLOCK: u8 = 0xF8;
const STATUS_START: u8 = 0xFA;
const STATUS_CONTINUE: u8 = 0xFB;
const STATUS_STOP: u8 = 0xFC;
const STATUS_ACTIVE_SENSING: u8 = 0xFE;
const STATUS_SYSTEM_RESET: u8 = 0xFF;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const DEFAULT_BPM: f64 = 120.0;
const MICROS_PER_SECOND: f64 = 1_000_000.0;
const MICROS_PER_MINUTE: f64 = 60_000_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_JITTER_WINDOW: usize = 256;
const MAX_HISTORY_RECORDS: usize = 512;
const MAX_SOURCE_PROFILES: usize = 64;
const MAX_COMPENSATION_US: i64 = 500_000;
const MAX_DRIFT_PPM: f64 = 5_000.0;
const SNAPSHOT_SCHEMA_VERSION: u16 = 1;
const MAX_SUB_PPQN: u32 = 3_840;
const MAX_BLOCK_FRAMES: u32 = 16_384;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClockSpecError {
    InvalidTempoBpm {
        value_milli: i64,
    },
    InvalidSampleRate {
        value_hz: i64,
    },
    InvalidSppValue {
        value: u16,
    },
    InvalidSongSelect {
        value: u8,
    },
    InvalidDataByte {
        value: u8,
    },
    InvalidStatusByte {
        value: u8,
    },
    IncompleteMessage {
        required_len: usize,
        actual: usize,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidPllGain {
        field: &'static str,
        value_milli: i64,
    },
    InvalidJitterThreshold {
        value_us: i64,
    },
    InvalidDropoutTimeout {
        value_ms: u64,
    },
    InvalidWindowSize {
        size: usize,
    },
    InvalidTimestampOrder {
        previous_us: u64,
        current_us: u64,
    },
    InvalidCompensationOffset {
        offset_us: i64,
    },
    InvalidSourceId {
        id: u32,
    },
    SourceNotFound {
        id: u32,
    },
    DuplicateSourceId {
        id: u32,
    },
    CapacityExceeded {
        limit: usize,
    },
    BufferEmpty,
    NonFiniteNumber {
        field: &'static str,
    },
    DivisionByZero {
        field: &'static str,
    },
    InvalidTargetPpqn {
        ppqn: u32,
    },
    InvalidBlockFrames {
        frames: u32,
    },
    InvalidSnapshotVersion {
        version: u16,
    },
    InvalidDriftLimit {
        limit_ppm: i64,
    },
    InvalidLockCriteria,
    StateTransitionRejected {
        from: &'static str,
        to: &'static str,
    },
    InvalidBarBeatPosition {
        bar: u32,
        beat: u8,
        tick: u8,
    },
    InvalidFreewheelBeats {
        beats: u32,
    },
    InvalidPriorityValue {
        priority: u16,
    },
}

impl fmt::Display for ClockSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTempoBpm { value_milli } => {
                write!(f, "无效的 BPM 速度（千分位）：{value_milli}")
            }
            Self::InvalidSampleRate { value_hz } => write!(f, "无效的采样率：{value_hz} Hz"),
            Self::InvalidSppValue { value } => write!(f, "SPP 超出 14 位范围：{value}"),
            Self::InvalidSongSelect { value } => write!(f, "歌曲选择编号无效：{value}"),
            Self::InvalidDataByte { value } => write!(f, "MIDI 数据字节无效：0x{value:02X}"),
            Self::InvalidStatusByte { value } => write!(f, "不支持的状态字节：0x{value:02X}"),
            Self::IncompleteMessage {
                required_len,
                actual,
            } => write!(f, "消息长度不足：需要 {required_len}，实际 {actual}"),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "无效的拍号：{numerator}/{denominator}"),
            Self::InvalidPllGain { field, value_milli } => {
                write!(f, "PLL 参数 {field} 无效：{value_milli}")
            }
            Self::InvalidJitterThreshold { value_us } => write!(f, "抖动阈值无效：{value_us} 微秒"),
            Self::InvalidDropoutTimeout { value_ms } => write!(f, "丢包超时无效：{value_ms} 毫秒"),
            Self::InvalidWindowSize { size } => write!(f, "统计窗口大小无效：{size}"),
            Self::InvalidTimestampOrder {
                previous_us,
                current_us,
            } => write!(f, "时间戳逆序：{previous_us} -> {current_us}"),
            Self::InvalidCompensationOffset { offset_us } => {
                write!(f, "补偿偏移超限：{offset_us} 微秒")
            }
            Self::InvalidSourceId { id } => write!(f, "时钟源编号无效：{id}"),
            Self::SourceNotFound { id } => write!(f, "未找到时钟源：{id}"),
            Self::DuplicateSourceId { id } => write!(f, "时钟源重复：{id}"),
            Self::CapacityExceeded { limit } => write!(f, "超出上限：{limit}"),
            Self::BufferEmpty => write!(f, "统计缓冲区为空"),
            Self::NonFiniteNumber { field } => write!(f, "字段 {field} 非有限数"),
            Self::DivisionByZero { field } => write!(f, "字段 {field} 除零错误"),
            Self::InvalidTargetPpqn { ppqn } => write!(f, "目标倍频 PPQN 无效：{ppqn}"),
            Self::InvalidBlockFrames { frames } => write!(f, "音频块帧数无效：{frames}"),
            Self::InvalidSnapshotVersion { version } => write!(f, "不支持的快照版本：{version}"),
            Self::InvalidDriftLimit { limit_ppm } => write!(f, "漂移上限无效：{limit_ppm} PPM"),
            Self::InvalidLockCriteria => write!(f, "锁相判定门限无效"),
            Self::StateTransitionRejected { from, to } => write!(f, "拒绝状态转换：{from} -> {to}"),
            Self::InvalidBarBeatPosition { bar, beat, tick } => {
                write!(f, "无效小节位置：{bar}.{beat}.{tick}")
            }
            Self::InvalidFreewheelBeats { beats } => write!(f, "自由滑行拍数无效：{beats}"),
            Self::InvalidPriorityValue { priority } => write!(f, "时钟源优先级无效：{priority}"),
        }
    }
}

impl Error for ClockSpecError {}

fn ensure_finite(value: f64, field: &'static str) -> Result<f64, ClockSpecError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ClockSpecError::NonFiniteNumber { field })
    }
}

fn validate_bpm(bpm: f64) -> Result<f64, ClockSpecError> {
    let checked = ensure_finite(bpm, "bpm")?;
    if !(MIN_BPM..=MAX_BPM).contains(&checked) {
        return Err(ClockSpecError::InvalidTempoBpm {
            value_milli: (checked * 1000.0).round() as i64,
        });
    }
    Ok(checked)
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<f64, ClockSpecError> {
    let checked = ensure_finite(sample_rate_hz, "sample_rate_hz")?;
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&checked) {
        return Err(ClockSpecError::InvalidSampleRate {
            value_hz: checked.round() as i64,
        });
    }
    Ok(checked)
}

pub fn bpm_to_clock_interval_us(bpm: f64) -> Result<f64, ClockSpecError> {
    let valid = validate_bpm(bpm)?;
    let denominator = valid * f64::from(MIDI_CLOCK_PPQN);
    if denominator <= 0.0 {
        return Err(ClockSpecError::DivisionByZero {
            field: "clock_interval_us",
        });
    }
    Ok(MICROS_PER_MINUTE / denominator)
}

pub fn clock_interval_us_to_bpm(interval_us: f64) -> Result<f64, ClockSpecError> {
    let checked = ensure_finite(interval_us, "interval_us")?;
    if checked <= 0.0 {
        return Err(ClockSpecError::DivisionByZero {
            field: "bpm_from_interval",
        });
    }
    ensure_finite(
        MICROS_PER_MINUTE / (checked * f64::from(MIDI_CLOCK_PPQN)),
        "bpm_from_interval",
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiClockMessage {
    TimingClock,
    SongPositionPointer { beats_16th: u16 },
    SongSelect { song_number: u8 },
    Start,
    Continue,
    Stop,
    ActiveSensing,
    SystemReset,
}

impl MidiClockMessage {
    pub fn status_byte(self) -> u8 {
        match self {
            Self::TimingClock => STATUS_TIMING_CLOCK,
            Self::SongPositionPointer { .. } => STATUS_SONG_POSITION,
            Self::SongSelect { .. } => STATUS_SONG_SELECT,
            Self::Start => STATUS_START,
            Self::Continue => STATUS_CONTINUE,
            Self::Stop => STATUS_STOP,
            Self::ActiveSensing => STATUS_ACTIVE_SENSING,
            Self::SystemReset => STATUS_SYSTEM_RESET,
        }
    }

    pub fn is_realtime(self) -> bool {
        self.status_byte() >= STATUS_TIMING_CLOCK
    }

    pub fn encoded_len(self) -> usize {
        match self {
            Self::SongPositionPointer { .. } => 3,
            Self::SongSelect { .. } => 2,
            _ => 1,
        }
    }

    pub fn encode_bytes(self) -> Result<Vec<u8>, ClockSpecError> {
        match self {
            Self::SongPositionPointer { beats_16th } if beats_16th > SPP_MAX_VALUE => {
                Err(ClockSpecError::InvalidSppValue { value: beats_16th })
            }
            Self::SongPositionPointer { beats_16th } => Ok(vec![
                STATUS_SONG_POSITION,
                (beats_16th & u16::from(DATA_BYTE_MASK)) as u8,
                ((beats_16th >> 7) & u16::from(DATA_BYTE_MASK)) as u8,
            ]),
            Self::SongSelect { song_number } if song_number > SONG_SELECT_MAX_VALUE => {
                Err(ClockSpecError::InvalidSongSelect { value: song_number })
            }
            Self::SongSelect { song_number } => Ok(vec![STATUS_SONG_SELECT, song_number]),
            other => Ok(vec![other.status_byte()]),
        }
    }

    pub fn decode_bytes(bytes: &[u8]) -> Result<Self, ClockSpecError> {
        let Some(&status) = bytes.first() else {
            return Err(ClockSpecError::IncompleteMessage {
                required_len: 1,
                actual: 0,
            });
        };
        match status {
            STATUS_TIMING_CLOCK => Ok(Self::TimingClock),
            STATUS_START => Ok(Self::Start),
            STATUS_CONTINUE => Ok(Self::Continue),
            STATUS_STOP => Ok(Self::Stop),
            STATUS_ACTIVE_SENSING => Ok(Self::ActiveSensing),
            STATUS_SYSTEM_RESET => Ok(Self::SystemReset),
            STATUS_SONG_POSITION if bytes.len() < 3 => Err(ClockSpecError::IncompleteMessage {
                required_len: 3,
                actual: bytes.len(),
            }),
            STATUS_SONG_POSITION if bytes[1] & 0x80 != 0 => {
                Err(ClockSpecError::InvalidDataByte { value: bytes[1] })
            }
            STATUS_SONG_POSITION if bytes[2] & 0x80 != 0 => {
                Err(ClockSpecError::InvalidDataByte { value: bytes[2] })
            }
            STATUS_SONG_POSITION => Ok(Self::SongPositionPointer {
                beats_16th: u16::from(bytes[1]) | (u16::from(bytes[2]) << 7),
            }),
            STATUS_SONG_SELECT if bytes.len() < 2 => Err(ClockSpecError::IncompleteMessage {
                required_len: 2,
                actual: bytes.len(),
            }),
            STATUS_SONG_SELECT if bytes[1] & 0x80 != 0 => {
                Err(ClockSpecError::InvalidDataByte { value: bytes[1] })
            }
            STATUS_SONG_SELECT => Ok(Self::SongSelect {
                song_number: bytes[1],
            }),
            other => Err(ClockSpecError::InvalidStatusByte { value: other }),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TimingClock => "MIDI 定时时钟",
            Self::SongPositionPointer { .. } => "歌曲位置指针",
            Self::SongSelect { .. } => "歌曲选择",
            Self::Start => "从头启动",
            Self::Continue => "继续播放",
            Self::Stop => "停止播放",
            Self::ActiveSensing => "活跃心跳",
            Self::SystemReset => "系统复位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SppPosition {
    beats_16th: u16,
}

impl SppPosition {
    pub fn new(beats_16th: u16) -> Result<Self, ClockSpecError> {
        if beats_16th > SPP_MAX_VALUE {
            Err(ClockSpecError::InvalidSppValue { value: beats_16th })
        } else {
            Ok(Self { beats_16th })
        }
    }
    pub fn zero() -> Self {
        Self { beats_16th: 0 }
    }
    pub fn max_value() -> Self {
        Self {
            beats_16th: SPP_MAX_VALUE,
        }
    }
    pub fn raw(self) -> u16 {
        self.beats_16th
    }
    pub fn to_lsb_msb(self) -> (u8, u8) {
        (
            (self.beats_16th & u16::from(DATA_BYTE_MASK)) as u8,
            ((self.beats_16th >> 7) & u16::from(DATA_BYTE_MASK)) as u8,
        )
    }
    pub fn from_lsb_msb(lsb: u8, msb: u8) -> Result<Self, ClockSpecError> {
        if lsb & 0x80 != 0 {
            return Err(ClockSpecError::InvalidDataByte { value: lsb });
        }
        if msb & 0x80 != 0 {
            return Err(ClockSpecError::InvalidDataByte { value: msb });
        }
        Self::new(u16::from(lsb) | (u16::from(msb) << 7))
    }
    pub fn to_clock_ticks(self) -> u64 {
        u64::from(self.beats_16th) * u64::from(MIDI_CLOCKS_PER_SPP)
    }
    pub fn from_clock_ticks_wrapping(ticks: u64) -> Self {
        Self {
            beats_16th: ((ticks / u64::from(MIDI_CLOCKS_PER_SPP)) % (u64::from(SPP_MAX_VALUE) + 1))
                as u16,
        }
    }
    pub fn to_quarter_notes(self) -> f64 {
        f64::from(self.beats_16th) / 4.0
    }
    pub fn to_seconds(self, bpm: f64) -> Result<f64, ClockSpecError> {
        Ok(self.to_quarter_notes() * (60.0 / validate_bpm(bpm)?))
    }
    pub fn to_samples(self, bpm: f64, sample_rate_hz: f64) -> Result<u64, ClockSpecError> {
        Ok((self.to_seconds(bpm)? * validate_sample_rate(sample_rate_hz)?).round() as u64)
    }
    pub fn signed_delta(self, other: Self) -> i32 {
        i32::from(self.beats_16th) - i32::from(other.beats_16th)
    }
    pub fn wrapping_distance_forward(self, target: Self) -> u16 {
        if target.beats_16th >= self.beats_16th {
            target.beats_16th - self.beats_16th
        } else {
            (SPP_MAX_VALUE - self.beats_16th) + target.beats_16th + 1
        }
    }
    pub fn advance_by_spp(self, delta: u16) -> Self {
        Self {
            beats_16th: ((u32::from(self.beats_16th) + u32::from(delta))
                % (u32::from(SPP_MAX_VALUE) + 1)) as u16,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    numerator: u8,
    denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, ClockSpecError> {
        if numerator == 0 || numerator > 32 || !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(ClockSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }
    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
    pub fn three_four() -> Self {
        Self {
            numerator: 3,
            denominator: 4,
        }
    }
    pub fn six_eight() -> Self {
        Self {
            numerator: 6,
            denominator: 8,
        }
    }
    pub fn numerator(self) -> u8 {
        self.numerator
    }
    pub fn clocks_per_beat(self) -> u32 {
        (MIDI_CLOCK_PPQN * 4) / u32::from(self.denominator)
    }
    pub fn clocks_per_bar(self) -> u32 {
        self.clocks_per_beat() * u32::from(self.numerator)
    }
    pub fn spp_per_bar(self) -> f64 {
        f64::from(self.clocks_per_bar()) / f64::from(MIDI_CLOCKS_PER_SPP)
    }
}

impl fmt::Display for TimeSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarBeatTick {
    pub bar: u32,
    pub beat: u8,
    pub tick: u8,
}

impl BarBeatTick {
    pub fn from_clock_ticks(ticks: u64, sig: TimeSignature) -> Self {
        let (cpb, cpbar) = (
            u64::from(sig.clocks_per_beat()),
            u64::from(sig.clocks_per_bar()),
        );
        let rem_bar = ticks % cpbar;
        Self {
            bar: ((ticks / cpbar) as u32).saturating_add(1),
            beat: ((rem_bar / cpb) as u8).saturating_add(1),
            tick: (rem_bar % cpb) as u8,
        }
    }
    pub fn to_clock_ticks(self, sig: TimeSignature) -> Result<u64, ClockSpecError> {
        let cpb = sig.clocks_per_beat();
        if self.bar == 0
            || self.beat == 0
            || self.beat > sig.numerator()
            || u32::from(self.tick) >= cpb
        {
            return Err(ClockSpecError::InvalidBarBeatPosition {
                bar: self.bar,
                beat: self.beat,
                tick: self.tick,
            });
        }
        Ok(u64::from(self.bar - 1) * u64::from(sig.clocks_per_bar())
            + u64::from(self.beat - 1) * u64::from(cpb)
            + u64::from(self.tick))
    }
}

impl fmt::Display for BarBeatTick {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{:02}", self.bar, self.beat, self.tick)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportClockState {
    Stopped,
    ArmedForStart,
    Running,
    Paused,
    Freewheeling,
    Faulted,
}

impl TransportClockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::ArmedForStart => "待启动",
            Self::Running => "运行中",
            Self::Paused => "已暂停",
            Self::Freewheeling => "自由滑行",
            Self::Faulted => "异常故障",
        }
    }
    pub fn is_moving(self) -> bool {
        matches!(self, Self::Running | Self::Freewheeling)
    }
    pub fn can_transition_to(self, next: Self) -> bool {
        self == next
            || matches!(
                (self, next),
                (
                    Self::Stopped,
                    Self::ArmedForStart | Self::Running | Self::Paused
                ) | (Self::ArmedForStart, Self::Running | Self::Stopped)
                    | (
                        Self::Running,
                        Self::Paused | Self::Stopped | Self::Freewheeling | Self::Faulted
                    )
                    | (
                        Self::Paused,
                        Self::Running | Self::Stopped | Self::ArmedForStart
                    )
                    | (
                        Self::Freewheeling,
                        Self::Running | Self::Stopped | Self::Faulted
                    )
                    | (Self::Faulted, Self::Stopped)
            )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockSyncRole {
    InternalMaster,
    ExternalSlave,
    AutoFollow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockResyncPolicy {
    ImmediateSnap,
    BeatQuantized,
    BarQuantized,
    SmoothSlew,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LockState {
    Unlocked,
    Acquiring,
    Locked,
    Holdover,
    Lost,
}

impl LockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Acquiring => "捕获中",
            Self::Locked => "已锁定",
            Self::Holdover => "保持滑行",
            Self::Lost => "失锁",
        }
    }
    pub fn is_usable(self) -> bool {
        matches!(self, Self::Locked | Self::Holdover | Self::Acquiring)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JitterGrade {
    Excellent,
    Good,
    Moderate,
    Poor,
    Critical,
}

impl JitterGrade {
    pub fn from_rms_us(rms_us: f64) -> Self {
        if rms_us <= 200.0 {
            Self::Excellent
        } else if rms_us <= 600.0 {
            Self::Good
        } else if rms_us <= 1_500.0 {
            Self::Moderate
        } else if rms_us <= 3_500.0 {
            Self::Poor
        } else {
            Self::Critical
        }
    }
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Excellent => "极佳",
            Self::Good => "良好",
            Self::Moderate => "一般",
            Self::Poor => "较差",
            Self::Critical => "严重抖动",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockTransitionRecord {
    pub timestamp_us: u64,
    pub from_state: TransportClockState,
    pub to_state: TransportClockState,
    pub reason_zh: &'static str,
    pub spp_value: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllConfig {
    pub kp: f64,
    pub ki: f64,
    pub smoothing_alpha: f64,
    pub phase_deadband_us: f64,
    pub outlier_clamp_ratio: f64,
    pub max_slew_bpm_per_sec: f64,
    pub dropout_timeout_ms: u64,
    pub freewheel_max_beats: u32,
    pub lock_confirm_ticks: u32,
    pub lock_phase_threshold_us: f64,
    pub max_drift_ppm: f64,
}

impl PllConfig {
    pub fn validate(&self) -> Result<(), ClockSpecError> {
        let kp = ensure_finite(self.kp, "kp")?;
        let ki = ensure_finite(self.ki, "ki")?;
        let alpha = ensure_finite(self.smoothing_alpha, "smoothing_alpha")?;
        let deadband = ensure_finite(self.phase_deadband_us, "phase_deadband_us")?;
        let clamp = ensure_finite(self.outlier_clamp_ratio, "outlier_clamp_ratio")?;
        let slew = ensure_finite(self.max_slew_bpm_per_sec, "max_slew_bpm_per_sec")?;
        let lock_phase = ensure_finite(self.lock_phase_threshold_us, "lock_phase_threshold_us")?;
        let drift = ensure_finite(self.max_drift_ppm, "max_drift_ppm")?;
        if !(0.001..=0.8).contains(&kp) {
            return Err(ClockSpecError::InvalidPllGain {
                field: "kp",
                value_milli: (kp * 1000.0).round() as i64,
            });
        }
        if !(0.0..=0.25).contains(&ki) {
            return Err(ClockSpecError::InvalidPllGain {
                field: "ki",
                value_milli: (ki * 1000.0).round() as i64,
            });
        }
        if !(0.01..=1.0).contains(&alpha) {
            return Err(ClockSpecError::InvalidPllGain {
                field: "smoothing_alpha",
                value_milli: (alpha * 1000.0).round() as i64,
            });
        }
        if !(0.0..=5_000.0).contains(&deadband) {
            return Err(ClockSpecError::InvalidJitterThreshold {
                value_us: deadband.round() as i64,
            });
        }
        if !(0.05..=2.0).contains(&clamp) {
            return Err(ClockSpecError::InvalidPllGain {
                field: "outlier_clamp_ratio",
                value_milli: (clamp * 1000.0).round() as i64,
            });
        }
        if !(0.5..=200.0).contains(&slew) {
            return Err(ClockSpecError::InvalidPllGain {
                field: "max_slew_bpm_per_sec",
                value_milli: (slew * 1000.0).round() as i64,
            });
        }
        if !(20..=10_000).contains(&self.dropout_timeout_ms) {
            return Err(ClockSpecError::InvalidDropoutTimeout {
                value_ms: self.dropout_timeout_ms,
            });
        }
        if self.freewheel_max_beats == 0 || self.freewheel_max_beats > 256 {
            return Err(ClockSpecError::InvalidFreewheelBeats {
                beats: self.freewheel_max_beats,
            });
        }
        if !(2..=240).contains(&self.lock_confirm_ticks)
            || lock_phase <= 0.0
            || lock_phase > 20_000.0
        {
            return Err(ClockSpecError::InvalidLockCriteria);
        }
        if drift <= 0.0 || drift > MAX_DRIFT_PPM {
            return Err(ClockSpecError::InvalidDriftLimit {
                limit_ppm: drift.round() as i64,
            });
        }
        Ok(())
    }
    pub fn studio_din_preset() -> Self {
        Self {
            kp: 0.18,
            ki: 0.015,
            smoothing_alpha: 0.25,
            phase_deadband_us: 80.0,
            outlier_clamp_ratio: 0.35,
            max_slew_bpm_per_sec: 16.0,
            dropout_timeout_ms: 250,
            freewheel_max_beats: 8,
            lock_confirm_ticks: 12,
            lock_phase_threshold_us: 1_200.0,
            max_drift_ppm: 500.0,
        }
    }
    pub fn usb_midi_noisy_preset() -> Self {
        Self {
            kp: 0.10,
            ki: 0.008,
            smoothing_alpha: 0.14,
            phase_deadband_us: 250.0,
            outlier_clamp_ratio: 0.22,
            max_slew_bpm_per_sec: 8.0,
            dropout_timeout_ms: 400,
            freewheel_max_beats: 16,
            lock_confirm_ticks: 18,
            lock_phase_threshold_us: 2_500.0,
            max_drift_ppm: 1_000.0,
        }
    }
    pub fn wireless_ble_preset() -> Self {
        Self {
            kp: 0.06,
            ki: 0.004,
            smoothing_alpha: 0.09,
            phase_deadband_us: 500.0,
            outlier_clamp_ratio: 0.18,
            max_slew_bpm_per_sec: 5.0,
            dropout_timeout_ms: 600,
            freewheel_max_beats: 24,
            lock_confirm_ticks: 24,
            lock_phase_threshold_us: 4_500.0,
            max_drift_ppm: 1_500.0,
        }
    }
    pub fn hardware_tight_preset() -> Self {
        Self {
            kp: 0.28,
            ki: 0.03,
            smoothing_alpha: 0.38,
            phase_deadband_us: 30.0,
            outlier_clamp_ratio: 0.45,
            max_slew_bpm_per_sec: 32.0,
            dropout_timeout_ms: 150,
            freewheel_max_beats: 4,
            lock_confirm_ticks: 8,
            lock_phase_threshold_us: 600.0,
            max_drift_ppm: 250.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllSampleOutput {
    pub raw_interval_us: f64,
    pub filtered_interval_us: f64,
    pub estimated_bpm: f64,
    pub phase_error_us: f64,
    pub clamped_outlier: bool,
    pub next_predicted_us: u64,
    pub lock_state: LockState,
}

#[derive(Debug, Clone)]
pub struct PllFilter {
    config: PllConfig,
    last_raw_timestamp_us: Option<u64>,
    predicted_tick_us: Option<f64>,
    filtered_interval_us: f64,
    integral_error: f64,
    consecutive_good_ticks: u32,
    consecutive_outliers: u32,
    total_ticks: u64,
    outlier_count: u64,
    lock_state: LockState,
    recent_intervals: VecDeque<f64>,
}

impl PllFilter {
    pub fn new(config: PllConfig, initial_bpm: f64) -> Result<Self, ClockSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            last_raw_timestamp_us: None,
            predicted_tick_us: None,
            filtered_interval_us: bpm_to_clock_interval_us(initial_bpm)?,
            integral_error: 0.0,
            consecutive_good_ticks: 0,
            consecutive_outliers: 0,
            total_ticks: 0,
            outlier_count: 0,
            lock_state: LockState::Unlocked,
            recent_intervals: VecDeque::with_capacity(16),
        })
    }
    pub fn reset(&mut self, initial_bpm: f64) -> Result<(), ClockSpecError> {
        self.filtered_interval_us = bpm_to_clock_interval_us(initial_bpm)?;
        self.last_raw_timestamp_us = None;
        self.predicted_tick_us = None;
        self.integral_error = 0.0;
        self.consecutive_good_ticks = 0;
        self.consecutive_outliers = 0;
        self.total_ticks = 0;
        self.outlier_count = 0;
        self.lock_state = LockState::Unlocked;
        self.recent_intervals.clear();
        Ok(())
    }
    pub fn lock_state(&self) -> LockState {
        self.lock_state
    }
    pub fn estimated_bpm(&self) -> f64 {
        match clock_interval_us_to_bpm(self.filtered_interval_us) {
            Ok(v) => v,
            Err(_) => DEFAULT_BPM,
        }
    }
    pub fn filtered_interval_us(&self) -> f64 {
        self.filtered_interval_us
    }
    pub fn total_ticks(&self) -> u64 {
        self.total_ticks
    }
    pub fn outlier_count(&self) -> u64 {
        self.outlier_count
    }
    pub fn last_raw_timestamp_us(&self) -> Option<u64> {
        self.last_raw_timestamp_us
    }
    pub fn predict_next_tick_us(&self) -> Option<u64> {
        self.predicted_tick_us.map(|v| v.max(0.0).round() as u64)
    }

    fn median_interval_us(&self) -> f64 {
        if self.recent_intervals.is_empty() {
            return self.filtered_interval_us;
        }
        let mut sorted: Vec<f64> = self.recent_intervals.iter().copied().collect();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let mid = sorted.len() / 2;
        if sorted.len() % 2 == 0 {
            (sorted[mid - 1] + sorted[mid]) * 0.5
        } else {
            sorted[mid]
        }
    }

    pub fn process_clock(&mut self, timestamp_us: u64) -> Result<PllSampleOutput, ClockSpecError> {
        let Some(prev) = self.last_raw_timestamp_us else {
            self.last_raw_timestamp_us = Some(timestamp_us);
            self.total_ticks = self.total_ticks.saturating_add(1);
            let next_predicted = timestamp_us as f64 + self.filtered_interval_us;
            self.predicted_tick_us = Some(next_predicted);
            self.lock_state = LockState::Acquiring;
            return Ok(PllSampleOutput {
                raw_interval_us: self.filtered_interval_us,
                filtered_interval_us: self.filtered_interval_us,
                estimated_bpm: self.estimated_bpm(),
                phase_error_us: 0.0,
                clamped_outlier: false,
                next_predicted_us: next_predicted.round() as u64,
                lock_state: self.lock_state,
            });
        };
        if timestamp_us < prev {
            return Err(ClockSpecError::InvalidTimestampOrder {
                previous_us: prev,
                current_us: timestamp_us,
            });
        }
        let raw_interval_us = (timestamp_us - prev) as f64;
        self.last_raw_timestamp_us = Some(timestamp_us);
        self.total_ticks = self.total_ticks.saturating_add(1);
        let baseline = self.median_interval_us();
        let max_delta = baseline * self.config.outlier_clamp_ratio;
        let diff = raw_interval_us - baseline;
        let clamped_outlier = diff.abs() > max_delta && self.total_ticks > 2;
        let guarded = if clamped_outlier {
            self.outlier_count = self.outlier_count.saturating_add(1);
            self.consecutive_outliers = self.consecutive_outliers.saturating_add(1);
            baseline + diff.clamp(-max_delta, max_delta)
        } else {
            self.consecutive_outliers = 0;
            raw_interval_us
        };
        let predicted = match self.predicted_tick_us {
            Some(v) => v,
            None => prev as f64 + baseline,
        };
        let raw_phase_error = (timestamp_us as f64) - predicted;
        let deadbanded = if raw_phase_error.abs() <= self.config.phase_deadband_us {
            0.0
        } else {
            raw_phase_error
        };
        let clamped_err = deadbanded.clamp(-max_delta, max_delta);
        let blended = self.filtered_interval_us * (1.0 - self.config.smoothing_alpha)
            + guarded * self.config.smoothing_alpha;
        self.integral_error = (self.integral_error + clamped_err * self.config.ki)
            .clamp(-baseline * 0.25, baseline * 0.25);
        let min_iv = MICROS_PER_MINUTE / (MAX_BPM * f64::from(MIDI_CLOCK_PPQN));
        let max_iv = MICROS_PER_MINUTE / (MIN_BPM * f64::from(MIDI_CLOCK_PPQN));
        let candidate = (blended + clamped_err * self.config.kp * 0.1 + self.integral_error * 0.05)
            .clamp(min_iv, max_iv);
        let (cur_bpm, tgt_bpm) = (
            clock_interval_us_to_bpm(self.filtered_interval_us)?,
            clock_interval_us_to_bpm(candidate)?,
        );
        let max_step = self.config.max_slew_bpm_per_sec * (guarded / MICROS_PER_SECOND).max(0.0005);
        let safe_bpm =
            ((tgt_bpm - cur_bpm).clamp(-max_step, max_step) + cur_bpm).clamp(MIN_BPM, MAX_BPM);
        self.filtered_interval_us = bpm_to_clock_interval_us(safe_bpm)?;
        if self.recent_intervals.len() == 16 {
            self.recent_intervals.pop_front();
        }
        self.recent_intervals.push_back(guarded);
        let next_predicted = (predicted + self.filtered_interval_us + clamped_err * self.config.kp)
            .max(timestamp_us as f64 + min_iv * 0.25);
        self.predicted_tick_us = Some(next_predicted);
        if raw_phase_error.abs() <= self.config.lock_phase_threshold_us && !clamped_outlier {
            self.consecutive_good_ticks = self.consecutive_good_ticks.saturating_add(1);
            self.lock_state = if self.consecutive_good_ticks >= self.config.lock_confirm_ticks {
                LockState::Locked
            } else {
                LockState::Acquiring
            };
        } else {
            self.consecutive_good_ticks = 0;
            self.lock_state = if self.consecutive_outliers >= 6 {
                LockState::Lost
            } else if self.lock_state == LockState::Locked {
                LockState::Holdover
            } else {
                LockState::Acquiring
            };
        }
        Ok(PllSampleOutput {
            raw_interval_us,
            filtered_interval_us: self.filtered_interval_us,
            estimated_bpm: safe_bpm,
            phase_error_us: raw_phase_error,
            clamped_outlier,
            next_predicted_us: next_predicted.round() as u64,
            lock_state: self.lock_state,
        })
    }

    pub fn notify_spp_jump(&mut self, timestamp_us: u64) {
        self.predicted_tick_us = Some(timestamp_us as f64 + self.filtered_interval_us);
        self.integral_error = 0.0;
        self.consecutive_good_ticks = 0;
        self.lock_state = LockState::Acquiring;
    }

    pub fn evaluate_timeout(&mut self, now_us: u64) -> bool {
        let Some(last_us) = self.last_raw_timestamp_us else {
            return false;
        };
        if now_us < last_us {
            return false;
        }
        let elapsed_ms = (now_us - last_us) / 1_000;
        if elapsed_ms >= self.config.dropout_timeout_ms {
            if self.lock_state == LockState::Locked {
                self.lock_state = LockState::Holdover;
            } else if elapsed_ms >= self.config.dropout_timeout_ms.saturating_mul(2) {
                self.lock_state = LockState::Lost;
            }
            return true;
        }
        false
    }

    pub fn predict_sub_ticks(
        &self,
        target_ppqn: u32,
        start_us: u64,
    ) -> Result<Vec<u64>, ClockSpecError> {
        if !(MIDI_CLOCK_PPQN..=MAX_SUB_PPQN).contains(&target_ppqn)
            || target_ppqn % MIDI_CLOCK_PPQN != 0
        {
            return Err(ClockSpecError::InvalidTargetPpqn { ppqn: target_ppqn });
        }
        let ratio = target_ppqn / MIDI_CLOCK_PPQN;
        let step_us = self.filtered_interval_us / f64::from(ratio);
        Ok((0..ratio)
            .map(|idx| start_us.saturating_add((f64::from(idx) * step_us).round() as u64))
            .collect())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JitterStats {
    pub sample_count: usize,
    pub min_interval_us: f64,
    pub max_interval_us: f64,
    pub mean_interval_us: f64,
    pub median_interval_us: f64,
    pub std_dev_us: f64,
    pub rms_jitter_us: f64,
    pub peak_to_peak_us: f64,
    pub p95_abs_jitter_us: f64,
    pub p99_abs_jitter_us: f64,
    pub avg_bpm: f64,
    pub stability_score: u8,
    pub grade: JitterGrade,
}

#[derive(Debug, Clone)]
pub struct JitterWindow {
    capacity: usize,
    intervals_us: VecDeque<f64>,
    phase_errors_us: VecDeque<f64>,
}

impl JitterWindow {
    pub fn new(capacity: usize) -> Result<Self, ClockSpecError> {
        if !(4..=MAX_JITTER_WINDOW).contains(&capacity) {
            return Err(ClockSpecError::InvalidWindowSize { size: capacity });
        }
        Ok(Self {
            capacity,
            intervals_us: VecDeque::with_capacity(capacity),
            phase_errors_us: VecDeque::with_capacity(capacity),
        })
    }
    pub fn push(&mut self, interval_us: f64, phase_error_us: f64) -> Result<(), ClockSpecError> {
        let valid_interval = ensure_finite(interval_us, "interval_us")?;
        let valid_phase = ensure_finite(phase_error_us, "phase_error_us")?;
        if valid_interval <= 0.0 {
            return Err(ClockSpecError::DivisionByZero {
                field: "jitter_interval_us",
            });
        }
        if self.intervals_us.len() == self.capacity {
            self.intervals_us.pop_front();
        }
        if self.phase_errors_us.len() == self.capacity {
            self.phase_errors_us.pop_front();
        }
        self.intervals_us.push_back(valid_interval);
        self.phase_errors_us.push_back(valid_phase);
        Ok(())
    }
    pub fn clear(&mut self) {
        self.intervals_us.clear();
        self.phase_errors_us.clear();
    }
    pub fn compute_stats(&self) -> Result<JitterStats, ClockSpecError> {
        if self.intervals_us.is_empty() {
            return Err(ClockSpecError::BufferEmpty);
        }
        let n = self.intervals_us.len();
        let mut sorted: Vec<f64> = self.intervals_us.iter().copied().collect();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let mean = sorted.iter().sum::<f64>() / (n as f64);
        let median = if n % 2 == 0 {
            (sorted[n / 2 - 1] + sorted[n / 2]) * 0.5
        } else {
            sorted[n / 2]
        };
        let variance = sorted
            .iter()
            .map(|v| (*v - mean) * (*v - mean))
            .sum::<f64>()
            / (n as f64);
        let mut abs_errs: Vec<f64> = self.phase_errors_us.iter().map(|v| v.abs()).collect();
        abs_errs.sort_by(|a, b| a.total_cmp(b));
        let rms = (abs_errs.iter().map(|v| v * v).sum::<f64>() / (n as f64)).sqrt();
        let p95 = abs_errs[(((n as f64) * 0.95).ceil() as usize).clamp(1, n) - 1];
        let p99 = abs_errs[(((n as f64) * 0.99).ceil() as usize).clamp(1, n) - 1];
        Ok(JitterStats {
            sample_count: n,
            min_interval_us: sorted[0],
            max_interval_us: sorted[n - 1],
            mean_interval_us: mean,
            median_interval_us: median,
            std_dev_us: variance.sqrt(),
            rms_jitter_us: rms,
            peak_to_peak_us: sorted[n - 1] - sorted[0],
            p95_abs_jitter_us: p95,
            p99_abs_jitter_us: p99,
            avg_bpm: clock_interval_us_to_bpm(mean)?,
            stability_score: (100.0 - (rms / 40.0)).clamp(0.0, 100.0).round() as u8,
            grade: JitterGrade::from_rms_us(rms),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftSnapshot {
    pub reference_bpm: f64,
    pub drift_ppm: f64,
    pub cumulative_skew_us: f64,
    pub exceeds_limit: bool,
    pub sample_ticks: u64,
}

#[derive(Debug, Clone)]
pub struct DriftAnalyzer {
    reference_bpm: f64,
    max_drift_ppm: f64,
    start_timestamp_us: Option<u64>,
    observed_ticks: u64,
    cumulative_skew_us: f64,
    last_drift_ppm: f64,
}

impl DriftAnalyzer {
    pub fn new(reference_bpm: f64, max_drift_ppm: f64) -> Result<Self, ClockSpecError> {
        let valid_bpm = validate_bpm(reference_bpm)?;
        let valid_limit = ensure_finite(max_drift_ppm, "max_drift_ppm")?;
        if valid_limit <= 0.0 || valid_limit > MAX_DRIFT_PPM {
            return Err(ClockSpecError::InvalidDriftLimit {
                limit_ppm: valid_limit.round() as i64,
            });
        }
        Ok(Self {
            reference_bpm: valid_bpm,
            max_drift_ppm: valid_limit,
            start_timestamp_us: None,
            observed_ticks: 0,
            cumulative_skew_us: 0.0,
            last_drift_ppm: 0.0,
        })
    }
    pub fn reset(&mut self, reference_bpm: f64) -> Result<(), ClockSpecError> {
        self.reference_bpm = validate_bpm(reference_bpm)?;
        self.start_timestamp_us = None;
        self.observed_ticks = 0;
        self.cumulative_skew_us = 0.0;
        self.last_drift_ppm = 0.0;
        Ok(())
    }
    pub fn record_tick(&mut self, timestamp_us: u64) -> Result<DriftSnapshot, ClockSpecError> {
        let Some(start) = self.start_timestamp_us else {
            self.start_timestamp_us = Some(timestamp_us);
            self.observed_ticks = 0;
            return Ok(self.snapshot());
        };
        if timestamp_us < start {
            return Err(ClockSpecError::InvalidTimestampOrder {
                previous_us: start,
                current_us: timestamp_us,
            });
        }
        self.observed_ticks = self.observed_ticks.saturating_add(1);
        let nominal = bpm_to_clock_interval_us(self.reference_bpm)? * (self.observed_ticks as f64);
        self.cumulative_skew_us = (timestamp_us - start) as f64 - nominal;
        if nominal > 0.0 {
            self.last_drift_ppm = (self.cumulative_skew_us / nominal) * 1_000_000.0;
        }
        Ok(self.snapshot())
    }
    pub fn snapshot(&self) -> DriftSnapshot {
        DriftSnapshot {
            reference_bpm: self.reference_bpm,
            drift_ppm: self.last_drift_ppm,
            cumulative_skew_us: self.cumulative_skew_us,
            exceeds_limit: self.last_drift_ppm.abs() > self.max_drift_ppm,
            sample_ticks: self.observed_ticks,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockOffsetConfig {
    pub input_latency_us: i64,
    pub output_latency_us: i64,
    pub audio_buffer_latency_us: i64,
    pub user_trim_us: i64,
}

impl ClockOffsetConfig {
    pub fn zero() -> Self {
        Self {
            input_latency_us: 0,
            output_latency_us: 0,
            audio_buffer_latency_us: 0,
            user_trim_us: 0,
        }
    }
    pub fn validate(&self) -> Result<(), ClockSpecError> {
        for v in [
            self.input_latency_us,
            self.output_latency_us,
            self.audio_buffer_latency_us,
            self.user_trim_us,
        ] {
            if v.abs() > MAX_COMPENSATION_US {
                return Err(ClockSpecError::InvalidCompensationOffset { offset_us: v });
            }
        }
        Ok(())
    }
    pub fn total_offset_us(self) -> i64 {
        self.input_latency_us
            .saturating_add(self.output_latency_us)
            .saturating_add(self.audio_buffer_latency_us)
            .saturating_add(self.user_trim_us)
    }
    pub fn apply_to_timestamp(self, raw_us: u64) -> u64 {
        let total = self.total_offset_us();
        if total >= 0 {
            raw_us.saturating_add(total as u64)
        } else {
            raw_us.saturating_sub(total.unsigned_abs())
        }
    }
    pub fn to_samples(self, sample_rate_hz: f64) -> Result<i64, ClockSpecError> {
        Ok((((self.total_offset_us() as f64) / MICROS_PER_SECOND)
            * validate_sample_rate(sample_rate_hz)?)
        .round() as i64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockSourceProfile {
    pub id: u32,
    pub name: String,
    pub priority: u16,
    pub role: ClockSyncRole,
    pub rms_jitter_us: f64,
    pub last_seen_us: u64,
    pub lock_state: LockState,
    pub active_sensing_seen: bool,
    pub enabled: bool,
}

impl ClockSourceProfile {
    pub fn new(
        id: u32,
        name: String,
        priority: u16,
        role: ClockSyncRole,
    ) -> Result<Self, ClockSpecError> {
        if id == 0 {
            return Err(ClockSpecError::InvalidSourceId { id });
        }
        if priority > 1_000 {
            return Err(ClockSpecError::InvalidPriorityValue { priority });
        }
        Ok(Self {
            id,
            name,
            priority,
            role,
            rms_jitter_us: 0.0,
            last_seen_us: 0,
            lock_state: LockState::Unlocked,
            active_sensing_seen: false,
            enabled: true,
        })
    }
    pub fn score(&self, now_us: u64, stale_timeout_ms: u64) -> i64 {
        if !self.enabled {
            return -10_000;
        }
        if self.last_seen_us > 0
            && now_us.saturating_sub(self.last_seen_us) / 1_000 > stale_timeout_ms
        {
            return -5_000;
        }
        let bonus = match self.lock_state {
            LockState::Locked => 3_000,
            LockState::Holdover => 1_800,
            LockState::Acquiring => 1_000,
            LockState::Unlocked => 0,
            LockState::Lost => -1_500,
        };
        let penalty = (self.rms_jitter_us * 0.5).clamp(0.0, 2_500.0).round() as i64;
        i64::from(self.priority) * 3 + bonus + if self.active_sensing_seen { 150 } else { 0 }
            - penalty
    }
}

#[derive(Debug, Clone)]
pub struct ClockSourceArbiter {
    profiles: BTreeMap<u32, ClockSourceProfile>,
    quarantined: BTreeSet<u32>,
    selected_source_id: Option<u32>,
    stale_timeout_ms: u64,
}

impl ClockSourceArbiter {
    pub fn new(stale_timeout_ms: u64) -> Result<Self, ClockSpecError> {
        if !(50..=30_000).contains(&stale_timeout_ms) {
            return Err(ClockSpecError::InvalidDropoutTimeout {
                value_ms: stale_timeout_ms,
            });
        }
        Ok(Self {
            profiles: BTreeMap::new(),
            quarantined: BTreeSet::new(),
            selected_source_id: None,
            stale_timeout_ms,
        })
    }
    pub fn register(&mut self, profile: ClockSourceProfile) -> Result<(), ClockSpecError> {
        if self.profiles.contains_key(&profile.id) {
            return Err(ClockSpecError::DuplicateSourceId { id: profile.id });
        }
        if self.profiles.len() >= MAX_SOURCE_PROFILES {
            return Err(ClockSpecError::CapacityExceeded {
                limit: MAX_SOURCE_PROFILES,
            });
        }
        self.profiles.insert(profile.id, profile);
        Ok(())
    }
    pub fn update_telemetry(
        &mut self,
        id: u32,
        last_seen_us: u64,
        rms_jitter_us: f64,
        lock_state: LockState,
    ) -> Result<(), ClockSpecError> {
        let valid_jitter = ensure_finite(rms_jitter_us, "rms_jitter_us")?;
        if valid_jitter < 0.0 {
            return Err(ClockSpecError::InvalidJitterThreshold {
                value_us: valid_jitter.round() as i64,
            });
        }
        let Some(p) = self.profiles.get_mut(&id) else {
            return Err(ClockSpecError::SourceNotFound { id });
        };
        p.last_seen_us = last_seen_us;
        p.rms_jitter_us = valid_jitter;
        p.lock_state = lock_state;
        Ok(())
    }
    pub fn mark_active_sensing(&mut self, id: u32, now_us: u64) -> Result<(), ClockSpecError> {
        let Some(p) = self.profiles.get_mut(&id) else {
            return Err(ClockSpecError::SourceNotFound { id });
        };
        p.active_sensing_seen = true;
        p.last_seen_us = now_us;
        Ok(())
    }
    pub fn set_quarantined(&mut self, id: u32, quarantine: bool) -> Result<(), ClockSpecError> {
        if !self.profiles.contains_key(&id) {
            return Err(ClockSpecError::SourceNotFound { id });
        }
        if quarantine {
            self.quarantined.insert(id);
            if self.selected_source_id == Some(id) {
                self.selected_source_id = None;
            }
        } else {
            self.quarantined.remove(&id);
        }
        Ok(())
    }
    pub fn remove(&mut self, id: u32) -> Result<ClockSourceProfile, ClockSpecError> {
        self.quarantined.remove(&id);
        if self.selected_source_id == Some(id) {
            self.selected_source_id = None;
        }
        self.profiles
            .remove(&id)
            .ok_or(ClockSpecError::SourceNotFound { id })
    }
    pub fn select_best(&mut self, now_us: u64) -> Option<u32> {
        let mut best: Option<(i64, u32)> = None;
        for (&id, profile) in &self.profiles {
            if self.quarantined.contains(&id) || !profile.enabled {
                continue;
            }
            let score = profile.score(now_us, self.stale_timeout_ms);
            if score < 0 {
                continue;
            }
            let replace = match best {
                None => true,
                Some((bs, bi)) => score > bs || (score == bs && id < bi),
            };
            if replace {
                best = Some((score, id));
            }
        }
        self.selected_source_id = best.map(|(_, id)| id);
        self.selected_source_id
    }
    pub fn source_count(&self) -> usize {
        self.profiles.len()
    }
    pub fn quarantined_ids(&self) -> &BTreeSet<u32> {
        &self.quarantined
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClockEventKind {
    TickAdvanced {
        tick: u64,
    },
    SppSeek {
        from_spp: u16,
        to_spp: u16,
    },
    TransportChanged {
        from: TransportClockState,
        to: TransportClockState,
    },
    SongSelected {
        song_number: u8,
    },
    TimeoutEntered {
        elapsed_ms: u64,
    },
    ActiveSensingReceived,
    SystemResetApplied,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockFramePlan {
    pub compensated_timestamp_us: u64,
    pub current_tick: u64,
    pub spp_position: SppPosition,
    pub bar_beat_tick: BarBeatTick,
    pub estimated_bpm: f64,
    pub transport_state: TransportClockState,
    pub lock_state: LockState,
    pub events: Vec<ClockEventKind>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioBlockClockPlan {
    pub block_start_us: u64,
    pub block_frames: u32,
    pub sample_rate_hz: f64,
    pub bpm: f64,
    pub tick_sample_offsets: Vec<u32>,
    pub tick_indices: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockFollowerSnapshot {
    pub schema_version: u16,
    pub current_tick: u64,
    pub estimated_bpm: f64,
    pub transport_state: TransportClockState,
    pub lock_state: LockState,
    pub time_signature: TimeSignature,
    pub role: ClockSyncRole,
    pub resync_policy: ClockResyncPolicy,
    pub offset_config: ClockOffsetConfig,
    pub last_song_selected: Option<u8>,
    pub active_sensing_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComplianceCheckItem {
    pub code: &'static str,
    pub passed: bool,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticReport {
    pub estimated_bpm: f64,
    pub transport_state: TransportClockState,
    pub lock_state: LockState,
    pub current_spp: u16,
    pub bar_beat_tick: String,
    pub total_ticks: u64,
    pub outlier_count: u64,
    pub drift_ppm: f64,
    pub jitter_grade: JitterGrade,
    pub stability_score: u8,
    pub checks: Vec<ComplianceCheckItem>,
}

impl DiagnosticReport {
    pub fn all_passed(&self) -> bool {
        self.checks.iter().all(|c| c.passed)
    }
    pub fn to_kv_lines(&self) -> Vec<String> {
        let mut lines = vec![
            format!("速度BPM={:.2}", self.estimated_bpm),
            format!("走带状态={}", self.transport_state.label_zh()),
            format!("锁相状态={}", self.lock_state.label_zh()),
            format!("当前SPP={}", self.current_spp),
            format!("小节位置={}", self.bar_beat_tick),
            format!("累计滴答={}", self.total_ticks),
            format!("异常尖峰={}", self.outlier_count),
            format!("时钟漂移PPM={:.2}", self.drift_ppm),
            format!("抖动等级={}", self.jitter_grade.label_zh()),
            format!("稳定评分={}", self.stability_score),
        ];
        for item in &self.checks {
            lines.push(format!(
                "校验[{}]={}：{}",
                item.code,
                if item.passed { "通过" } else { "失败" },
                item.detail_zh
            ));
        }
        lines
    }
}

#[derive(Debug, Clone)]
pub struct SppFollower {
    pll: PllFilter,
    jitter: JitterWindow,
    drift: DriftAnalyzer,
    time_signature: TimeSignature,
    role: ClockSyncRole,
    resync_policy: ClockResyncPolicy,
    offset_config: ClockOffsetConfig,
    transport_state: TransportClockState,
    current_tick: u64,
    pending_spp_tick: Option<u64>,
    last_song_selected: Option<u8>,
    active_sensing_count: u64,
    history: VecDeque<ClockTransitionRecord>,
}

impl SppFollower {
    pub fn new(
        pll_config: PllConfig,
        initial_bpm: f64,
        time_signature: TimeSignature,
        role: ClockSyncRole,
        resync_policy: ClockResyncPolicy,
        offset_config: ClockOffsetConfig,
        jitter_window_size: usize,
    ) -> Result<Self, ClockSpecError> {
        offset_config.validate()?;
        let max_drift = pll_config.max_drift_ppm;
        Ok(Self {
            pll: PllFilter::new(pll_config, initial_bpm)?,
            jitter: JitterWindow::new(jitter_window_size)?,
            drift: DriftAnalyzer::new(initial_bpm, max_drift)?,
            time_signature,
            role,
            resync_policy,
            offset_config,
            transport_state: TransportClockState::Stopped,
            current_tick: 0,
            pending_spp_tick: None,
            last_song_selected: None,
            active_sensing_count: 0,
            history: VecDeque::with_capacity(64),
        })
    }
    pub fn with_default_studio(initial_bpm: f64) -> Result<Self, ClockSpecError> {
        Self::new(
            PllConfig::studio_din_preset(),
            initial_bpm,
            TimeSignature::four_four(),
            ClockSyncRole::ExternalSlave,
            ClockResyncPolicy::ImmediateSnap,
            ClockOffsetConfig::zero(),
            64,
        )
    }
    pub fn transport_state(&self) -> TransportClockState {
        self.transport_state
    }
    pub fn lock_state(&self) -> LockState {
        self.pll.lock_state()
    }
    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }
    pub fn current_spp(&self) -> SppPosition {
        SppPosition::from_clock_ticks_wrapping(self.current_tick)
    }
    pub fn current_bar_beat_tick(&self) -> BarBeatTick {
        BarBeatTick::from_clock_ticks(self.current_tick, self.time_signature)
    }
    pub fn estimated_bpm(&self) -> f64 {
        self.pll.estimated_bpm()
    }
    pub fn last_song_selected(&self) -> Option<u8> {
        self.last_song_selected
    }
    pub fn active_sensing_count(&self) -> u64 {
        self.active_sensing_count
    }
    pub fn history(&self) -> &VecDeque<ClockTransitionRecord> {
        &self.history
    }

    fn record_transition(
        &mut self,
        timestamp_us: u64,
        to_state: TransportClockState,
        reason_zh: &'static str,
    ) -> Result<(), ClockSpecError> {
        if !self.transport_state.can_transition_to(to_state) {
            return Err(ClockSpecError::StateTransitionRejected {
                from: self.transport_state.label_zh(),
                to: to_state.label_zh(),
            });
        }
        let from_state = self.transport_state;
        self.transport_state = to_state;
        if self.history.len() == MAX_HISTORY_RECORDS {
            self.history.pop_front();
        }
        self.history.push_back(ClockTransitionRecord {
            timestamp_us,
            from_state,
            to_state,
            reason_zh,
            spp_value: self.current_spp().raw(),
        });
        Ok(())
    }

    pub fn handle_raw_message(
        &mut self,
        bytes: &[u8],
        timestamp_us: u64,
    ) -> Result<ClockFramePlan, ClockSpecError> {
        self.handle_message(MidiClockMessage::decode_bytes(bytes)?, timestamp_us)
    }

    pub fn handle_message(
        &mut self,
        msg: MidiClockMessage,
        timestamp_us: u64,
    ) -> Result<ClockFramePlan, ClockSpecError> {
        let compensated = self.offset_config.apply_to_timestamp(timestamp_us);
        let mut events = Vec::new();
        match msg {
            MidiClockMessage::TimingClock => {
                let sample = self.pll.process_clock(compensated)?;
                self.jitter
                    .push(sample.raw_interval_us, sample.phase_error_us)?;
                let _ = self.drift.record_tick(compensated)?;
                if let Some(target_tick) = self.pending_spp_tick {
                    let snap = match self.resync_policy {
                        ClockResyncPolicy::ImmediateSnap | ClockResyncPolicy::SmoothSlew => true,
                        ClockResyncPolicy::BeatQuantized => {
                            self.current_tick % u64::from(self.time_signature.clocks_per_beat())
                                == 0
                        }
                        ClockResyncPolicy::BarQuantized => {
                            self.current_tick % u64::from(self.time_signature.clocks_per_bar()) == 0
                        }
                    };
                    if snap {
                        let from_spp = self.current_spp().raw();
                        self.current_tick = target_tick;
                        self.pending_spp_tick = None;
                        events.push(ClockEventKind::SppSeek {
                            from_spp,
                            to_spp: self.current_spp().raw(),
                        });
                    }
                }
                if matches!(
                    self.transport_state,
                    TransportClockState::ArmedForStart | TransportClockState::Freewheeling
                ) {
                    let from = self.transport_state;
                    self.record_transition(
                        compensated,
                        TransportClockState::Running,
                        "收到定时时钟进入运行",
                    )?;
                    events.push(ClockEventKind::TransportChanged {
                        from,
                        to: TransportClockState::Running,
                    });
                } else if self.transport_state.is_moving() {
                    self.current_tick = self.current_tick.saturating_add(1);
                }
                events.push(ClockEventKind::TickAdvanced {
                    tick: self.current_tick,
                });
            }
            MidiClockMessage::SongPositionPointer { beats_16th } => {
                let target = SppPosition::new(beats_16th)?;
                let from_spp = self.current_spp().raw();
                if matches!(
                    self.resync_policy,
                    ClockResyncPolicy::BeatQuantized | ClockResyncPolicy::BarQuantized
                ) && self.transport_state.is_moving()
                {
                    self.pending_spp_tick = Some(target.to_clock_ticks());
                } else {
                    self.current_tick = target.to_clock_ticks();
                    self.pending_spp_tick = None;
                    self.pll.notify_spp_jump(compensated);
                    events.push(ClockEventKind::SppSeek {
                        from_spp,
                        to_spp: target.raw(),
                    });
                }
            }
            MidiClockMessage::SongSelect { song_number } if song_number > SONG_SELECT_MAX_VALUE => {
                return Err(ClockSpecError::InvalidSongSelect { value: song_number });
            }
            MidiClockMessage::SongSelect { song_number } => {
                self.last_song_selected = Some(song_number);
                events.push(ClockEventKind::SongSelected { song_number });
            }
            MidiClockMessage::Start => {
                let from = self.transport_state;
                self.current_tick = 0;
                self.pending_spp_tick = None;
                self.pll.notify_spp_jump(compensated);
                self.record_transition(
                    compensated,
                    TransportClockState::ArmedForStart,
                    "收到启动指令",
                )?;
                events.push(ClockEventKind::TransportChanged {
                    from,
                    to: TransportClockState::ArmedForStart,
                });
            }
            MidiClockMessage::Continue => {
                let from = self.transport_state;
                if from == TransportClockState::Faulted {
                    self.record_transition(
                        compensated,
                        TransportClockState::Stopped,
                        "异常复位准备继续",
                    )?;
                }
                self.record_transition(
                    compensated,
                    TransportClockState::ArmedForStart,
                    "收到继续指令",
                )?;
                events.push(ClockEventKind::TransportChanged {
                    from,
                    to: TransportClockState::ArmedForStart,
                });
            }
            MidiClockMessage::Stop => {
                let from = self.transport_state;
                let target = if from == TransportClockState::Stopped {
                    TransportClockState::Stopped
                } else {
                    TransportClockState::Paused
                };
                self.record_transition(compensated, target, "收到停止指令")?;
                events.push(ClockEventKind::TransportChanged { from, to: target });
            }
            MidiClockMessage::ActiveSensing => {
                self.active_sensing_count = self.active_sensing_count.saturating_add(1);
                events.push(ClockEventKind::ActiveSensingReceived);
            }
            MidiClockMessage::SystemReset => {
                let from = self.transport_state;
                self.current_tick = 0;
                self.pending_spp_tick = None;
                self.last_song_selected = None;
                self.jitter.clear();
                self.pll.reset(DEFAULT_BPM)?;
                self.drift.reset(DEFAULT_BPM)?;
                self.record_transition(compensated, TransportClockState::Stopped, "收到系统复位")?;
                events.push(ClockEventKind::TransportChanged {
                    from,
                    to: TransportClockState::Stopped,
                });
                events.push(ClockEventKind::SystemResetApplied);
            }
        }
        Ok(self.build_frame_plan(compensated, events))
    }

    pub fn advance_to(&mut self, now_us: u64) -> Result<ClockFramePlan, ClockSpecError> {
        let compensated = self.offset_config.apply_to_timestamp(now_us);
        let mut events = Vec::new();
        if self.pll.evaluate_timeout(compensated) {
            let elapsed_ms = match self.pll.last_raw_timestamp_us() {
                Some(last) => compensated.saturating_sub(last) / 1_000,
                None => 0,
            };
            if self.transport_state == TransportClockState::Running {
                let from = self.transport_state;
                self.record_transition(
                    compensated,
                    TransportClockState::Freewheeling,
                    "外部时钟超时进入滑行",
                )?;
                events.push(ClockEventKind::TransportChanged {
                    from,
                    to: TransportClockState::Freewheeling,
                });
            }
            events.push(ClockEventKind::TimeoutEntered { elapsed_ms });
        }
        Ok(self.build_frame_plan(compensated, events))
    }

    pub fn plan_audio_block(
        &self,
        block_start_us: u64,
        block_frames: u32,
        sample_rate_hz: f64,
        target_ppqn: u32,
    ) -> Result<AudioBlockClockPlan, ClockSpecError> {
        if block_frames == 0 || block_frames > MAX_BLOCK_FRAMES {
            return Err(ClockSpecError::InvalidBlockFrames {
                frames: block_frames,
            });
        }
        let sr = validate_sample_rate(sample_rate_hz)?;
        if !(MIDI_CLOCK_PPQN..=MAX_SUB_PPQN).contains(&target_ppqn)
            || target_ppqn % MIDI_CLOCK_PPQN != 0
        {
            return Err(ClockSpecError::InvalidTargetPpqn { ppqn: target_ppqn });
        }
        let block_end_us = block_start_us
            .saturating_add(((f64::from(block_frames) / sr) * MICROS_PER_SECOND).round() as u64);
        let ratio = target_ppqn / MIDI_CLOCK_PPQN;
        let sub_interval_us = self.pll.filtered_interval_us() / f64::from(ratio);
        let mut cursor = match self.pll.predict_next_tick_us() {
            Some(ts) => ts as f64,
            None => block_start_us as f64,
        };
        while cursor + sub_interval_us < block_start_us as f64 {
            cursor += sub_interval_us;
        }
        let (mut tick_sample_offsets, mut tick_indices, mut idx, mut guard) = (
            Vec::new(),
            Vec::new(),
            self.current_tick.saturating_mul(u64::from(ratio)),
            0usize,
        );
        while cursor < block_end_us as f64 && guard < 1_024 {
            if cursor >= block_start_us as f64 {
                let frame_off =
                    (((cursor - block_start_us as f64) / MICROS_PER_SECOND) * sr).round() as u32;
                if frame_off < block_frames {
                    tick_sample_offsets.push(frame_off);
                    tick_indices.push(idx);
                }
            }
            cursor += sub_interval_us;
            idx = idx.saturating_add(1);
            guard += 1;
        }
        Ok(AudioBlockClockPlan {
            block_start_us,
            block_frames,
            sample_rate_hz: sr,
            bpm: self.estimated_bpm(),
            tick_sample_offsets,
            tick_indices,
        })
    }

    pub fn capture_snapshot(&self) -> ClockFollowerSnapshot {
        ClockFollowerSnapshot {
            schema_version: SNAPSHOT_SCHEMA_VERSION,
            current_tick: self.current_tick,
            estimated_bpm: self.estimated_bpm(),
            transport_state: self.transport_state,
            lock_state: self.lock_state(),
            time_signature: self.time_signature,
            role: self.role,
            resync_policy: self.resync_policy,
            offset_config: self.offset_config,
            last_song_selected: self.last_song_selected,
            active_sensing_count: self.active_sensing_count,
        }
    }

    pub fn restore_snapshot(
        &mut self,
        snapshot: &ClockFollowerSnapshot,
    ) -> Result<(), ClockSpecError> {
        if snapshot.schema_version != SNAPSHOT_SCHEMA_VERSION {
            return Err(ClockSpecError::InvalidSnapshotVersion {
                version: snapshot.schema_version,
            });
        }
        snapshot.offset_config.validate()?;
        let _ = validate_bpm(snapshot.estimated_bpm)?;
        self.pll.reset(snapshot.estimated_bpm)?;
        self.drift.reset(snapshot.estimated_bpm)?;
        self.current_tick = snapshot.current_tick;
        self.time_signature = snapshot.time_signature;
        self.role = snapshot.role;
        self.resync_policy = snapshot.resync_policy;
        self.offset_config = snapshot.offset_config;
        self.transport_state = snapshot.transport_state;
        self.last_song_selected = snapshot.last_song_selected;
        self.active_sensing_count = snapshot.active_sensing_count;
        self.pending_spp_tick = None;
        Ok(())
    }

    pub fn build_diagnostic_report(&self) -> DiagnosticReport {
        let stats = self.jitter.compute_stats().ok();
        let drift = self.drift.snapshot();
        let spp = self.current_spp();
        let bpm = self.estimated_bpm();
        let (grade, score) = match &stats {
            Some(s) => (s.grade, s.stability_score),
            None => (JitterGrade::Good, 100),
        };
        let checks = vec![
            ComplianceCheckItem {
                code: "PPQN_24",
                passed: MIDI_CLOCK_PPQN == 24,
                detail_zh: "MIDI 时钟分辨率固定为 24 PPQN".to_string(),
            },
            ComplianceCheckItem {
                code: "SPP_RANGE",
                passed: spp.raw() <= SPP_MAX_VALUE,
                detail_zh: format!("当前 SPP {} 在 14 位区间内", spp.raw()),
            },
            ComplianceCheckItem {
                code: "BPM_FINITE",
                passed: bpm.is_finite() && (MIN_BPM..=MAX_BPM).contains(&bpm),
                detail_zh: format!("速度 {:.2} BPM 有效", bpm),
            },
            ComplianceCheckItem {
                code: "DRIFT_BOUND",
                passed: !drift.exceeds_limit,
                detail_zh: format!("漂移 {:.2} PPM", drift.drift_ppm),
            },
            ComplianceCheckItem {
                code: "OFFSET_VALID",
                passed: self.offset_config.validate().is_ok(),
                detail_zh: format!("总偏移 {} 微秒", self.offset_config.total_offset_us()),
            },
            ComplianceCheckItem {
                code: "LOCK_USABLE",
                passed: self.pll.total_ticks() < 12 || self.lock_state().is_usable(),
                detail_zh: format!("锁相状态 {}", self.lock_state().label_zh()),
            },
        ];
        DiagnosticReport {
            estimated_bpm: bpm,
            transport_state: self.transport_state,
            lock_state: self.lock_state(),
            current_spp: spp.raw(),
            bar_beat_tick: self.current_bar_beat_tick().to_string(),
            total_ticks: self.pll.total_ticks(),
            outlier_count: self.pll.outlier_count(),
            drift_ppm: drift.drift_ppm,
            jitter_grade: grade,
            stability_score: score,
            checks,
        }
    }

    fn build_frame_plan(
        &self,
        compensated_timestamp_us: u64,
        events: Vec<ClockEventKind>,
    ) -> ClockFramePlan {
        ClockFramePlan {
            compensated_timestamp_us,
            current_tick: self.current_tick,
            spp_position: self.current_spp(),
            bar_beat_tick: self.current_bar_beat_tick(),
            estimated_bpm: self.estimated_bpm(),
            transport_state: self.transport_state,
            lock_state: self.lock_state(),
            events,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClockStreamSimulator {
    bpm: f64,
    start_us: u64,
    jitter_amplitude_us: i64,
    seed_state: u64,
}

impl ClockStreamSimulator {
    pub fn new(
        bpm: f64,
        start_us: u64,
        jitter_amplitude_us: i64,
        seed: u64,
    ) -> Result<Self, ClockSpecError> {
        let valid_bpm = validate_bpm(bpm)?;
        if !(0..=15_000).contains(&jitter_amplitude_us) {
            return Err(ClockSpecError::InvalidJitterThreshold {
                value_us: jitter_amplitude_us,
            });
        }
        Ok(Self {
            bpm: valid_bpm,
            start_us,
            jitter_amplitude_us,
            seed_state: seed.max(1),
        })
    }
    fn next_signed_offset(&mut self) -> i64 {
        if self.jitter_amplitude_us == 0 {
            return 0;
        }
        self.seed_state = self
            .seed_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.seed_state >> 32) % ((self.jitter_amplitude_us * 2 + 1) as u64)) as i64
            - self.jitter_amplitude_us
    }
    pub fn build_timestamps(&mut self, count: usize) -> Result<Vec<u64>, ClockSpecError> {
        let interval = bpm_to_clock_interval_us(self.bpm)?;
        let (mut out, mut last_us) = (Vec::with_capacity(count), self.start_us);
        for idx in 0..count {
            let ideal = self.start_us as f64 + (idx as f64) * interval;
            let jitter = if idx == 0 {
                0
            } else {
                self.next_signed_offset()
            };
            last_us = (ideal.round() as i64)
                .saturating_add(jitter)
                .max(last_us as i64) as u64;
            out.push(last_us);
        }
        Ok(out)
    }
    pub fn build_default_sample_rate() -> f64 {
        DEFAULT_SAMPLE_RATE_HZ
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantizedSyncWindow {
    pub current_tick: u64,
    pub target_tick: u64,
    pub wait_ticks: u64,
    pub policy: ClockResyncPolicy,
}

impl QuantizedSyncWindow {
    pub fn compute(current_tick: u64, sig: TimeSignature, policy: ClockResyncPolicy) -> Self {
        let step = match policy {
            ClockResyncPolicy::ImmediateSnap | ClockResyncPolicy::SmoothSlew => 1,
            ClockResyncPolicy::BeatQuantized => u64::from(sig.clocks_per_beat()),
            ClockResyncPolicy::BarQuantized => u64::from(sig.clocks_per_bar()),
        };
        let wait_ticks = if current_tick % step == 0 {
            0
        } else {
            step - (current_tick % step)
        };
        Self {
            current_tick,
            target_tick: current_tick.saturating_add(wait_ticks),
            wait_ticks,
            policy,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiBarLoopRegion {
    pub start_spp: SppPosition,
    pub end_spp: SppPosition,
    pub enabled: bool,
}

impl MultiBarLoopRegion {
    pub fn new(
        start_spp: SppPosition,
        end_spp: SppPosition,
        enabled: bool,
    ) -> Result<Self, ClockSpecError> {
        if end_spp <= start_spp {
            return Err(ClockSpecError::InvalidSppValue {
                value: end_spp.raw(),
            });
        }
        Ok(Self {
            start_spp,
            end_spp,
            enabled,
        })
    }
    pub fn length_spp(&self) -> u16 {
        self.end_spp.raw().saturating_sub(self.start_spp.raw())
    }
    pub fn wrap_spp(&self, candidate: SppPosition) -> SppPosition {
        if !self.enabled || candidate < self.end_spp {
            return candidate;
        }
        let offset = u32::from(candidate.raw().saturating_sub(self.start_spp.raw()))
            % u32::from(self.length_spp());
        self.start_spp.advance_by_spp(offset as u16)
    }
    pub fn contains(&self, candidate: SppPosition) -> bool {
        candidate >= self.start_spp && candidate < self.end_spp
    }
}

pub fn describe_spec_summary_zh() -> String {
    format!(
        "MIDI 时钟规范：{} PPQN，每 SPP {} 滴答，有效速度 {:.0}-{:.0} BPM，默认采样率 {:.0} Hz",
        MIDI_CLOCK_PPQN, MIDI_CLOCKS_PER_SPP, MIN_BPM, MAX_BPM, DEFAULT_SAMPLE_RATE_HZ
    )
}

#[cfg(test)]
mod tests;
