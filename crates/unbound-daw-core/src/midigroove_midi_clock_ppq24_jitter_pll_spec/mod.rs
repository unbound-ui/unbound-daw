use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const PPQ: u64 = 24;
const US_PER_MINUTE: f64 = 60_000_000.0;
const US_PER_TICK_AT_1_BPM: f64 = US_PER_MINUTE / (PPQ as f64);
const MAX_SPP_VALUE: u16 = 16_383;
const TICKS_PER_SPP_BEAT: u64 = 6;
const DEFAULT_BEATS_PER_BAR: u32 = 4;

const STATUS_SONG_POSITION: u8 = 0xF2;
const STATUS_TIMING_CLOCK: u8 = 0xF8;
const STATUS_START: u8 = 0xFA;
const STATUS_CONTINUE: u8 = 0xFB;
const STATUS_STOP: u8 = 0xFC;
const STATUS_ACTIVE_SENSING: u8 = 0xFE;
const STATUS_SYSTEM_RESET: u8 = 0xFF;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClockPllError {
    InvalidSampleRate,
    InvalidBpmRange,
    InvalidGain,
    InvalidThreshold,
    InvalidWindowSize,
    InvalidBeatsPerBar,
    NonMonotonicTimestamp { previous_us: u64, current_us: u64 },
    InvalidStatusByte { byte: u8 },
    TruncatedMessage { expected: usize, actual: usize },
    InvalidDataByte { byte: u8 },
    InvalidSongPosition { value: u16 },
    UnexpectedContinueWithoutStop { state: TransportState },
    ClockNotLocked,
}

impl fmt::Display for ClockPllError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => write!(f, "采样率必须为有限正数"),
            Self::InvalidBpmRange => write!(f, "BPM 范围配置非法"),
            Self::InvalidGain => write!(f, "PLL 环路增益配置非法"),
            Self::InvalidThreshold => write!(f, "告警阈值配置非法"),
            Self::InvalidWindowSize => write!(f, "抖动统计窗口大小必须大于 0"),
            Self::InvalidBeatsPerBar => write!(f, "每小节拍数必须大于 0"),
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => write!(
                f,
                "时钟脉冲时间戳必须单调递增：上次 {previous_us} 微秒，当前 {current_us} 微秒"
            ),
            Self::InvalidStatusByte { byte } => {
                write!(f, "不支持的 MIDI 实时时钟状态字节：0x{byte:02X}")
            }
            Self::TruncatedMessage { expected, actual } => {
                write!(
                    f,
                    "MIDI 时钟消息长度不足：期望 {expected} 字节，实际 {actual} 字节"
                )
            }
            Self::InvalidDataByte { byte } => {
                write!(f, "MIDI 数据字节最高位必须为 0：0x{byte:02X}")
            }
            Self::InvalidSongPosition { value } => {
                write!(f, "歌曲位置指针超出 14 位范围（0..=16383）：{value}")
            }
            Self::UnexpectedContinueWithoutStop { state } => {
                write!(f, "当前传输状态为 {state}，无法执行续播操作")
            }
            Self::ClockNotLocked => write!(f, "PLL 尚未锁定外部时钟"),
        }
    }
}

impl std::error::Error for ClockPllError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportState {
    Idle,
    Playing,
    Stopped,
    Paused,
}

