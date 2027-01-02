use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const MIDI_CLOCK_BYTE: u8 = 0xF8;
const MIDI_START_BYTE: u8 = 0xFA;
const MIDI_CONTINUE_BYTE: u8 = 0xFB;
const MIDI_STOP_BYTE: u8 = 0xFC;
const NANOS_PER_MINUTE: f64 = 60_000_000_000.0;
const NANOS_PER_MILLISECOND: f64 = 1_000_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockMessageKind {
    ClockF8,
    StartFa,
    ContinueFb,
    StopFc,
    Ignore,
}

impl ClockMessageKind {
    pub fn from_byte(byte: u8) -> Self {
        match byte {
            MIDI_CLOCK_BYTE => Self::ClockF8,
            MIDI_START_BYTE => Self::StartFa,
            MIDI_CONTINUE_BYTE => Self::ContinueFb,
            MIDI_STOP_BYTE => Self::StopFc,
            _ => Self::Ignore,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PllLockState {
    Idle,
    Acquiring,
    Locked,
    Holdover,
    Unlocked,
}

impl PllLockState {
    pub fn as_key(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Acquiring => "acquiring",
            Self::Locked => "locked",
            Self::Holdover => "holdover",
            Self::Unlocked => "unlocked",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PllError {
    InvalidPpqn(u32),
    InvalidBpmRange { min_bpm: f64, max_bpm: f64 },
    InvalidGain { name: &'static str, value: f64 },
    InvalidRatio { name: &'static str, value: f64 },
    InvalidThreshold { name: &'static str, value: u32 },
    InvalidWindowSize(usize),
    InvalidSampleRate(f64),
    NonMonotonicTimestamp { previous_ns: u64, current_ns: u64 },
    InvalidInitialBpm(f64),
    ZeroInterval,
}

impl fmt::Display for PllError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpqn(v) => write!(f, "无效的每四分音符脉冲数：{v}（有效范围 1..=960）"),
            Self::InvalidBpmRange { min_bpm, max_bpm } => {
                write!(f, "无效的 BPM 范围：{min_bpm}..={max_bpm}")
            }
            Self::InvalidGain { name, value } => {
                write!(
                    f,
                    "无效的环路增益参数 {name}：{value}（必须为有限且大于 0 的数值）"
                )
            }
            Self::InvalidRatio { name, value } => {
                write!(
                    f,
                    "无效的比例阈值参数 {name}：{value}（必须为有限且大于 0 的数值）"
                )
            }
            Self::InvalidThreshold { name, value } => {
                write!(f, "无效的计数阈值参数 {name}：{value}（必须大于 0）")
            }
            Self::InvalidWindowSize(v) => {
                write!(f, "无效的抖动统计窗口长度：{v}（必须大于等于 2）")
            }
            Self::InvalidSampleRate(v) => {
                write!(f, "无效的采样率：{v}（必须为有限且大于 0 的数值）")
            }
            Self::NonMonotonicTimestamp {
                previous_ns,
                current_ns,
            } => {
                write!(
                    f,
                    "时钟时间戳非单调递增：前值 {previous_ns} ns，当前 {current_ns} ns"
                )
            }
            Self::InvalidInitialBpm(v) => {
                write!(f, "无效的初始 BPM：{v}（必须位于允许范围内且为有限数值）")
            }
            Self::ZeroInterval => write!(f, "脉冲间隔必须大于 0 纳秒"),
        }
    }
}

impl std::error::Error for PllError {}

#[derive(Debug, Clone, PartialEq)]
pub struct PllConfig {
    pub ppqn: u32,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub initial_bpm: f64,
    pub proportional_gain: f64,
    pub integral_gain: f64,
    pub jitter_clamp_ratio: f64,
    pub outlier_reject_ratio: f64,
    pub consecutive_outlier_resync: u32,
    pub lock_error_tolerance_bpm: f64,
    pub lock_jitter_tolerance_ms: f64,
    pub lock_confirm_pulses: u32,
    pub unlock_confirm_pulses: u32,
    pub sample_rate_hz: f64,
    pub stats_window_size: usize,
    pub pulses_per_bar: u32,
}

impl Default for PllConfig {
    fn default() -> Self {
        Self {
            ppqn: 24,
            min_bpm: 20.0,
            max_bpm: 400.0,
            initial_bpm: 120.0,
            proportional_gain: 0.28,
            integral_gain: 0.04,
            jitter_clamp_ratio: 0.20,
            outlier_reject_ratio: 0.35,
            consecutive_outlier_resync: 4,
            lock_error_tolerance_bpm: 0.35,
            lock_jitter_tolerance_ms: 2.0,
            lock_confirm_pulses: 12,
            unlock_confirm_pulses: 6,
            sample_rate_hz: 48_000.0,
            stats_window_size: 24,
            pulses_per_bar: 96,
        }
    }
}

impl PllConfig {
    pub fn validate(&self) -> Result<(), PllError> {
        if self.ppqn == 0 || self.ppqn > 960 {
            return Err(PllError::InvalidPpqn(self.ppqn));
        }
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.max_bpm <= self.min_bpm
        {
            return Err(PllError::InvalidBpmRange {
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        if !self.initial_bpm.is_finite()
            || self.initial_bpm < self.min_bpm
            || self.initial_bpm > self.max_bpm
        {
            return Err(PllError::InvalidInitialBpm(self.initial_bpm));
        }
        if !self.proportional_gain.is_finite()
            || self.proportional_gain <= 0.0
            || self.proportional_gain > 1.0
        {
            return Err(PllError::InvalidGain {
                name: "proportional_gain",
                value: self.proportional_gain,
            });
        }
        if !self.integral_gain.is_finite() || self.integral_gain <= 0.0 || self.integral_gain > 1.0
        {
            return Err(PllError::InvalidGain {
                name: "integral_gain",
                value: self.integral_gain,
            });
        }
        if !self.jitter_clamp_ratio.is_finite() || self.jitter_clamp_ratio <= 0.0 {
            return Err(PllError::InvalidRatio {
                name: "jitter_clamp_ratio",
                value: self.jitter_clamp_ratio,
            });
        }
        if !self.outlier_reject_ratio.is_finite()
            || self.outlier_reject_ratio <= self.jitter_clamp_ratio
        {
            return Err(PllError::InvalidRatio {
                name: "outlier_reject_ratio",
                value: self.outlier_reject_ratio,
            });
        }
        if self.consecutive_outlier_resync == 0 {
            return Err(PllError::InvalidThreshold {
                name: "consecutive_outlier_resync",
                value: self.consecutive_outlier_resync,
            });
        }
        if !self.lock_error_tolerance_bpm.is_finite() || self.lock_error_tolerance_bpm <= 0.0 {
            return Err(PllError::InvalidRatio {
                name: "lock_error_tolerance_bpm",
                value: self.lock_error_tolerance_bpm,
            });
        }
        if !self.lock_jitter_tolerance_ms.is_finite() || self.lock_jitter_tolerance_ms <= 0.0 {
            return Err(PllError::InvalidRatio {
                name: "lock_jitter_tolerance_ms",
                value: self.lock_jitter_tolerance_ms,
            });
        }
        if self.lock_confirm_pulses == 0 {
            return Err(PllError::InvalidThreshold {
                name: "lock_confirm_pulses",
                value: self.lock_confirm_pulses,
            });
        }
        if self.unlock_confirm_pulses == 0 {
            return Err(PllError::InvalidThreshold {
                name: "unlock_confirm_pulses",
                value: self.unlock_confirm_pulses,
            });
        }
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(PllError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.stats_window_size < 2 {
            return Err(PllError::InvalidWindowSize(self.stats_window_size));
        }
        if self.pulses_per_bar == 0 {
            return Err(PllError::InvalidThreshold {
                name: "pulses_per_bar",
                value: self.pulses_per_bar,
            });
        }
        Ok(())
    }

    pub fn bpm_to_period_ns(&self, bpm: f64) -> Result<f64, PllError> {
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(PllError::InvalidInitialBpm(bpm));
        }
        Ok(NANOS_PER_MINUTE / (bpm * f64::from(self.ppqn)))
    }

    pub fn period_ns_to_bpm(&self, period_ns: f64) -> Result<f64, PllError> {
        if !period_ns.is_finite() || period_ns <= 0.0 {
            return Err(PllError::ZeroInterval);
        }
        Ok(NANOS_PER_MINUTE / (period_ns * f64::from(self.ppqn)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JitterMetrics {
    pub mean_error_ms: f64,
    pub rms_jitter_ms: f64,
    pub max_abs_jitter_ms: f64,
    pub peak_to_peak_ms: f64,
    pub sample_count: usize,
}

impl Default for JitterMetrics {
    fn default() -> Self {
        Self {
            mean_error_ms: 0.0,
            rms_jitter_ms: 0.0,
            max_abs_jitter_ms: 0.0,
            peak_to_peak_ms: 0.0,
            sample_count: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllSnapshot {
    pub state: PllLockState,
    pub running: bool,
    pub raw_bpm: f64,
    pub smoothed_bpm: f64,
    pub period_ns: f64,
    pub period_samples: f64,
    pub phase_error_ns: f64,
    pub phase_error_ms: f64,
    pub pulse_index: u64,
    pub accepted_pulses: u64,
    pub rejected_outliers: u64,
    pub resync_count: u64,
    pub lock_progress: f64,
    pub beat_position: f64,
    pub bar_position: f64,
    pub jitter: JitterMetrics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiClockEvent {
    pub timestamp_ns: u64,
    pub byte: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchAuditReport {
    pub total_events: u64,
    pub clock_pulses: u64,
    pub start_events: u64,
    pub continue_events: u64,
    pub stop_events: u64,
    pub ignored_events: u64,
    pub rejected_outliers: u64,
    pub resync_count: u64,
    pub locked_ratio: f64,
    pub final_state: PllLockState,
    pub final_smoothed_bpm: f64,
    pub jitter: JitterMetrics,
    pub state_transitions: BTreeMap<String, u64>,
    pub anomaly_tags: BTreeSet<String>,
}

pub struct MidiClockPll {
    config: PllConfig,
    state: PllLockState,
    running: bool,
    last_timestamp_ns: Option<u64>,
    predicted_next_ns: Option<f64>,
    raw_bpm: f64,
    smoothed_bpm: f64,
    period_ns: f64,
    integrator_ns: f64,
    phase_error_ns: f64,
    pulse_index: u64,
    accepted_pulses: u64,
    rejected_outliers: u64,
    resync_count: u64,
    consecutive_outliers: u32,
    consecutive_in_lock: u32,
    consecutive_out_of_lock: u32,
    error_window_ms: VecDeque<f64>,
    state_transitions: BTreeMap<String, u64>,
    anomaly_tags: BTreeSet<String>,
}

impl MidiClockPll {
    pub fn new(config: PllConfig) -> Result<Self, PllError> {
        config.validate()?;
        let period_ns = config.bpm_to_period_ns(config.initial_bpm)?;
        let mut transitions = BTreeMap::new();
        transitions.insert(PllLockState::Idle.as_key().to_string(), 1);
        Ok(Self {
            raw_bpm: config.initial_bpm,
            smoothed_bpm: config.initial_bpm,
            period_ns,
            integrator_ns: 0.0,
            phase_error_ns: 0.0,
            state: PllLockState::Idle,
            running: false,
            last_timestamp_ns: None,
            predicted_next_ns: None,
            pulse_index: 0,
            accepted_pulses: 0,
            rejected_outliers: 0,
            resync_count: 0,
            consecutive_outliers: 0,
            consecutive_in_lock: 0,
            consecutive_out_of_lock: 0,
            error_window_ms: VecDeque::with_capacity(config.stats_window_size),
            state_transitions: transitions,
            anomaly_tags: BTreeSet::new(),
            config,
        })
    }

    pub fn with_default_config() -> Self {
        let cfg = PllConfig::default();
        let period_ns = NANOS_PER_MINUTE / (cfg.initial_bpm * f64::from(cfg.ppqn));
        let mut transitions = BTreeMap::new();
        transitions.insert(PllLockState::Idle.as_key().to_string(), 1);
        Self {
            raw_bpm: cfg.initial_bpm,
            smoothed_bpm: cfg.initial_bpm,
            period_ns,
            integrator_ns: 0.0,
            phase_error_ns: 0.0,
            state: PllLockState::Idle,
            running: false,
            last_timestamp_ns: None,
            predicted_next_ns: None,
            pulse_index: 0,
            accepted_pulses: 0,
            rejected_outliers: 0,
            resync_count: 0,
            consecutive_outliers: 0,
            consecutive_in_lock: 0,
            consecutive_out_of_lock: 0,
            error_window_ms: VecDeque::with_capacity(cfg.stats_window_size),
            state_transitions: transitions,
            anomaly_tags: BTreeSet::new(),
            config: cfg,
        }
    }

    pub fn config(&self) -> &PllConfig {
        &self.config
    }

    pub fn state(&self) -> PllLockState {
        self.state
    }

    pub fn smoothed_bpm(&self) -> f64 {
        self.smoothed_bpm
    }

    pub fn predicted_next_pulse_ns(&self) -> Option<u64> {
        self.predicted_next_ns.map(|v| v.max(0.0).round() as u64)
    }

    pub fn state_history_counts(&self) -> &BTreeMap<String, u64> {
        &self.state_transitions
    }

    pub fn anomaly_tags(&self) -> &BTreeSet<String> {
        &self.anomaly_tags
    }

    pub fn reset(&mut self) {
        self.state = PllLockState::Idle;
        self.running = false;
        self.last_timestamp_ns = None;
        self.predicted_next_ns = None;
        self.raw_bpm = self.config.initial_bpm;
        self.smoothed_bpm = self.config.initial_bpm;
        self.period_ns = NANOS_PER_MINUTE / (self.config.initial_bpm * f64::from(self.config.ppqn));
        self.integrator_ns = 0.0;
        self.phase_error_ns = 0.0;
        self.pulse_index = 0;
        self.accepted_pulses = 0;
        self.rejected_outliers = 0;
        self.resync_count = 0;
        self.consecutive_outliers = 0;
        self.consecutive_in_lock = 0;
        self.consecutive_out_of_lock = 0;
        self.error_window_ms.clear();
        self.state_transitions.clear();
        self.state_transitions
            .insert(PllLockState::Idle.as_key().to_string(), 1);
        self.anomaly_tags.clear();
    }

    fn transition_to(&mut self, next: PllLockState) {
        if self.state != next {
            self.state = next;
            let counter = self
                .state_transitions
                .entry(next.as_key().to_string())
                .or_insert(0);
            *counter += 1;
        }
    }

    fn clamp_bpm(&self, bpm: f64) -> f64 {
        bpm.clamp(self.config.min_bpm, self.config.max_bpm)
    }

    fn compute_jitter(&self) -> JitterMetrics {
        let count = self.error_window_ms.len();
        if count == 0 {
            return JitterMetrics::default();
        }
        let mut sum = 0.0;
        let mut sum_sq = 0.0;
        let mut max_abs = 0.0_f64;
        let mut min_val = f64::INFINITY;
        let mut max_val = f64::NEG_INFINITY;
        for &err in &self.error_window_ms {
            sum += err;
            sum_sq += err * err;
            let abs_err = err.abs();
            if abs_err > max_abs {
                max_abs = abs_err;
            }
            if err < min_val {
                min_val = err;
            }
            if err > max_val {
                max_val = err;
            }
        }
        let n = count as f64;
        JitterMetrics {
            mean_error_ms: sum / n,
            rms_jitter_ms: (sum_sq / n).sqrt(),
            max_abs_jitter_ms: max_abs,
            peak_to_peak_ms: (max_val - min_val).max(0.0),
            sample_count: count,
        }
    }

    fn push_error_sample(&mut self, error_ms: f64) {
        if self.error_window_ms.len() == self.config.stats_window_size {
            self.error_window_ms.pop_front();
        }
        self.error_window_ms.push_back(error_ms);
    }

    pub fn handle_byte(
        &mut self,
        timestamp_ns: u64,
        byte: u8,
    ) -> Result<Option<PllSnapshot>, PllError> {
        match ClockMessageKind::from_byte(byte) {
            ClockMessageKind::ClockF8 => self.process_clock_pulse(timestamp_ns).map(Some),
            ClockMessageKind::StartFa => {
                self.running = true;
                self.pulse_index = 0;
                self.last_timestamp_ns = None;
                self.predicted_next_ns = None;
                self.consecutive_outliers = 0;
                self.consecutive_in_lock = 0;
                self.consecutive_out_of_lock = 0;
                self.transition_to(PllLockState::Acquiring);
                Ok(Some(self.snapshot()))
            }
            ClockMessageKind::ContinueFb => {
                self.running = true;
                self.last_timestamp_ns = None;
                self.predicted_next_ns = None;
                self.transition_to(PllLockState::Acquiring);
                Ok(Some(self.snapshot()))
            }
            ClockMessageKind::StopFc => {
                self.running = false;
                self.last_timestamp_ns = None;
                self.predicted_next_ns = None;
                self.transition_to(PllLockState::Holdover);
                Ok(Some(self.snapshot()))
            }
            ClockMessageKind::Ignore => Ok(None),
        }
    }

    pub fn process_clock_pulse(&mut self, timestamp_ns: u64) -> Result<PllSnapshot, PllError> {
        let Some(prev_ns) = self.last_timestamp_ns else {
            self.last_timestamp_ns = Some(timestamp_ns);
            self.predicted_next_ns = Some(timestamp_ns as f64 + self.period_ns);
            self.pulse_index += 1;
            self.accepted_pulses += 1;
            if self.state == PllLockState::Idle || self.state == PllLockState::Holdover {
                self.transition_to(PllLockState::Acquiring);
            }
            return Ok(self.snapshot());
        };

        if timestamp_ns < prev_ns {
            self.anomaly_tags
                .insert("non_monotonic_timestamp".to_string());
            return Err(PllError::NonMonotonicTimestamp {
                previous_ns: prev_ns,
                current_ns: timestamp_ns,
            });
        }
        let dt_ns = (timestamp_ns - prev_ns) as f64;
        if dt_ns <= 0.0 {
            self.anomaly_tags.insert("zero_interval".to_string());
            return Err(PllError::ZeroInterval);
        }

        self.last_timestamp_ns = Some(timestamp_ns);
        self.pulse_index += 1;

        let raw_bpm_sample = self.clamp_bpm(self.config.period_ns_to_bpm(dt_ns)?);
        self.raw_bpm = raw_bpm_sample;

        let interval_error_ns = dt_ns - self.period_ns;
        let rel_error = interval_error_ns.abs() / self.period_ns;

        if self.accepted_pulses <= 2 {
            self.period_ns = self.config.bpm_to_period_ns(raw_bpm_sample)?;
            self.smoothed_bpm = raw_bpm_sample;
            self.phase_error_ns = 0.0;
            self.integrator_ns = 0.0;
            self.accepted_pulses += 1;
            self.consecutive_outliers = 0;
            self.predicted_next_ns = Some(timestamp_ns as f64 + self.period_ns);
            self.transition_to(PllLockState::Acquiring);
            return Ok(self.snapshot());
        }

        if rel_error > self.config.outlier_reject_ratio {
            self.rejected_outliers += 1;
            self.consecutive_outliers += 1;
            self.anomaly_tags.insert("clock_outlier".to_string());
            if self.consecutive_outliers >= self.config.consecutive_outlier_resync {
                self.period_ns = self.config.bpm_to_period_ns(raw_bpm_sample)?;
                self.smoothed_bpm = raw_bpm_sample;
                self.integrator_ns = 0.0;
                self.phase_error_ns = 0.0;
                self.resync_count += 1;
                self.consecutive_outliers = 0;
                self.consecutive_in_lock = 0;
                self.consecutive_out_of_lock = 0;
                self.error_window_ms.clear();
                self.predicted_next_ns = Some(timestamp_ns as f64 + self.period_ns);
                self.anomaly_tags.insert("pll_resync".to_string());
                self.transition_to(PllLockState::Acquiring);
            } else {
                self.predicted_next_ns = Some(timestamp_ns as f64 + self.period_ns);
            }
            return Ok(self.snapshot());
        }

        self.consecutive_outliers = 0;
        self.accepted_pulses += 1;

        let max_clamp = self.period_ns * self.config.jitter_clamp_ratio;
        let clamped_error_ns = interval_error_ns.clamp(-max_clamp, max_clamp);

        self.phase_error_ns = interval_error_ns;
        self.push_error_sample(interval_error_ns / NANOS_PER_MILLISECOND);

        self.integrator_ns += self.config.integral_gain * clamped_error_ns;
        let adjustment_ns = self.config.proportional_gain * clamped_error_ns + self.integrator_ns;
        let min_period = self.config.bpm_to_period_ns(self.config.max_bpm)?;
        let max_period = self.config.bpm_to_period_ns(self.config.min_bpm)?;
        let next_period_ns = (self.period_ns + adjustment_ns * 0.5).clamp(min_period, max_period);
        self.period_ns = next_period_ns;
        self.integrator_ns *= 0.85;

        self.smoothed_bpm = self.clamp_bpm(self.config.period_ns_to_bpm(self.period_ns)?);
        self.predicted_next_ns = Some(timestamp_ns as f64 + self.period_ns);

        let jitter = self.compute_jitter();
        let mean_period_ns =
            (self.period_ns + jitter.mean_error_ms * NANOS_PER_MILLISECOND).max(1.0);
        let mean_bpm = self.clamp_bpm(self.config.period_ns_to_bpm(mean_period_ns)?);
        let bpm_err = (mean_bpm - self.smoothed_bpm).abs();
        let in_lock_band = bpm_err <= self.config.lock_error_tolerance_bpm
            && jitter.rms_jitter_ms <= self.config.lock_jitter_tolerance_ms;

        if in_lock_band {
            self.consecutive_in_lock += 1;
            self.consecutive_out_of_lock = 0;
            if self.consecutive_in_lock >= self.config.lock_confirm_pulses {
                self.transition_to(PllLockState::Locked);
            } else if self.state != PllLockState::Locked {
                self.transition_to(PllLockState::Acquiring);
            }
        } else {
            self.consecutive_out_of_lock += 1;
            self.consecutive_in_lock = 0;
            if self.state == PllLockState::Locked
                && self.consecutive_out_of_lock >= self.config.unlock_confirm_pulses
            {
                self.transition_to(PllLockState::Unlocked);
            } else if self.state == PllLockState::Idle {
                self.transition_to(PllLockState::Acquiring);
            }
        }

        Ok(self.snapshot())
    }

    pub fn mark_holdover(&mut self, now_ns: u64) -> Result<PllSnapshot, PllError> {
        if let Some(prev_ns) = self.last_timestamp_ns
            && now_ns < prev_ns
        {
            return Err(PllError::NonMonotonicTimestamp {
                previous_ns: prev_ns,
                current_ns: now_ns,
            });
        }
        self.transition_to(PllLockState::Holdover);
        self.anomaly_tags.insert("clock_holdover".to_string());
        Ok(self.snapshot())
    }

    pub fn snapshot(&self) -> PllSnapshot {
        let lock_progress = (f64::from(self.consecutive_in_lock)
            / f64::from(self.config.lock_confirm_pulses))
        .clamp(0.0, 1.0);
        let period_samples = self.period_ns * self.config.sample_rate_hz / 1_000_000_000.0;
        let beat_position = self.pulse_index as f64 / f64::from(self.config.ppqn);
        let bar_position = self.pulse_index as f64 / f64::from(self.config.pulses_per_bar);
        PllSnapshot {
            state: self.state,
            running: self.running,
            raw_bpm: self.raw_bpm,
            smoothed_bpm: self.smoothed_bpm,
            period_ns: self.period_ns,
            period_samples,
            phase_error_ns: self.phase_error_ns,
            phase_error_ms: self.phase_error_ns / NANOS_PER_MILLISECOND,
            pulse_index: self.pulse_index,
            accepted_pulses: self.accepted_pulses,
            rejected_outliers: self.rejected_outliers,
            resync_count: self.resync_count,
            lock_progress,
            beat_position,
            bar_position,
            jitter: self.compute_jitter(),
        }
    }

    pub fn process_batch(
        &mut self,
        events: &[MidiClockEvent],
    ) -> Result<BatchAuditReport, PllError> {
        let mut total_events = 0u64;
        let mut clock_pulses = 0u64;
        let mut start_events = 0u64;
        let mut continue_events = 0u64;
        let mut stop_events = 0u64;
        let mut ignored_events = 0u64;
        let mut locked_pulses = 0u64;

        for event in events {
            total_events += 1;
            match ClockMessageKind::from_byte(event.byte) {
                ClockMessageKind::ClockF8 => clock_pulses += 1,
                ClockMessageKind::StartFa => start_events += 1,
                ClockMessageKind::ContinueFb => continue_events += 1,
                ClockMessageKind::StopFc => stop_events += 1,
                ClockMessageKind::Ignore => ignored_events += 1,
            }
            if let Some(snap) = self.handle_byte(event.timestamp_ns, event.byte)?
                && ClockMessageKind::from_byte(event.byte) == ClockMessageKind::ClockF8
                && snap.state == PllLockState::Locked
            {
                locked_pulses += 1;
            }
        }

        let locked_ratio = if clock_pulses == 0 {
            0.0
        } else {
            locked_pulses as f64 / clock_pulses as f64
        };
        let final_snap = self.snapshot();
        Ok(BatchAuditReport {
            total_events,
            clock_pulses,
            start_events,
            continue_events,
            stop_events,
            ignored_events,
            rejected_outliers: final_snap.rejected_outliers,
            resync_count: final_snap.resync_count,
            locked_ratio,
            final_state: final_snap.state,
            final_smoothed_bpm: final_snap.smoothed_bpm,
            jitter: final_snap.jitter,
            state_transitions: self.state_transitions.clone(),
            anomaly_tags: self.anomaly_tags.clone(),
        })
    }
}

#[cfg(test)]
mod tests;
