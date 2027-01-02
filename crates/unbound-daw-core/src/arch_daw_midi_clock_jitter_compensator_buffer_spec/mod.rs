use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const MIDI_CLOCKS_PER_QUARTER_NOTE: u64 = 24;
const MIDI_CLOCKS_PER_MIDI_BEAT: u64 = 6;
const MAX_SPP_BEATS: u16 = 16_383;
const NANOS_PER_SECOND: f64 = 1_000_000_000.0;
const NANOS_PER_MINUTE: f64 = 60_000_000_000.0;
const MAD_TO_SIGMA_SCALE: f64 = 1.4826;
const MIN_FINITE_DENOM: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum MidiClockSpecError {
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidBpmRange {
        min_bpm: f64,
        max_bpm: f64,
    },
    InvalidInitialBpm {
        initial_bpm: f64,
        min_bpm: f64,
        max_bpm: f64,
    },
    InvalidLoopParameters {
        bandwidth_hz: f64,
        damping_ratio: f64,
    },
    InvalidJitterFilterConfig {
        reason: String,
    },
    InvalidReorderBufferConfig {
        reason: String,
    },
    InvalidAlarmConfig {
        reason: String,
    },
    InvalidSppDataByte {
        lsb: u8,
        msb: u8,
    },
    InvalidSppBeatValue {
        midi_beats: u16,
    },
    NonMonotonicTimestamp {
        previous_ns: u64,
        incoming_ns: u64,
    },
    InvalidAudioClockAnchor {
        sample_rate_hz: f64,
        clock_ratio: f64,
    },
    InvalidAudioBlock {
        frame_count: u32,
    },
    ReorderBufferFull {
        capacity: usize,
    },
    InvalidTransportTransition {
        current: TransportSyncState,
        action: String,
    },
    InvalidMidiStatusByte {
        status: u8,
    },
}

impl fmt::Display for MidiClockSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率配置无效：{sample_rate_hz} Hz，必须为有限正数")
            }
            Self::InvalidBpmRange { min_bpm, max_bpm } => {
                write!(
                    f,
                    "速度范围配置无效：最小 {min_bpm} BPM，最大 {max_bpm} BPM，必须满足 0 < 最小 < 最大"
                )
            }
            Self::InvalidInitialBpm {
                initial_bpm,
                min_bpm,
                max_bpm,
            } => {
                write!(
                    f,
                    "初始速度 {initial_bpm} BPM 超出允许区间 [{min_bpm}, {max_bpm}]"
                )
            }
            Self::InvalidLoopParameters {
                bandwidth_hz,
                damping_ratio,
            } => {
                write!(
                    f,
                    "二阶锁相环参数无效：环路带宽 {bandwidth_hz} Hz、阻尼比 {damping_ratio} 均需为有限正数"
                )
            }
            Self::InvalidJitterFilterConfig { reason } => {
                write!(f, "抖动离群滤波器配置无效：{reason}")
            }
            Self::InvalidReorderBufferConfig { reason } => {
                write!(f, "时间戳重排缓冲队列配置无效：{reason}")
            }
            Self::InvalidAlarmConfig { reason } => {
                write!(f, "失锁告警配置无效：{reason}")
            }
            Self::InvalidSppDataByte { lsb, msb } => {
                write!(
                    f,
                    "歌曲位置指针数据字节无效：低位 0x{lsb:02X}、高位 0x{msb:02X} 必须均小于 0x80"
                )
            }
            Self::InvalidSppBeatValue { midi_beats } => {
                write!(
                    f,
                    "歌曲位置指针拍数超出 14 位上限：{midi_beats}，最大允许 {MAX_SPP_BEATS}"
                )
            }
            Self::NonMonotonicTimestamp {
                previous_ns,
                incoming_ns,
            } => {
                write!(
                    f,
                    "外部时钟时间戳出现倒退：当前 {incoming_ns} 纳秒早于上次 {previous_ns} 纳秒"
                )
            }
            Self::InvalidAudioClockAnchor {
                sample_rate_hz,
                clock_ratio,
            } => {
                write!(
                    f,
                    "音频采样时钟锚点参数无效：采样率 {sample_rate_hz} Hz，时钟倍率 {clock_ratio}"
                )
            }
            Self::InvalidAudioBlock { frame_count } => {
                write!(f, "音频回调块长度无效：{frame_count} 帧，必须大于 0")
            }
            Self::ReorderBufferFull { capacity } => {
                write!(
                    f,
                    "时间戳重排缓冲队列已满，当前容量上限为 {capacity} 条事件"
                )
            }
            Self::InvalidTransportTransition { current, action } => {
                write!(
                    f,
                    "走带同步状态转换非法：当前状态 {current:?} 不支持执行{action}"
                )
            }
            Self::InvalidMidiStatusByte { status } => {
                write!(f, "未识别或不受支持的实时时钟状态字节：0x{status:02X}")
            }
        }
    }
}