impl fmt::Display for TransportState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Idle => write!(f, "空闲"),
            Self::Playing => write!(f, "播放中"),
            Self::Stopped => write!(f, "已停止"),
            Self::Paused => write!(f, "已暂停"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PllLockState {
    Unlocked,
    Acquiring,
    Locked,
    Holdover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DriftAlarmSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DriftAlarmKind {
    TempoDrift,
    ExcessiveJitter,
    ClockTimeout,
    OutlierSpike,
    UnlockEvent,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftAlarm {
    pub kind: DriftAlarmKind,
    pub severity: DriftAlarmSeverity,
    pub timestamp_us: u64,
    pub observed_value: f64,
    pub threshold_value: f64,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiClockEvent {
    TimingClock,
    Start,
    Continue,
    Stop,
    SongPositionPointer(u16),
    ActiveSensing,
    SystemReset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalPosition {
    pub total_ticks: u64,
    pub bar: u64,
    pub beat: u32,
    pub tick_in_beat: u8,
    pub sixteenth: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllConfig {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub initial_bpm: f64,
    pub reference_bpm: f64,
    pub proportional_gain: f64,
    pub integral_gain: f64,
    pub jitter_window: usize,
    pub lock_tolerance_us: f64,
    pub lock_confirm_pulses: u32,
    pub drift_warn_bpm: f64,
    pub drift_crit_bpm: f64,
    pub jitter_warn_us: f64,
    pub jitter_crit_us: f64,
    pub stale_timeout_us: u64,
    pub outlier_reject_factor: f64,
    pub beats_per_bar: u32,
    pub integral_limit_us: f64,
}

impl Default for PllConfig {
    fn default() -> Self {
        Self {
            min_bpm: 20.0,
            max_bpm: 300.0,
            initial_bpm: 120.0,
            reference_bpm: 120.0,
            proportional_gain: 0.25,
            integral_gain: 0.02,
            jitter_window: 24,
            lock_tolerance_us: 1500.0,
            lock_confirm_pulses: 6,
            drift_warn_bpm: 0.5,
            drift_crit_bpm: 2.0,
            jitter_warn_us: 2000.0,
            jitter_crit_us: 6000.0,
            stale_timeout_us: 500_000,
            outlier_reject_factor: 2.5,
            beats_per_bar: DEFAULT_BEATS_PER_BAR,
            integral_limit_us: 50_000.0,
        }
    }
}

impl PllConfig {
    pub fn validate(&self) -> Result<(), ClockPllError> {
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || !self.initial_bpm.is_finite()
            || !self.reference_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.min_bpm >= self.max_bpm
            || self.initial_bpm < self.min_bpm
            || self.initial_bpm > self.max_bpm
            || self.reference_bpm < self.min_bpm
            || self.reference_bpm > self.max_bpm
        {
            return Err(ClockPllError::InvalidBpmRange);
        }
        if !self.proportional_gain.is_finite()
            || !self.integral_gain.is_finite()
            || self.proportional_gain <= 0.0
            || self.proportional_gain > 1.0
            || self.integral_gain < 0.0
            || self.integral_gain > 1.0
        {
            return Err(ClockPllError::InvalidGain);
        }
        if self.jitter_window == 0 {
            return Err(ClockPllError::InvalidWindowSize);
        }
        if self.beats_per_bar == 0 {
            return Err(ClockPllError::InvalidBeatsPerBar);
        }
        if !self.lock_tolerance_us.is_finite()
            || self.lock_tolerance_us <= 0.0
            || self.lock_confirm_pulses == 0
            || !self.drift_warn_bpm.is_finite()
            || !self.drift_crit_bpm.is_finite()
            || self.drift_warn_bpm <= 0.0
            || self.drift_warn_bpm >= self.drift_crit_bpm
            || !self.jitter_warn_us.is_finite()
            || !self.jitter_crit_us.is_finite()
            || self.jitter_warn_us <= 0.0
            || self.jitter_warn_us >= self.jitter_crit_us
            || self.stale_timeout_us == 0
            || !self.outlier_reject_factor.is_finite()
            || self.outlier_reject_factor <= 1.0
            || !self.integral_limit_us.is_finite()
            || self.integral_limit_us <= 0.0
        {
            return Err(ClockPllError::InvalidThreshold);
        }
        Ok(())
    }
}

pub fn bpm_to_period_us(bpm: f64) -> Result<f64, ClockPllError> {
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(ClockPllError::InvalidBpmRange);
    }
    Ok(US_PER_TICK_AT_1_BPM / bpm)
}

pub fn period_us_to_bpm(period_us: f64) -> Result<f64, ClockPllError> {
    if !period_us.is_finite() || period_us <= 0.0 {
        return Err(ClockPllError::InvalidThreshold);
    }
    Ok(US_PER_TICK_AT_1_BPM / period_us)
}

pub fn samples_to_us(samples: u64, sample_rate_hz: f64) -> Result<u64, ClockPllError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(ClockPllError::InvalidSampleRate);
    }
    let us = (samples as f64) * 1_000_000.0 / sample_rate_hz;
    if !us.is_finite() || us < 0.0 {
        return Err(ClockPllError::InvalidSampleRate);
    }
    Ok(us.round() as u64)
}

pub fn decode_realtime_message(bytes: &[u8]) -> Result<MidiClockEvent, ClockPllError> {
    let status = match bytes.first() {
        Some(value) => *value,
        None => {
            return Err(ClockPllError::TruncatedMessage {
                expected: 1,
                actual: 0,
            });
        }
    };
    match status {
        STATUS_TIMING_CLOCK => Ok(MidiClockEvent::TimingClock),
        STATUS_START => Ok(MidiClockEvent::Start),
        STATUS_CONTINUE => Ok(MidiClockEvent::Continue),
        STATUS_STOP => Ok(MidiClockEvent::Stop),
        STATUS_ACTIVE_SENSING => Ok(MidiClockEvent::ActiveSensing),
        STATUS_SYSTEM_RESET => Ok(MidiClockEvent::SystemReset),
        STATUS_SONG_POSITION => {
            if bytes.len() < 3 {
                return Err(ClockPllError::TruncatedMessage {
                    expected: 3,
                    actual: bytes.len(),
                });
            }
            let lsb = bytes[1];
            let msb = bytes[2];
            if lsb > 0x7F {
                return Err(ClockPllError::InvalidDataByte { byte: lsb });
            }
            if msb > 0x7F {
                return Err(ClockPllError::InvalidDataByte { byte: msb });
            }
            let value = u16::from(lsb) | (u16::from(msb) << 7);
            if value > MAX_SPP_VALUE {
                return Err(ClockPllError::InvalidSongPosition { value });
            }
            Ok(MidiClockEvent::SongPositionPointer(value))
        }
        other => Err(ClockPllError::InvalidStatusByte { byte: other }),
    }
}

pub fn ticks_to_musical_position(
    total_ticks: u64,
    beats_per_bar: u32,
) -> Result<MusicalPosition, ClockPllError> {
    if beats_per_bar == 0 {
        return Err(ClockPllError::InvalidBeatsPerBar);
    }
    let total_beats = total_ticks / PPQ;
    let tick_in_beat = (total_ticks % PPQ) as u8;
    let bar = total_beats / u64::from(beats_per_bar);
    let beat = (total_beats % u64::from(beats_per_bar)) as u32;
    let sixteenth = total_ticks / TICKS_PER_SPP_BEAT;
    Ok(MusicalPosition {
        total_ticks,
        bar,
        beat,
        tick_in_beat,
        sixteenth,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockStepReport {
    pub event: MidiClockEvent,
    pub transport_state: TransportState,
    pub lock_state: PllLockState,
    pub estimated_bpm: f64,
    pub filtered_period_us: f64,
    pub phase_error_us: f64,
    pub jitter_rms_us: f64,
    pub drift_bpm: f64,
    pub position: MusicalPosition,
    pub alarms: Vec<DriftAlarm>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockPllSnapshot {
    pub transport_state: TransportState,
    pub lock_state: PllLockState,
    pub estimated_bpm: f64,
    pub reference_bpm: f64,
    pub filtered_period_us: f64,
    pub last_phase_error_us: f64,
    pub jitter_mean_abs_us: f64,
    pub jitter_rms_us: f64,
    pub jitter_peak_us: f64,
    pub drift_bpm: f64,
    pub drift_ppm: f64,
    pub total_pulses: u64,
    pub outlier_count: u64,
    pub position: MusicalPosition,
    pub active_alarms: BTreeSet<DriftAlarmKind>,
    pub alarm_counts: BTreeMap<DriftAlarmKind, u64>,
    pub state_ticks: BTreeMap<TransportState, u64>,
}

#[derive(Debug, Clone)]
pub struct MidiClockPll {
    config: PllConfig,
    transport_state: TransportState,
    lock_state: PllLockState,
    total_ticks: u64,
    total_pulses: u64,
    outlier_count: u64,
    last_pulse_us: Option<u64>,
    filtered_period_us: f64,
    min_period_us: f64,
    max_period_us: f64,
    integral_error_us: f64,
    last_phase_error_us: f64,
    consecutive_in_tolerance: u32,
    jitter_samples_us: VecDeque<f64>,
    active_alarms: BTreeSet<DriftAlarmKind>,
    alarm_counts: BTreeMap<DriftAlarmKind, u64>,
    state_ticks: BTreeMap<TransportState, u64>,
}

impl MidiClockPll {
    pub fn new(config: PllConfig) -> Result<Self, ClockPllError> {
        config.validate()?;
        let filtered_period_us = bpm_to_period_us(config.initial_bpm)?;
        let min_period_us = bpm_to_period_us(config.max_bpm)?;
        let max_period_us = bpm_to_period_us(config.min_bpm)?;
        Ok(Self {
            config,
            transport_state: TransportState::Idle,
            lock_state: PllLockState::Unlocked,
            total_ticks: 0,
            total_pulses: 0,
            outlier_count: 0,
            last_pulse_us: None,
            filtered_period_us,
            min_period_us,
            max_period_us,
            integral_error_us: 0.0,
            last_phase_error_us: 0.0,
            consecutive_in_tolerance: 0,
            jitter_samples_us: VecDeque::new(),
            active_alarms: BTreeSet::new(),
            alarm_counts: BTreeMap::new(),
            state_ticks: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &PllConfig {
        &self.config
    }

    pub fn set_reference_bpm(&mut self, bpm: f64) -> Result<(), ClockPllError> {
        if !bpm.is_finite() || bpm < self.config.min_bpm || bpm > self.config.max_bpm {
            return Err(ClockPllError::InvalidBpmRange);
        }
        self.config.reference_bpm = bpm;
        Ok(())
    }

    pub fn estimated_bpm(&self) -> f64 {
        US_PER_TICK_AT_1_BPM / self.filtered_period_us
    }

    pub fn transport_state(&self) -> TransportState {
        self.transport_state
    }

    pub fn lock_state(&self) -> PllLockState {
        self.lock_state
    }

    pub fn active_alarms(&self) -> &BTreeSet<DriftAlarmKind> {
        &self.active_alarms
    }

    pub fn alarm_counts(&self) -> &BTreeMap<DriftAlarmKind, u64> {
        &self.alarm_counts
    }

    pub fn drift_ppm(&self) -> f64 {
        let drift_bpm = self.estimated_bpm() - self.config.reference_bpm;
        (drift_bpm / self.config.reference_bpm) * 1_000_000.0
    }

    pub fn require_locked(&self) -> Result<f64, ClockPllError> {
        if self.lock_state != PllLockState::Locked {
            return Err(ClockPllError::ClockNotLocked);
        }
        Ok(self.estimated_bpm())
    }

    pub fn jitter_stats_us(&self) -> (f64, f64, f64) {
        if self.jitter_samples_us.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let mut sum_abs = 0.0;
        let mut sum_sq = 0.0;
        let mut peak = 0.0_f64;
        for sample in &self.jitter_samples_us {
            let abs_val = sample.abs();
            sum_abs += abs_val;
            sum_sq += sample * sample;
            if abs_val > peak {
                peak = abs_val;
            }
        }
        let count = self.jitter_samples_us.len() as f64;
        (sum_abs / count, (sum_sq / count).sqrt(), peak)
    }

    pub fn reset(&mut self) {
        self.transport_state = TransportState::Idle;
        self.lock_state = PllLockState::Unlocked;
        self.total_ticks = 0;
        self.total_pulses = 0;
        self.outlier_count = 0;
        self.last_pulse_us = None;
        self.filtered_period_us = US_PER_TICK_AT_1_BPM / self.config.initial_bpm;
        self.integral_error_us = 0.0;
        self.last_phase_error_us = 0.0;
        self.consecutive_in_tolerance = 0;
        self.jitter_samples_us.clear();
        self.active_alarms.clear();
        self.alarm_counts.clear();
        self.state_ticks.clear();
    }

    fn record_alarm(&mut self, alarm: DriftAlarm, alarms: &mut Vec<DriftAlarm>) {
        self.active_alarms.insert(alarm.kind);
        let counter = self.alarm_counts.entry(alarm.kind).or_insert(0);
        *counter += 1;
        alarms.push(alarm);
    }

    fn push_jitter_sample(&mut self, error_us: f64) {
        if self.jitter_samples_us.len() >= self.config.jitter_window {
            self.jitter_samples_us.pop_front();
        }
        self.jitter_samples_us.push_back(error_us);
    }

    pub fn process_bytes(
        &mut self,
        bytes: &[u8],
        timestamp_us: u64,
    ) -> Result<ClockStepReport, ClockPllError> {
        let event = decode_realtime_message(bytes)?;
        self.process_event(event, timestamp_us)
    }

    pub fn process_event(
        &mut self,
        event: MidiClockEvent,
        timestamp_us: u64,
    ) -> Result<ClockStepReport, ClockPllError> {
        let mut alarms = Vec::new();
        match event {
            MidiClockEvent::Start => {
                self.total_ticks = 0;
                self.transport_state = TransportState::Playing;
            }
            MidiClockEvent::Continue => match self.transport_state {
                TransportState::Stopped | TransportState::Paused => {
                    self.transport_state = TransportState::Playing;
                }
                TransportState::Playing => {}
                TransportState::Idle => {
                    return Err(ClockPllError::UnexpectedContinueWithoutStop {
                        state: self.transport_state,
                    });
                }
            },
            MidiClockEvent::Stop => {
                if self.transport_state == TransportState::Playing {
                    self.transport_state = TransportState::Stopped;
                }
            }
            MidiClockEvent::SongPositionPointer(value) => {
                if value > MAX_SPP_VALUE {
                    return Err(ClockPllError::InvalidSongPosition { value });
                }
                self.total_ticks = u64::from(value) * TICKS_PER_SPP_BEAT;
                if self.transport_state != TransportState::Playing {
                    self.transport_state = TransportState::Paused;
                }
            }
            MidiClockEvent::ActiveSensing => {}
            MidiClockEvent::SystemReset => {
                self.reset();
            }
            MidiClockEvent::TimingClock => {
                self.handle_timing_clock(timestamp_us, &mut alarms)?;
            }
        }

        let position = ticks_to_musical_position(self.total_ticks, self.config.beats_per_bar)?;
        let (_, jitter_rms_us, _) = self.jitter_stats_us();
        let estimated_bpm = self.estimated_bpm();
        let drift_bpm = estimated_bpm - self.config.reference_bpm;

        Ok(ClockStepReport {
            event,
            transport_state: self.transport_state,
            lock_state: self.lock_state,
            estimated_bpm,
            filtered_period_us: self.filtered_period_us,
            phase_error_us: self.last_phase_error_us,
            jitter_rms_us,
            drift_bpm,
            position,
            alarms,
        })
    }

    fn handle_timing_clock(
        &mut self,
        timestamp_us: u64,
        alarms: &mut Vec<DriftAlarm>,
    ) -> Result<(), ClockPllError> {
        let state_counter = self.state_ticks.entry(self.transport_state).or_insert(0);
        *state_counter += 1;

        if self.transport_state == TransportState::Playing {
            self.total_ticks += 1;
        }
        self.total_pulses += 1;

        let previous_us = match self.last_pulse_us {
            Some(prev) => prev,
            None => {
                self.last_pulse_us = Some(timestamp_us);
                self.lock_state = PllLockState::Acquiring;
                self.active_alarms.remove(&DriftAlarmKind::ClockTimeout);
                return Ok(());
            }
        };

        if timestamp_us <= previous_us {
            return Err(ClockPllError::NonMonotonicTimestamp {
                previous_us,
                current_us: timestamp_us,
            });
        }

        self.active_alarms.remove(&DriftAlarmKind::ClockTimeout);
        let raw_dt_us = (timestamp_us - previous_us) as f64;
        self.last_pulse_us = Some(timestamp_us);

        let expected = self.filtered_period_us;
        let max_allowed_dt = expected * self.config.outlier_reject_factor;
        let min_allowed_dt = expected / self.config.outlier_reject_factor;
        let effective_dt_us = if raw_dt_us > max_allowed_dt || raw_dt_us < min_allowed_dt {
            self.outlier_count += 1;
            self.record_alarm(
                DriftAlarm {
                    kind: DriftAlarmKind::OutlierSpike,
                    severity: DriftAlarmSeverity::Warning,
                    timestamp_us,
                    observed_value: raw_dt_us,
                    threshold_value: max_allowed_dt,
                    message: format!(
                        "检测到异常时钟间隔抖动：{raw_dt_us:.1} 微秒（预期 {expected:.1} 微秒）"
                    ),
                },
                alarms,
            );
            raw_dt_us.clamp(min_allowed_dt, max_allowed_dt)
        } else {
            self.active_alarms.remove(&DriftAlarmKind::OutlierSpike);
            raw_dt_us
        };

        let phase_error = effective_dt_us - expected;
        self.last_phase_error_us = phase_error;
        self.push_jitter_sample(raw_dt_us - expected);

        self.integral_error_us = (self.integral_error_us + phase_error).clamp(
            -self.config.integral_limit_us,
            self.config.integral_limit_us,
        );

        let correction = self.config.proportional_gain * phase_error
            + self.config.integral_gain * self.integral_error_us;
        self.filtered_period_us =
            (expected + correction).clamp(self.min_period_us, self.max_period_us);

        if phase_error.abs() <= self.config.lock_tolerance_us {
            self.consecutive_in_tolerance = self.consecutive_in_tolerance.saturating_add(1);
            if self.consecutive_in_tolerance >= self.config.lock_confirm_pulses {
                self.lock_state = PllLockState::Locked;
                self.active_alarms.remove(&DriftAlarmKind::UnlockEvent);
            } else if self.lock_state != PllLockState::Locked {
                self.lock_state = PllLockState::Acquiring;
            }
        } else {
            let was_locked = self.lock_state == PllLockState::Locked;
            self.consecutive_in_tolerance = 0;
            self.lock_state = PllLockState::Acquiring;
            if was_locked {
                self.record_alarm(
                    DriftAlarm {
                        kind: DriftAlarmKind::UnlockEvent,
                        severity: DriftAlarmSeverity::Warning,
                        timestamp_us,
                        observed_value: phase_error.abs(),
                        threshold_value: self.config.lock_tolerance_us,
                        message: format!("PLL 相位误差超限失锁：{:.1} 微秒", phase_error.abs()),
                    },
                    alarms,
                );
            }
        }

        let estimated_bpm = self.estimated_bpm();
        let abs_drift = (estimated_bpm - self.config.reference_bpm).abs();
        if abs_drift >= self.config.drift_crit_bpm {
            self.record_alarm(
                DriftAlarm {
                    kind: DriftAlarmKind::TempoDrift,
                    severity: DriftAlarmSeverity::Critical,
                    timestamp_us,
                    observed_value: abs_drift,
                    threshold_value: self.config.drift_crit_bpm,
                    message: format!("严重速度漂移：当前偏差 {abs_drift:.3} BPM"),
                },
                alarms,
            );
        } else if abs_drift >= self.config.drift_warn_bpm {
            self.record_alarm(
                DriftAlarm {
                    kind: DriftAlarmKind::TempoDrift,
                    severity: DriftAlarmSeverity::Warning,
                    timestamp_us,
                    observed_value: abs_drift,
                    threshold_value: self.config.drift_warn_bpm,
                    message: format!("速度漂移告警：当前偏差 {abs_drift:.3} BPM"),
                },
                alarms,
            );
        } else {
            self.active_alarms.remove(&DriftAlarmKind::TempoDrift);
        }

        let (_, rms_jitter, _) = self.jitter_stats_us();
        if rms_jitter >= self.config.jitter_crit_us {
            self.record_alarm(
                DriftAlarm {
                    kind: DriftAlarmKind::ExcessiveJitter,
                    severity: DriftAlarmSeverity::Critical,
                    timestamp_us,
                    observed_value: rms_jitter,
                    threshold_value: self.config.jitter_crit_us,
                    message: format!("严重时钟抖动：均方根抖动 {rms_jitter:.1} 微秒"),
                },
                alarms,
            );
        } else if rms_jitter >= self.config.jitter_warn_us {
            self.record_alarm(
                DriftAlarm {
                    kind: DriftAlarmKind::ExcessiveJitter,
                    severity: DriftAlarmSeverity::Warning,
                    timestamp_us,
                    observed_value: rms_jitter,
                    threshold_value: self.config.jitter_warn_us,
                    message: format!("时钟抖动告警：均方根抖动 {rms_jitter:.1} 微秒"),
                },
                alarms,
            );
        } else {
            self.active_alarms.remove(&DriftAlarmKind::ExcessiveJitter);
        }

        Ok(())
    }

    pub fn check_timeout(&mut self, now_us: u64) -> Vec<DriftAlarm> {
        let mut alarms = Vec::new();
        let last_us = match self.last_pulse_us {
            Some(value) => value,
            None => return alarms,
        };
        if now_us < last_us {
            return alarms;
        }
        let elapsed = now_us - last_us;
        if elapsed > self.config.stale_timeout_us {
            self.lock_state = PllLockState::Holdover;
            self.consecutive_in_tolerance = 0;
            self.record_alarm(
                DriftAlarm {
                    kind: DriftAlarmKind::ClockTimeout,
                    severity: DriftAlarmSeverity::Critical,
                    timestamp_us: now_us,
                    observed_value: elapsed as f64,
                    threshold_value: self.config.stale_timeout_us as f64,
                    message: format!("外部 MIDI 时钟超时：{elapsed} 微秒未收到 0xF8 脉冲"),
                },
                &mut alarms,
            );
        }
        alarms
    }

    pub fn snapshot(&self) -> Result<ClockPllSnapshot, ClockPllError> {
        let (jitter_mean_abs_us, jitter_rms_us, jitter_peak_us) = self.jitter_stats_us();
        let estimated_bpm = self.estimated_bpm();
        let drift_bpm = estimated_bpm - self.config.reference_bpm;
        let position = ticks_to_musical_position(self.total_ticks, self.config.beats_per_bar)?;
        Ok(ClockPllSnapshot {
            transport_state: self.transport_state,
            lock_state: self.lock_state,
            estimated_bpm,
            reference_bpm: self.config.reference_bpm,
            filtered_period_us: self.filtered_period_us,
            last_phase_error_us: self.last_phase_error_us,
            jitter_mean_abs_us,
            jitter_rms_us,
            jitter_peak_us,
            drift_bpm,
            drift_ppm: self.drift_ppm(),
            total_pulses: self.total_pulses,
            outlier_count: self.outlier_count,
            position,
            active_alarms: self.active_alarms.clone(),
            alarm_counts: self.alarm_counts.clone(),
            state_ticks: self.state_ticks.clone(),
        })
    }
}

#[cfg(test)]
mod tests;