impl Error for MidiClockSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PllLockState {
    Unlocked,
    Acquiring,
    Locked,
    Holdover,
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PulseRejectionKind {
    ClumpedBurst,
    StatisticalOutlier,
    OversizedGap,
    TempoOutOfBounds,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PulseFilterDecision {
    Accepted {
        delta_ns: f64,
    },
    SeededFirstPulse,
    Rejected {
        kind: PulseRejectionKind,
        delta_ns: f64,
        consecutive_outliers: u32,
    },
    ReacquireTriggered {
        delta_ns: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BufferOverflowPolicy {
    RejectIncoming,
    DropOldest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LateArrivalPolicy {
    ClampToBlockStart,
    DropLate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportSyncState {
    Stopped,
    PendingStart,
    PendingContinue { target_spp_beats: u16 },
    Running,
    HoldoverRunning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlarmSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlarmKind {
    ClockTimeoutLoss,
    PhaseErrorThresholdExceeded,
    ExcessiveUsbBurstJitter,
    ReorderBufferOverflow,
    ReorderBufferLateEvents,
    TempoOutOfBounds,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockLockAlarm {
    pub kind: AlarmKind,
    pub severity: AlarmSeverity,
    pub timestamp_ns: u64,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SongPositionPointer {
    midi_beats: u16,
}

impl SongPositionPointer {
    pub fn from_midi_beats(midi_beats: u16) -> Result<Self, MidiClockSpecError> {
        if midi_beats > MAX_SPP_BEATS {
            return Err(MidiClockSpecError::InvalidSppBeatValue { midi_beats });
        }
        Ok(Self { midi_beats })
    }

    pub fn from_midi_bytes(lsb: u8, msb: u8) -> Result<Self, MidiClockSpecError> {
        if lsb >= 0x80 || msb >= 0x80 {
            return Err(MidiClockSpecError::InvalidSppDataByte { lsb, msb });
        }
        let midi_beats = u16::from(lsb) | (u16::from(msb) << 7);
        Self::from_midi_beats(midi_beats)
    }

    pub fn to_midi_bytes(self) -> (u8, u8) {
        let lsb = (self.midi_beats & 0x7F) as u8;
        let msb = ((self.midi_beats >> 7) & 0x7F) as u8;
        (lsb, msb)
    }

    pub fn midi_beats(self) -> u16 {
        self.midi_beats
    }

    pub fn to_clock_pulses(self) -> u64 {
        u64::from(self.midi_beats) * MIDI_CLOCKS_PER_MIDI_BEAT
    }

    pub fn to_quarter_notes(self) -> f64 {
        f64::from(self.midi_beats) / 4.0
    }

    pub fn to_audio_sample(self, bpm: f64, sample_rate_hz: f64) -> Result<f64, MidiClockSpecError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(MidiClockSpecError::InvalidSampleRate { sample_rate_hz });
        }
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(MidiClockSpecError::InvalidInitialBpm {
                initial_bpm: bpm,
                min_bpm: 1.0,
                max_bpm: 999.0,
            });
        }
        let seconds_per_quarter = 60.0 / bpm;
        let total_seconds = self.to_quarter_notes() * seconds_per_quarter;
        Ok(total_seconds * sample_rate_hz)
    }

    pub fn bar_beat_sixteenth(self, beats_per_bar: u16) -> (u16, u16, u16) {
        let bpb = if beats_per_bar == 0 { 4 } else { beats_per_bar };
        let sixteenths_per_bar = bpb.saturating_mul(4).max(1);
        let bar = self.midi_beats / sixteenths_per_bar;
        let rem_sixteenths = self.midi_beats % sixteenths_per_bar;
        let beat = rem_sixteenths / 4;
        let sixteenth = rem_sixteenths % 4;
        (bar + 1, beat + 1, sixteenth + 1)
    }
}

pub fn midi_clocks_per_quarter_note() -> u64 {
    MIDI_CLOCKS_PER_QUARTER_NOTE
}

pub fn midi_clocks_per_midi_beat() -> u64 {
    MIDI_CLOCKS_PER_MIDI_BEAT
}

pub fn bpm_to_pulse_period_ns(bpm: f64) -> f64 {
    NANOS_PER_MINUTE / (bpm * (MIDI_CLOCKS_PER_QUARTER_NOTE as f64))
}

pub fn pulse_period_ns_to_bpm(period_ns: f64) -> f64 {
    if !period_ns.is_finite() || period_ns <= MIN_FINITE_DENOM {
        return 0.0;
    }
    NANOS_PER_MINUTE / (period_ns * (MIDI_CLOCKS_PER_QUARTER_NOTE as f64))
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiClockPllConfig {
    pub initial_bpm: f64,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub loop_bandwidth_hz: f64,
    pub damping_ratio: f64,
    pub phase_lock_threshold_ns: f64,
    pub phase_unlock_threshold_ns: f64,
    pub lock_confirm_pulses: u32,
    pub max_holdover_pulses: u32,
}

impl Default for MidiClockPllConfig {
    fn default() -> Self {
        Self {
            initial_bpm: 120.0,
            min_bpm: 20.0,
            max_bpm: 300.0,
            loop_bandwidth_hz: 1.5,
            damping_ratio: 0.707,
            phase_lock_threshold_ns: 1_500_000.0,
            phase_unlock_threshold_ns: 4_500_000.0,
            lock_confirm_pulses: 12,
            max_holdover_pulses: 6,
        }
    }
}

impl MidiClockPllConfig {
    pub fn validate(&self) -> Result<(), MidiClockSpecError> {
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.min_bpm >= self.max_bpm
        {
            return Err(MidiClockSpecError::InvalidBpmRange {
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        if !self.initial_bpm.is_finite()
            || self.initial_bpm < self.min_bpm
            || self.initial_bpm > self.max_bpm
        {
            return Err(MidiClockSpecError::InvalidInitialBpm {
                initial_bpm: self.initial_bpm,
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        if !self.loop_bandwidth_hz.is_finite()
            || self.loop_bandwidth_hz <= 0.0
            || !self.damping_ratio.is_finite()
            || self.damping_ratio <= 0.0
        {
            return Err(MidiClockSpecError::InvalidLoopParameters {
                bandwidth_hz: self.loop_bandwidth_hz,
                damping_ratio: self.damping_ratio,
            });
        }
        if !self.phase_lock_threshold_ns.is_finite()
            || self.phase_lock_threshold_ns <= 0.0
            || !self.phase_unlock_threshold_ns.is_finite()
            || self.phase_unlock_threshold_ns <= self.phase_lock_threshold_ns
        {
            return Err(MidiClockSpecError::InvalidLoopParameters {
                bandwidth_hz: self.loop_bandwidth_hz,
                damping_ratio: self.damping_ratio,
            });
        }
        if self.lock_confirm_pulses == 0 || self.max_holdover_pulses == 0 {
            return Err(MidiClockSpecError::InvalidLoopParameters {
                bandwidth_hz: self.loop_bandwidth_hz,
                damping_ratio: self.damping_ratio,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllPulseTelemetry {
    pub arrival_ns: u64,
    pub smoothed_pulse_ns: f64,
    pub predicted_next_pulse_ns: f64,
    pub phase_error_ns: f64,
    pub estimated_period_ns: f64,
    pub estimated_bpm: f64,
    pub lock_state: PllLockState,
    pub pulse_index: u64,
}

#[derive(Debug, Clone)]
pub struct SecondOrderMidiClockPll {
    config: MidiClockPllConfig,
    initialized: bool,
    predicted_pulse_ns: f64,
    estimated_period_ns: f64,
    last_phase_error_ns: f64,
    lock_state: PllLockState,
    clean_lock_streak: u32,
    holdover_pulses: u32,
    pulse_count: u64,
}

impl SecondOrderMidiClockPll {
    pub fn new(config: MidiClockPllConfig) -> Result<Self, MidiClockSpecError> {
        config.validate()?;
        let period_ns = bpm_to_pulse_period_ns(config.initial_bpm);
        Ok(Self {
            config,
            initialized: false,
            predicted_pulse_ns: 0.0,
            estimated_period_ns: period_ns,
            last_phase_error_ns: 0.0,
            lock_state: PllLockState::Unlocked,
            clean_lock_streak: 0,
            holdover_pulses: 0,
            pulse_count: 0,
        })
    }

    pub fn reset(&mut self) {
        self.initialized = false;
        self.predicted_pulse_ns = 0.0;
        self.estimated_period_ns = bpm_to_pulse_period_ns(self.config.initial_bpm);
        self.last_phase_error_ns = 0.0;
        self.lock_state = PllLockState::Unlocked;
        self.clean_lock_streak = 0;
        self.holdover_pulses = 0;
        self.pulse_count = 0;
    }

    pub fn reacquire_at(&mut self, arrival_ns: u64, observed_period_ns: f64) -> PllPulseTelemetry {
        let min_period = bpm_to_pulse_period_ns(self.config.max_bpm);
        let max_period = bpm_to_pulse_period_ns(self.config.min_bpm);
        let clamped_period = observed_period_ns.clamp(min_period, max_period);
        self.initialized = true;
        self.estimated_period_ns = clamped_period;
        self.predicted_pulse_ns = (arrival_ns as f64) + clamped_period;
        self.last_phase_error_ns = 0.0;
        self.lock_state = PllLockState::Acquiring;
        self.clean_lock_streak = 1;
        self.holdover_pulses = 0;
        self.pulse_count = self.pulse_count.saturating_add(1);
        PllPulseTelemetry {
            arrival_ns,
            smoothed_pulse_ns: arrival_ns as f64,
            predicted_next_pulse_ns: self.predicted_pulse_ns,
            phase_error_ns: 0.0,
            estimated_period_ns: self.estimated_period_ns,
            estimated_bpm: self.estimated_bpm(),
            lock_state: self.lock_state,
            pulse_index: self.pulse_count,
        }
    }

    pub fn process_pulse(&mut self, arrival_ns: u64) -> PllPulseTelemetry {
        let arrival_f64 = arrival_ns as f64;
        if !self.initialized {
            self.initialized = true;
            self.predicted_pulse_ns = arrival_f64 + self.estimated_period_ns;
            self.last_phase_error_ns = 0.0;
            self.lock_state = PllLockState::Acquiring;
            self.clean_lock_streak = 1;
            self.holdover_pulses = 0;
            self.pulse_count = 1;
            return PllPulseTelemetry {
                arrival_ns,
                smoothed_pulse_ns: arrival_f64,
                predicted_next_pulse_ns: self.predicted_pulse_ns,
                phase_error_ns: 0.0,
                estimated_period_ns: self.estimated_period_ns,
                estimated_bpm: self.estimated_bpm(),
                lock_state: self.lock_state,
                pulse_index: self.pulse_count,
            };
        }

        let phase_error_ns = arrival_f64 - self.predicted_pulse_ns;
        let dt_sec = (self.estimated_period_ns / NANOS_PER_SECOND).max(1e-4);
        let omega_n = 2.0 * std::f64::consts::PI * self.config.loop_bandwidth_hz;
        let zeta = self.config.damping_ratio;
        let alpha = (2.0 * zeta * omega_n * dt_sec).clamp(0.02, 0.85);
        let beta = (omega_n * omega_n * dt_sec * dt_sec).clamp(0.0005, 0.35);

        let smoothed_pulse_ns = self.predicted_pulse_ns + alpha * phase_error_ns;
        let min_period = bpm_to_pulse_period_ns(self.config.max_bpm);
        let max_period = bpm_to_pulse_period_ns(self.config.min_bpm);
        self.estimated_period_ns =
            (self.estimated_period_ns + beta * phase_error_ns).clamp(min_period, max_period);
        self.predicted_pulse_ns = smoothed_pulse_ns + self.estimated_period_ns;
        self.last_phase_error_ns = phase_error_ns;
        self.holdover_pulses = 0;
        self.pulse_count = self.pulse_count.saturating_add(1);

        let abs_err = phase_error_ns.abs();
        if abs_err <= self.config.phase_lock_threshold_ns {
            self.clean_lock_streak = self.clean_lock_streak.saturating_add(1);
            if self.clean_lock_streak >= self.config.lock_confirm_pulses {
                self.lock_state = PllLockState::Locked;
            } else if self.lock_state != PllLockState::Locked {
                self.lock_state = PllLockState::Acquiring;
            }
        } else if abs_err >= self.config.phase_unlock_threshold_ns {
            self.clean_lock_streak = 0;
            self.lock_state = PllLockState::Acquiring;
        } else {
            self.clean_lock_streak = self.clean_lock_streak.saturating_sub(1);
        }

        PllPulseTelemetry {
            arrival_ns,
            smoothed_pulse_ns,
            predicted_next_pulse_ns: self.predicted_pulse_ns,
            phase_error_ns,
            estimated_period_ns: self.estimated_period_ns,
            estimated_bpm: self.estimated_bpm(),
            lock_state: self.lock_state,
            pulse_index: self.pulse_count,
        }
    }

    pub fn advance_holdover_pulse(&mut self) -> PllLockState {
        if !self.initialized {
            self.lock_state = PllLockState::Lost;
            return self.lock_state;
        }
        self.holdover_pulses = self.holdover_pulses.saturating_add(1);
        self.predicted_pulse_ns += self.estimated_period_ns;
        self.clean_lock_streak = 0;
        if self.holdover_pulses > self.config.max_holdover_pulses {
            self.lock_state = PllLockState::Lost;
        } else {
            self.lock_state = PllLockState::Holdover;
        }
        self.lock_state
    }

    pub fn mark_lost(&mut self) {
        self.clean_lock_streak = 0;
        self.lock_state = PllLockState::Lost;
    }

    pub fn estimated_period_ns(&self) -> f64 {
        self.estimated_period_ns
    }

    pub fn estimated_bpm(&self) -> f64 {
        pulse_period_ns_to_bpm(self.estimated_period_ns)
    }

    pub fn predicted_next_pulse_ns(&self) -> f64 {
        self.predicted_pulse_ns
    }

    pub fn last_phase_error_ns(&self) -> f64 {
        self.last_phase_error_ns
    }

    pub fn lock_state(&self) -> PllLockState {
        self.lock_state
    }

    pub fn pulse_count(&self) -> u64 {
        self.pulse_count
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JitterFilterConfig {
    pub window_size: usize,
    pub min_period_ratio: f64,
    pub max_period_ratio: f64,
    pub mad_sigma_threshold: f64,
    pub min_jitter_tolerance_ns: f64,
    pub reacquire_outlier_limit: u32,
}

impl Default for JitterFilterConfig {
    fn default() -> Self {
        Self {
            window_size: 16,
            min_period_ratio: 0.45,
            max_period_ratio: 1.85,
            mad_sigma_threshold: 3.5,
            min_jitter_tolerance_ns: 2_000_000.0,
            reacquire_outlier_limit: 4,
        }
    }
}

impl JitterFilterConfig {
    pub fn validate(&self) -> Result<(), MidiClockSpecError> {
        if self.window_size < 3 || self.window_size > 256 {
            return Err(MidiClockSpecError::InvalidJitterFilterConfig {
                reason: format!("滑窗大小 {} 超出范围 [3, 256]", self.window_size),
            });
        }
        if !self.min_period_ratio.is_finite()
            || !self.max_period_ratio.is_finite()
            || self.min_period_ratio <= 0.0
            || self.min_period_ratio >= 1.0
            || self.max_period_ratio <= 1.0
        {
            return Err(MidiClockSpecError::InvalidJitterFilterConfig {
                reason: "周期比例门限必须满足 0 < min_period_ratio < 1 < max_period_ratio"
                    .to_string(),
            });
        }
        if !self.mad_sigma_threshold.is_finite() || self.mad_sigma_threshold <= 0.0 {
            return Err(MidiClockSpecError::InvalidJitterFilterConfig {
                reason: "中位绝对偏差倍阈值必须为有限正数".to_string(),
            });
        }
        if !self.min_jitter_tolerance_ns.is_finite() || self.min_jitter_tolerance_ns < 0.0 {
            return Err(MidiClockSpecError::InvalidJitterFilterConfig {
                reason: "最小抖动容差必须为非负有限数".to_string(),
            });
        }
        if self.reacquire_outlier_limit == 0 {
            return Err(MidiClockSpecError::InvalidJitterFilterConfig {
                reason: "触发重锁的连续离群次数上限必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JitterWindowStats {
    pub sample_count: usize,
    pub median_delta_ns: f64,
    pub mad_ns: f64,
    pub robust_sigma_ns: f64,
    pub peak_jitter_ns: f64,
    pub rms_jitter_ns: f64,
    pub accepted_pulses: u64,
    pub rejected_pulses: u64,
    pub rejection_counts: BTreeMap<PulseRejectionKind, u64>,
    pub consecutive_outliers: u32,
}

#[derive(Debug, Clone)]
pub struct UsbBurstJitterFilter {
    config: JitterFilterConfig,
    last_accepted_ns: Option<u64>,
    last_seen_ns: Option<u64>,
    recent_deltas_ns: VecDeque<f64>,
    accepted_pulses: u64,
    rejected_pulses: u64,
    rejection_counts: BTreeMap<PulseRejectionKind, u64>,
    consecutive_outliers: u32,
    peak_jitter_ns: f64,
    squared_jitter_sum_ns2: f64,
}

impl UsbBurstJitterFilter {
    pub fn new(config: JitterFilterConfig) -> Result<Self, MidiClockSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            last_accepted_ns: None,
            last_seen_ns: None,
            recent_deltas_ns: VecDeque::new(),
            accepted_pulses: 0,
            rejected_pulses: 0,
            rejection_counts: BTreeMap::new(),
            consecutive_outliers: 0,
            peak_jitter_ns: 0.0,
            squared_jitter_sum_ns2: 0.0,
        })
    }

    pub fn reset(&mut self) {
        self.last_accepted_ns = None;
        self.last_seen_ns = None;
        self.recent_deltas_ns.clear();
        self.accepted_pulses = 0;
        self.rejected_pulses = 0;
        self.rejection_counts.clear();
        self.consecutive_outliers = 0;
        self.peak_jitter_ns = 0.0;
        self.squared_jitter_sum_ns2 = 0.0;
    }

    pub fn evaluate_pulse(
        &mut self,
        arrival_ns: u64,
        reference_period_ns: f64,
        min_period_ns: f64,
        max_period_ns: f64,
    ) -> Result<PulseFilterDecision, MidiClockSpecError> {
        if let Some(prev_seen) = self.last_seen_ns {
            if arrival_ns < prev_seen {
                return Err(MidiClockSpecError::NonMonotonicTimestamp {
                    previous_ns: prev_seen,
                    incoming_ns: arrival_ns,
                });
            }
        }
        self.last_seen_ns = Some(arrival_ns);

        let Some(prev_accepted) = self.last_accepted_ns else {
            self.last_accepted_ns = Some(arrival_ns);
            self.accepted_pulses = self.accepted_pulses.saturating_add(1);
            return Ok(PulseFilterDecision::SeededFirstPulse);
        };

        let delta_ns = (arrival_ns - prev_accepted) as f64;
        let baseline_ns = match self.compute_median() {
            Some(median) => median,
            None => reference_period_ns.max(1.0),
        };

        if delta_ns < baseline_ns * self.config.min_period_ratio {
            return Ok(self.record_rejection(PulseRejectionKind::ClumpedBurst, delta_ns));
        }

        if delta_ns > baseline_ns * self.config.max_period_ratio {
            self.last_accepted_ns = Some(arrival_ns);
            return Ok(self.record_rejection(PulseRejectionKind::OversizedGap, delta_ns));
        }

        if delta_ns < min_period_ns || delta_ns > max_period_ns {
            return Ok(self.record_rejection(PulseRejectionKind::TempoOutOfBounds, delta_ns));
        }

        if self.recent_deltas_ns.len() >= 4 {
            let (median, mad) = self.compute_median_and_mad();
            let robust_sigma = (mad * MAD_TO_SIGMA_SCALE).max(0.0);
            let tolerance = (robust_sigma * self.config.mad_sigma_threshold)
                .max(self.config.min_jitter_tolerance_ns);
            let deviation = (delta_ns - median).abs();
            if deviation > tolerance {
                self.consecutive_outliers = self.consecutive_outliers.saturating_add(1);
                if self.consecutive_outliers >= self.config.reacquire_outlier_limit {
                    self.recent_deltas_ns.clear();
                    self.push_delta(delta_ns);
                    self.last_accepted_ns = Some(arrival_ns);
                    self.consecutive_outliers = 0;
                    self.accepted_pulses = self.accepted_pulses.saturating_add(1);
                    return Ok(PulseFilterDecision::ReacquireTriggered { delta_ns });
                }
                self.rejected_pulses = self.rejected_pulses.saturating_add(1);
                let count = self
                    .rejection_counts
                    .entry(PulseRejectionKind::StatisticalOutlier)
                    .or_insert(0);
                *count = count.saturating_add(1);
                return Ok(PulseFilterDecision::Rejected {
                    kind: PulseRejectionKind::StatisticalOutlier,
                    delta_ns,
                    consecutive_outliers: self.consecutive_outliers,
                });
            }
        }

        let jitter_ns = (delta_ns - reference_period_ns).abs();
        if jitter_ns > self.peak_jitter_ns {
            self.peak_jitter_ns = jitter_ns;
        }
        self.squared_jitter_sum_ns2 += jitter_ns * jitter_ns;
        self.push_delta(delta_ns);
        self.last_accepted_ns = Some(arrival_ns);
        self.consecutive_outliers = 0;
        self.accepted_pulses = self.accepted_pulses.saturating_add(1);
        Ok(PulseFilterDecision::Accepted { delta_ns })
    }

    pub fn stats(&self) -> JitterWindowStats {
        let (median, mad) = self.compute_median_and_mad();
        let measured_count = self.accepted_pulses.saturating_sub(1);
        let rms = if measured_count > 0 {
            (self.squared_jitter_sum_ns2 / (measured_count as f64)).sqrt()
        } else {
            0.0
        };
        JitterWindowStats {
            sample_count: self.recent_deltas_ns.len(),
            median_delta_ns: median,
            mad_ns: mad,
            robust_sigma_ns: mad * MAD_TO_SIGMA_SCALE,
            peak_jitter_ns: self.peak_jitter_ns,
            rms_jitter_ns: rms,
            accepted_pulses: self.accepted_pulses,
            rejected_pulses: self.rejected_pulses,
            rejection_counts: self.rejection_counts.clone(),
            consecutive_outliers: self.consecutive_outliers,
        }
    }

    fn record_rejection(&mut self, kind: PulseRejectionKind, delta_ns: f64) -> PulseFilterDecision {
        self.rejected_pulses = self.rejected_pulses.saturating_add(1);
        self.consecutive_outliers = self.consecutive_outliers.saturating_add(1);
        let count = self.rejection_counts.entry(kind).or_insert(0);
        *count = count.saturating_add(1);
        PulseFilterDecision::Rejected {
            kind,
            delta_ns,
            consecutive_outliers: self.consecutive_outliers,
        }
    }

    fn push_delta(&mut self, delta_ns: f64) {
        if self.recent_deltas_ns.len() >= self.config.window_size {
            self.recent_deltas_ns.pop_front();
        }
        self.recent_deltas_ns.push_back(delta_ns);
    }

    fn compute_median(&self) -> Option<f64> {
        if self.recent_deltas_ns.is_empty() {
            return None;
        }
        let mut sorted: Vec<f64> = self.recent_deltas_ns.iter().copied().collect();
        sort_f64_slice(&mut sorted);
        Some(median_of_sorted(&sorted))
    }

    fn compute_median_and_mad(&self) -> (f64, f64) {
        if self.recent_deltas_ns.is_empty() {
            return (0.0, 0.0);
        }
        let mut sorted: Vec<f64> = self.recent_deltas_ns.iter().copied().collect();
        sort_f64_slice(&mut sorted);
        let median = median_of_sorted(&sorted);
        let mut abs_devs: Vec<f64> = sorted.iter().map(|v| (v - median).abs()).collect();
        sort_f64_slice(&mut abs_devs);
        let mad = median_of_sorted(&abs_devs);
        (median, mad)
    }
}

fn sort_f64_slice(values: &mut [f64]) {
    values.sort_by(|a, b| a.total_cmp(b));
}

fn median_of_sorted(sorted: &[f64]) -> f64 {
    let len = sorted.len();
    if len == 0 {
        return 0.0;
    }
    if len % 2 == 1 {
        sorted[len / 2]
    } else {
        0.5 * (sorted[len / 2 - 1] + sorted[len / 2])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiEventPayload {
    TimingClock,
    Start,
    Continue,
    Stop,
    SongPositionPointer(SongPositionPointer),
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    NoteOff {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    RawBytes(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimestampedMidiEvent {
    pub arrival_ns: u64,
    pub payload: MidiEventPayload,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledAudioMidiEvent {
    pub sequence_id: u64,
    pub arrival_ns: u64,
    pub target_sample: u64,
    pub sub_sample_offset: f64,
    pub frame_offset_in_block: u32,
    pub was_clamped_late: bool,
    pub payload: MidiEventPayload,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioClockAnchor {
    pub host_time_ns: u64,
    pub audio_sample: u64,
    pub sample_rate_hz: f64,
    pub clock_ratio: f64,
}

impl AudioClockAnchor {
    pub fn new(
        host_time_ns: u64,
        audio_sample: u64,
        sample_rate_hz: f64,
        clock_ratio: f64,
    ) -> Result<Self, MidiClockSpecError> {
        if !sample_rate_hz.is_finite()
            || sample_rate_hz <= 0.0
            || !clock_ratio.is_finite()
            || clock_ratio <= 0.5
            || clock_ratio >= 2.0
        {
            return Err(MidiClockSpecError::InvalidAudioClockAnchor {
                sample_rate_hz,
                clock_ratio,
            });
        }
        Ok(Self {
            host_time_ns,
            audio_sample,
            sample_rate_hz,
            clock_ratio,
        })
    }

    pub fn host_ns_to_sample(&self, host_ns: f64) -> f64 {
        let delta_sec = (host_ns - (self.host_time_ns as f64)) / NANOS_PER_SECOND;
        (self.audio_sample as f64) + delta_sec * self.sample_rate_hz * self.clock_ratio
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReorderBufferConfig {
    pub max_capacity: usize,
    pub compensation_latency_ms: f64,
    pub overflow_policy: BufferOverflowPolicy,
    pub late_policy: LateArrivalPolicy,
}

impl Default for ReorderBufferConfig {
    fn default() -> Self {
        Self {
            max_capacity: 512,
            compensation_latency_ms: 4.0,
            overflow_policy: BufferOverflowPolicy::DropOldest,
            late_policy: LateArrivalPolicy::ClampToBlockStart,
        }
    }
}

impl ReorderBufferConfig {
    pub fn validate(&self) -> Result<(), MidiClockSpecError> {
        if self.max_capacity == 0 {
            return Err(MidiClockSpecError::InvalidReorderBufferConfig {
                reason: "缓冲队列最大容量必须大于 0".to_string(),
            });
        }
        if !self.compensation_latency_ms.is_finite() || self.compensation_latency_ms < 0.0 {
            return Err(MidiClockSpecError::InvalidReorderBufferConfig {
                reason: "前瞻补偿延迟必须为非负有限毫秒数".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReorderBufferMetrics {
    pub queued_count: usize,
    pub total_enqueued: u64,
    pub total_drained: u64,
    pub overflow_dropped_count: u64,
    pub late_clamped_count: u64,
    pub late_dropped_count: u64,
    pub reordered_insertions: u64,
}

#[derive(Debug, Clone)]
pub struct SampleClockReorderBuffer {
    config: ReorderBufferConfig,
    anchor: AudioClockAnchor,
    queue: BTreeMap<(u64, u64), ScheduledAudioMidiEvent>,
    next_sequence_id: u64,
    highest_enqueued_sample: u64,
    total_enqueued: u64,
    total_drained: u64,
    overflow_dropped_count: u64,
    late_clamped_count: u64,
    late_dropped_count: u64,
    reordered_insertions: u64,
}

impl SampleClockReorderBuffer {
    pub fn new(
        config: ReorderBufferConfig,
        anchor: AudioClockAnchor,
    ) -> Result<Self, MidiClockSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            anchor,
            queue: BTreeMap::new(),
            next_sequence_id: 0,
            highest_enqueued_sample: 0,
            total_enqueued: 0,
            total_drained: 0,
            overflow_dropped_count: 0,
            late_clamped_count: 0,
            late_dropped_count: 0,
            reordered_insertions: 0,
        })
    }

    pub fn update_anchor(&mut self, anchor: AudioClockAnchor) {
        self.anchor = anchor;
    }

    pub fn anchor(&self) -> AudioClockAnchor {
        self.anchor
    }

    pub fn compensation_latency_samples(&self) -> f64 {
        (self.config.compensation_latency_ms / 1_000.0) * self.anchor.sample_rate_hz
    }

    pub fn enqueue_event(
        &mut self,
        event: TimestampedMidiEvent,
        smoothed_host_ns: Option<f64>,
        current_block_start_sample: u64,
    ) -> Result<Option<ScheduledAudioMidiEvent>, MidiClockSpecError> {
        let effective_host_ns = match smoothed_host_ns {
            Some(ns) => ns,
            None => event.arrival_ns as f64,
        };
        let mapped_sample_f64 =
            self.anchor.host_ns_to_sample(effective_host_ns) + self.compensation_latency_samples();

        let (target_sample, sub_sample_offset, was_clamped_late) =
            if mapped_sample_f64 < (current_block_start_sample as f64) {
                match self.config.late_policy {
                    LateArrivalPolicy::DropLate => {
                        self.late_dropped_count = self.late_dropped_count.saturating_add(1);
                        return Ok(None);
                    }
                    LateArrivalPolicy::ClampToBlockStart => {
                        self.late_clamped_count = self.late_clamped_count.saturating_add(1);
                        (current_block_start_sample, 0.0, true)
                    }
                }
            } else {
                let floored = mapped_sample_f64.floor().max(0.0);
                let integer_sample = floored as u64;
                let frac = (mapped_sample_f64 - floored).clamp(0.0, 0.999_999);
                (integer_sample, frac, false)
            };

        if self.queue.len() >= self.config.max_capacity {
            match self.config.overflow_policy {
                BufferOverflowPolicy::RejectIncoming => {
                    self.overflow_dropped_count = self.overflow_dropped_count.saturating_add(1);
                    return Err(MidiClockSpecError::ReorderBufferFull {
                        capacity: self.config.max_capacity,
                    });
                }
                BufferOverflowPolicy::DropOldest => {
                    if let Some(oldest_key) = self.queue.keys().next().copied() {
                        self.queue.remove(&oldest_key);
                        self.overflow_dropped_count = self.overflow_dropped_count.saturating_add(1);
                    }
                }
            }
        }

        if self.total_enqueued > 0 && target_sample < self.highest_enqueued_sample {
            self.reordered_insertions = self.reordered_insertions.saturating_add(1);
        } else if target_sample > self.highest_enqueued_sample {
            self.highest_enqueued_sample = target_sample;
        }

        let seq = self.next_sequence_id;
        self.next_sequence_id = self.next_sequence_id.saturating_add(1);
        let scheduled = ScheduledAudioMidiEvent {
            sequence_id: seq,
            arrival_ns: event.arrival_ns,
            target_sample,
            sub_sample_offset,
            frame_offset_in_block: 0,
            was_clamped_late,
            payload: event.payload,
        };
        self.queue.insert((target_sample, seq), scheduled.clone());
        self.total_enqueued = self.total_enqueued.saturating_add(1);
        Ok(Some(scheduled))
    }

    pub fn drain_for_audio_block(
        &mut self,
        block_start_sample: u64,
        block_frame_count: u32,
    ) -> Result<Vec<ScheduledAudioMidiEvent>, MidiClockSpecError> {
        if block_frame_count == 0 {
            return Err(MidiClockSpecError::InvalidAudioBlock {
                frame_count: block_frame_count,
            });
        }
        let block_end_exclusive = block_start_sample.saturating_add(u64::from(block_frame_count));
        let keys_to_drain: Vec<(u64, u64)> = self
            .queue
            .range(..(block_end_exclusive, 0))
            .map(|(k, _)| *k)
            .collect();

        let mut drained = Vec::with_capacity(keys_to_drain.len());
        for key in keys_to_drain {
            if let Some(mut item) = self.queue.remove(&key) {
                if item.target_sample < block_start_sample {
                    match self.config.late_policy {
                        LateArrivalPolicy::DropLate => {
                            self.late_dropped_count = self.late_dropped_count.saturating_add(1);
                            continue;
                        }
                        LateArrivalPolicy::ClampToBlockStart => {
                            item.target_sample = block_start_sample;
                            item.sub_sample_offset = 0.0;
                            item.frame_offset_in_block = 0;
                            item.was_clamped_late = true;
                            self.late_clamped_count = self.late_clamped_count.saturating_add(1);
                        }
                    }
                } else {
                    item.frame_offset_in_block = (item.target_sample - block_start_sample) as u32;
                }
                self.total_drained = self.total_drained.saturating_add(1);
                drained.push(item);
            }
        }
        Ok(drained)
    }

    pub fn clear(&mut self) {
        self.queue.clear();
        self.highest_enqueued_sample = 0;
    }

    pub fn metrics(&self) -> ReorderBufferMetrics {
        ReorderBufferMetrics {
            queued_count: self.queue.len(),
            total_enqueued: self.total_enqueued,
            total_drained: self.total_drained,
            overflow_dropped_count: self.overflow_dropped_count,
            late_clamped_count: self.late_clamped_count,
            late_dropped_count: self.late_dropped_count,
            reordered_insertions: self.reordered_insertions,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SppAlignmentPlan {
    pub spp: SongPositionPointer,
    pub target_pulse_position: u64,
    pub target_audio_sample: f64,
    pub compensated_start_sample: f64,
    pub bar_beat_sixteenth: (u16, u16, u16),
}

#[derive(Debug, Clone)]
pub struct SppContinueAligner {
    state: TransportSyncState,
    current_pulse_position: u64,
    pending_spp: Option<SongPositionPointer>,
    beats_per_bar: u16,
    last_alignment_plan: Option<SppAlignmentPlan>,
}

impl SppContinueAligner {
    pub fn new(beats_per_bar: u16) -> Self {
        Self {
            state: TransportSyncState::Stopped,
            current_pulse_position: 0,
            pending_spp: None,
            beats_per_bar: if beats_per_bar == 0 { 4 } else { beats_per_bar },
            last_alignment_plan: None,
        }
    }

    pub fn state(&self) -> TransportSyncState {
        self.state
    }

    pub fn current_pulse_position(&self) -> u64 {
        self.current_pulse_position
    }

    pub fn current_spp(&self) -> SongPositionPointer {
        let beats = (self.current_pulse_position / MIDI_CLOCKS_PER_MIDI_BEAT)
            .min(u64::from(MAX_SPP_BEATS)) as u16;
        match SongPositionPointer::from_midi_beats(beats) {
            Ok(spp) => spp,
            Err(_) => SongPositionPointer {
                midi_beats: MAX_SPP_BEATS,
            },
        }
    }

    pub fn last_alignment_plan(&self) -> Option<&SppAlignmentPlan> {
        self.last_alignment_plan.as_ref()
    }

    pub fn on_song_position_pointer(
        &mut self,
        spp: SongPositionPointer,
        bpm: f64,
        sample_rate_hz: f64,
        compensation_latency_samples: f64,
    ) -> Result<SppAlignmentPlan, MidiClockSpecError> {
        let target_audio_sample = spp.to_audio_sample(bpm, sample_rate_hz)?;
        let compensated_start_sample =
            (target_audio_sample + compensation_latency_samples).max(0.0);
        let plan = SppAlignmentPlan {
            spp,
            target_pulse_position: spp.to_clock_pulses(),
            target_audio_sample,
            compensated_start_sample,
            bar_beat_sixteenth: spp.bar_beat_sixteenth(self.beats_per_bar),
        };
        self.pending_spp = Some(spp);
        self.current_pulse_position = plan.target_pulse_position;
        self.last_alignment_plan = Some(plan.clone());
        Ok(plan)
    }

    pub fn on_start(&mut self) -> TransportSyncState {
        self.pending_spp = None;
        self.current_pulse_position = 0;
        self.state = TransportSyncState::PendingStart;
        self.state
    }

    pub fn on_continue(&mut self) -> Result<TransportSyncState, MidiClockSpecError> {
        match self.state {
            TransportSyncState::Running | TransportSyncState::HoldoverRunning => {
                return Err(MidiClockSpecError::InvalidTransportTransition {
                    current: self.state,
                    action: "续播指令".to_string(),
                });
            }
            TransportSyncState::Stopped
            | TransportSyncState::PendingStart
            | TransportSyncState::PendingContinue { .. } => {}
        }
        let target_spp_beats = match self.pending_spp {
            Some(spp) => spp.midi_beats(),
            None => self.current_spp().midi_beats(),
        };
        self.current_pulse_position = u64::from(target_spp_beats) * MIDI_CLOCKS_PER_MIDI_BEAT;
        self.state = TransportSyncState::PendingContinue { target_spp_beats };
        Ok(self.state)
    }

    pub fn on_stop(&mut self) -> TransportSyncState {
        self.state = TransportSyncState::Stopped;
        self.state
    }

    pub fn on_clock_pulse(&mut self, is_holdover: bool) -> (TransportSyncState, u64) {
        match self.state {
            TransportSyncState::PendingStart => {
                self.current_pulse_position = 0;
                self.state = if is_holdover {
                    TransportSyncState::HoldoverRunning
                } else {
                    TransportSyncState::Running
                };
            }
            TransportSyncState::PendingContinue { target_spp_beats } => {
                self.current_pulse_position =
                    u64::from(target_spp_beats) * MIDI_CLOCKS_PER_MIDI_BEAT;
                self.pending_spp = None;
                self.state = if is_holdover {
                    TransportSyncState::HoldoverRunning
                } else {
                    TransportSyncState::Running
                };
            }
            TransportSyncState::Running | TransportSyncState::HoldoverRunning => {
                self.current_pulse_position = self.current_pulse_position.saturating_add(1);
                self.state = if is_holdover {
                    TransportSyncState::HoldoverRunning
                } else {
                    TransportSyncState::Running
                };
            }
            TransportSyncState::Stopped => {}
        }
        (self.state, self.current_pulse_position)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LockAlarmConfig {
    pub clock_timeout_ms: f64,
    pub max_consecutive_jitter_rejections: u32,
    pub max_late_events_before_alarm: u64,
    pub max_history_entries: usize,
}

impl Default for LockAlarmConfig {
    fn default() -> Self {
        Self {
            clock_timeout_ms: 250.0,
            max_consecutive_jitter_rejections: 3,
            max_late_events_before_alarm: 2,
            max_history_entries: 64,
        }
    }
}

impl LockAlarmConfig {
    pub fn validate(&self) -> Result<(), MidiClockSpecError> {
        if !self.clock_timeout_ms.is_finite() || self.clock_timeout_ms <= 0.0 {
            return Err(MidiClockSpecError::InvalidAlarmConfig {
                reason: "时钟失锁超时时间必须为有限正毫秒数".to_string(),
            });
        }
        if self.max_consecutive_jitter_rejections == 0 {
            return Err(MidiClockSpecError::InvalidAlarmConfig {
                reason: "抖动告警连续剔除阈值必须大于 0".to_string(),
            });
        }
        if self.max_history_entries == 0 {
            return Err(MidiClockSpecError::InvalidAlarmConfig {
                reason: "告警历史最大记录数必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct AlarmTracker {
    config: LockAlarmConfig,
    active_alarms: BTreeSet<AlarmKind>,
    history: VecDeque<ClockLockAlarm>,
}

impl AlarmTracker {
    pub fn new(config: LockAlarmConfig) -> Result<Self, MidiClockSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            active_alarms: BTreeSet::new(),
            history: VecDeque::new(),
        })
    }

    pub fn raise(
        &mut self,
        kind: AlarmKind,
        severity: AlarmSeverity,
        timestamp_ns: u64,
        detail: String,
    ) {
        self.active_alarms.insert(kind);
        if self.history.len() >= self.config.max_history_entries {
            self.history.pop_front();
        }
        self.history.push_back(ClockLockAlarm {
            kind,
            severity,
            timestamp_ns,
            detail,
        });
    }

    pub fn clear(&mut self, kind: AlarmKind) {
        self.active_alarms.remove(&kind);
    }

    pub fn active_alarms(&self) -> &BTreeSet<AlarmKind> {
        &self.active_alarms
    }

    pub fn history(&self) -> Vec<ClockLockAlarm> {
        self.history.iter().cloned().collect()
    }

    pub fn timeout_ns(&self) -> u64 {
        (self.config.clock_timeout_ms * 1_000_000.0) as u64
    }

    pub fn max_consecutive_jitter_rejections(&self) -> u32 {
        self.config.max_consecutive_jitter_rejections
    }

    pub fn max_late_events_before_alarm(&self) -> u64 {
        self.config.max_late_events_before_alarm
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiClockCompensatorConfig {
    pub pll: MidiClockPllConfig,
    pub jitter_filter: JitterFilterConfig,
    pub reorder_buffer: ReorderBufferConfig,
    pub alarm: LockAlarmConfig,
    pub beats_per_bar: u16,
}

impl Default for MidiClockCompensatorConfig {
    fn default() -> Self {
        Self {
            pll: MidiClockPllConfig::default(),
            jitter_filter: JitterFilterConfig::default(),
            reorder_buffer: ReorderBufferConfig::default(),
            alarm: LockAlarmConfig::default(),
            beats_per_bar: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineDiagnosticSnapshot {
    pub lock_state: PllLockState,
    pub transport_state: TransportSyncState,
    pub estimated_bpm: f64,
    pub estimated_period_ns: f64,
    pub last_phase_error_ns: f64,
    pub current_pulse_position: u64,
    pub current_spp: SongPositionPointer,
    pub jitter_stats: JitterWindowStats,
    pub buffer_metrics: ReorderBufferMetrics,
    pub active_alarms: BTreeSet<AlarmKind>,
}

#[derive(Debug, Clone)]
pub struct MidiClockCompensatorEngine {
    config: MidiClockCompensatorConfig,
    pll: SecondOrderMidiClockPll,
    jitter_filter: UsbBurstJitterFilter,
    reorder_buffer: SampleClockReorderBuffer,
    spp_aligner: SppContinueAligner,
    alarm_tracker: AlarmTracker,
    last_valid_clock_ns: Option<u64>,
}

impl MidiClockCompensatorEngine {
    pub fn new(
        config: MidiClockCompensatorConfig,
        anchor: AudioClockAnchor,
    ) -> Result<Self, MidiClockSpecError> {
        let pll = SecondOrderMidiClockPll::new(config.pll.clone())?;
        let jitter_filter = UsbBurstJitterFilter::new(config.jitter_filter.clone())?;
        let reorder_buffer = SampleClockReorderBuffer::new(config.reorder_buffer.clone(), anchor)?;
        let spp_aligner = SppContinueAligner::new(config.beats_per_bar);
        let alarm_tracker = AlarmTracker::new(config.alarm.clone())?;
        Ok(Self {
            config,
            pll,
            jitter_filter,
            reorder_buffer,
            spp_aligner,
            alarm_tracker,
            last_valid_clock_ns: None,
        })
    }

    pub fn update_audio_clock_anchor(&mut self, anchor: AudioClockAnchor) {
        self.reorder_buffer.update_anchor(anchor);
    }

    pub fn ingest_midi_event(
        &mut self,
        event: TimestampedMidiEvent,
        current_block_start_sample: u64,
    ) -> Result<Option<ScheduledAudioMidiEvent>, MidiClockSpecError> {
        match event.payload {
            MidiEventPayload::TimingClock => {
                self.handle_timing_clock(event.arrival_ns, current_block_start_sample)
            }
            MidiEventPayload::Start => {
                self.spp_aligner.on_start();
                self.enqueue_with_alarm_check(event, None, current_block_start_sample)
            }
            MidiEventPayload::Continue => {
                self.spp_aligner.on_continue()?;
                self.enqueue_with_alarm_check(event, None, current_block_start_sample)
            }
            MidiEventPayload::Stop => {
                self.spp_aligner.on_stop();
                self.enqueue_with_alarm_check(event, None, current_block_start_sample)
            }
            MidiEventPayload::SongPositionPointer(spp) => {
                let sample_rate_hz = self.reorder_buffer.anchor().sample_rate_hz;
                let latency_samples = self.reorder_buffer.compensation_latency_samples();
                self.spp_aligner.on_song_position_pointer(
                    spp,
                    self.pll.estimated_bpm(),
                    sample_rate_hz,
                    latency_samples,
                )?;
                self.enqueue_with_alarm_check(event, None, current_block_start_sample)
            }
            MidiEventPayload::NoteOn { .. }
            | MidiEventPayload::NoteOff { .. }
            | MidiEventPayload::ControlChange { .. }
            | MidiEventPayload::RawBytes(_) => {
                self.enqueue_with_alarm_check(event, None, current_block_start_sample)
            }
        }
    }

    pub fn parse_realtime_status_byte(status: u8) -> Result<MidiEventPayload, MidiClockSpecError> {
        match status {
            0xF8 => Ok(MidiEventPayload::TimingClock),
            0xFA => Ok(MidiEventPayload::Start),
            0xFB => Ok(MidiEventPayload::Continue),
            0xFC => Ok(MidiEventPayload::Stop),
            _ => Err(MidiClockSpecError::InvalidMidiStatusByte { status }),
        }
    }

    pub fn poll_watchdog(&mut self, now_ns: u64) -> PllLockState {
        let Some(last_clock_ns) = self.last_valid_clock_ns else {
            return self.pll.lock_state();
        };
        if now_ns <= last_clock_ns {
            return self.pll.lock_state();
        }
        let elapsed_ns = now_ns - last_clock_ns;
        let timeout_ns = self.alarm_tracker.timeout_ns();
        let period_ns = self.pll.estimated_period_ns().max(1.0);
        if elapsed_ns >= timeout_ns {
            self.pll.mark_lost();
            self.alarm_tracker.raise(
                AlarmKind::ClockTimeoutLoss,
                AlarmSeverity::Critical,
                now_ns,
                format!(
                    "外部 24 PPQN 时钟脉冲超时失锁：已持续 {:.2} 毫秒未收到有效脉冲",
                    (elapsed_ns as f64) / 1_000_000.0
                ),
            );
            return self.pll.lock_state();
        }
        if (elapsed_ns as f64) >= period_ns * 1.8 {
            let state = self.pll.advance_holdover_pulse();
            if state == PllLockState::Lost {
                self.alarm_tracker.raise(
                    AlarmKind::ClockTimeoutLoss,
                    AlarmSeverity::Critical,
                    now_ns,
                    "外部时钟保持模式已超过最大允许丢脉冲数，触发失锁告警".to_string(),
                );
            } else {
                self.spp_aligner.on_clock_pulse(true);
            }
            return state;
        }
        self.pll.lock_state()
    }

    pub fn drain_audio_block(
        &mut self,
        block_start_sample: u64,
        block_frame_count: u32,
    ) -> Result<Vec<ScheduledAudioMidiEvent>, MidiClockSpecError> {
        let drained = self
            .reorder_buffer
            .drain_for_audio_block(block_start_sample, block_frame_count)?;
        let alarm_ts = match self.last_valid_clock_ns {
            Some(ts) => ts,
            None => 0,
        };
        self.check_late_event_alarm(alarm_ts);
        Ok(drained)
    }

    pub fn diagnostic_snapshot(&self) -> EngineDiagnosticSnapshot {
        EngineDiagnosticSnapshot {
            lock_state: self.pll.lock_state(),
            transport_state: self.spp_aligner.state(),
            estimated_bpm: self.pll.estimated_bpm(),
            estimated_period_ns: self.pll.estimated_period_ns(),
            last_phase_error_ns: self.pll.last_phase_error_ns(),
            current_pulse_position: self.spp_aligner.current_pulse_position(),
            current_spp: self.spp_aligner.current_spp(),
            jitter_stats: self.jitter_filter.stats(),
            buffer_metrics: self.reorder_buffer.metrics(),
            active_alarms: self.alarm_tracker.active_alarms().clone(),
        }
    }

    pub fn alarm_history(&self) -> Vec<ClockLockAlarm> {
        self.alarm_tracker.history()
    }

    pub fn last_spp_alignment_plan(&self) -> Option<&SppAlignmentPlan> {
        self.spp_aligner.last_alignment_plan()
    }

    fn handle_timing_clock(
        &mut self,
        arrival_ns: u64,
        current_block_start_sample: u64,
    ) -> Result<Option<ScheduledAudioMidiEvent>, MidiClockSpecError> {
        let min_period = bpm_to_pulse_period_ns(self.config.pll.max_bpm);
        let max_period = bpm_to_pulse_period_ns(self.config.pll.min_bpm);
        let decision = self.jitter_filter.evaluate_pulse(
            arrival_ns,
            self.pll.estimated_period_ns(),
            min_period,
            max_period,
        )?;

        match decision {
            PulseFilterDecision::SeededFirstPulse | PulseFilterDecision::Accepted { .. } => {
                let telemetry = self.pll.process_pulse(arrival_ns);
                self.last_valid_clock_ns = Some(arrival_ns);
                self.spp_aligner.on_clock_pulse(false);
                self.update_pll_alarms(&telemetry);
                let event = TimestampedMidiEvent {
                    arrival_ns,
                    payload: MidiEventPayload::TimingClock,
                };
                self.enqueue_with_alarm_check(
                    event,
                    Some(telemetry.smoothed_pulse_ns),
                    current_block_start_sample,
                )
            }
            PulseFilterDecision::ReacquireTriggered { delta_ns } => {
                let telemetry = self.pll.reacquire_at(arrival_ns, delta_ns);
                self.last_valid_clock_ns = Some(arrival_ns);
                self.spp_aligner.on_clock_pulse(false);
                self.alarm_tracker.clear(AlarmKind::ClockTimeoutLoss);
                self.alarm_tracker.raise(
                    AlarmKind::PhaseErrorThresholdExceeded,
                    AlarmSeverity::Warning,
                    arrival_ns,
                    format!(
                        "检测到连续时钟突变，已重新捕获外部速度 {:.2} BPM",
                        telemetry.estimated_bpm
                    ),
                );
                let event = TimestampedMidiEvent {
                    arrival_ns,
                    payload: MidiEventPayload::TimingClock,
                };
                self.enqueue_with_alarm_check(
                    event,
                    Some(telemetry.smoothed_pulse_ns),
                    current_block_start_sample,
                )
            }
            PulseFilterDecision::Rejected {
                kind,
                consecutive_outliers,
                ..
            } => {
                if kind == PulseRejectionKind::TempoOutOfBounds {
                    self.alarm_tracker.raise(
                        AlarmKind::TempoOutOfBounds,
                        AlarmSeverity::Warning,
                        arrival_ns,
                        "外部时钟脉冲间隔超出允许速度范围，已剔除该异常脉冲".to_string(),
                    );
                }
                if consecutive_outliers >= self.alarm_tracker.max_consecutive_jitter_rejections() {
                    self.alarm_tracker.raise(
                        AlarmKind::ExcessiveUsbBurstJitter,
                        AlarmSeverity::Warning,
                        arrival_ns,
                        format!(
                            "连续剔除 {consecutive_outliers} 个 USB 突发抖动或离群脉冲，外部时钟链路不稳定"
                        ),
                    );
                }
                if kind == PulseRejectionKind::OversizedGap {
                    let state = self.pll.advance_holdover_pulse();
                    if state == PllLockState::Lost {
                        self.alarm_tracker.raise(
                            AlarmKind::ClockTimeoutLoss,
                            AlarmSeverity::Critical,
                            arrival_ns,
                            "外部时钟出现过大间隔缺口，锁相环进入失锁状态".to_string(),
                        );
                    }
                }
                Ok(None)
            }
        }
    }

    fn update_pll_alarms(&mut self, telemetry: &PllPulseTelemetry) {
        if telemetry.lock_state == PllLockState::Locked {
            self.alarm_tracker.clear(AlarmKind::ClockTimeoutLoss);
            self.alarm_tracker
                .clear(AlarmKind::PhaseErrorThresholdExceeded);
            self.alarm_tracker.clear(AlarmKind::ExcessiveUsbBurstJitter);
            self.alarm_tracker.clear(AlarmKind::TempoOutOfBounds);
        } else if telemetry.phase_error_ns.abs() >= self.config.pll.phase_unlock_threshold_ns {
            self.alarm_tracker.raise(
                AlarmKind::PhaseErrorThresholdExceeded,
                AlarmSeverity::Warning,
                telemetry.arrival_ns,
                format!(
                    "二阶锁相环相位误差超限：当前偏差 {:.2} 毫秒",
                    telemetry.phase_error_ns / 1_000_000.0
                ),
            );
        }
    }

    fn enqueue_with_alarm_check(
        &mut self,
        event: TimestampedMidiEvent,
        smoothed_host_ns: Option<f64>,
        current_block_start_sample: u64,
    ) -> Result<Option<ScheduledAudioMidiEvent>, MidiClockSpecError> {
        let arrival_ns = event.arrival_ns;
        let before_overflow = self.reorder_buffer.metrics().overflow_dropped_count;
        let result =
            self.reorder_buffer
                .enqueue_event(event, smoothed_host_ns, current_block_start_sample);
        match result {
            Ok(scheduled) => {
                let after_overflow = self.reorder_buffer.metrics().overflow_dropped_count;
                if after_overflow > before_overflow {
                    self.alarm_tracker.raise(
                        AlarmKind::ReorderBufferOverflow,
                        AlarmSeverity::Warning,
                        arrival_ns,
                        "时间戳重排缓冲队列达到容量上限，已丢弃最旧事件".to_string(),
                    );
                }
                self.check_late_event_alarm(arrival_ns);
                Ok(scheduled)
            }
            Err(err) => {
                if matches!(err, MidiClockSpecError::ReorderBufferFull { .. }) {
                    self.alarm_tracker.raise(
                        AlarmKind::ReorderBufferOverflow,
                        AlarmSeverity::Warning,
                        arrival_ns,
                        "时间戳重排缓冲队列已满，拒绝新入队事件".to_string(),
                    );
                }
                Err(err)
            }
        }
    }

    fn check_late_event_alarm(&mut self, timestamp_ns: u64) {
        let metrics = self.reorder_buffer.metrics();
        let total_late = metrics
            .late_clamped_count
            .saturating_add(metrics.late_dropped_count);
        if total_late >= self.alarm_tracker.max_late_events_before_alarm() {
            self.alarm_tracker.raise(
                AlarmKind::ReorderBufferLateEvents,
                AlarmSeverity::Warning,
                timestamp_ns,
                format!("检测到 {total_late} 次迟到事件超出前瞻补偿窗口，建议增大重排缓冲延迟"),
            );
        }
    }
}

#[cfg(test)]
mod tests;
