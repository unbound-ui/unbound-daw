use std::error::Error;
use std::fmt;

const MIDI_CLOCK_PPQN: u32 = 24;
const MICROS_PER_MINUTE: f64 = 60_000_000.0;
const MIN_ALLOWED_BPM: f64 = 20.0;
const MAX_ALLOWED_BPM: f64 = 300.0;
const MAX_SPP_VALUE: u16 = 16_383;
const PULSES_PER_SPP: u64 = 6;
const MIN_MEDIAN_WINDOW: usize = 3;
const MAX_MEDIAN_WINDOW: usize = 31;
const MIN_SAMPLES_FOR_OUTLIER_CHECK: usize = 3;

pub fn midi_clock_ppqn() -> u32 {
    MIDI_CLOCK_PPQN
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiClockPllError {
    InvalidBpmRange { min_bpm: String, max_bpm: String },
    InvalidInitialBpm(String),
    InvalidGain(&'static str),
    InvalidOutlierRatio(String),
    InvalidOutlierStreak,
    InvalidLockThreshold(String),
    InvalidLockStablePulses,
    InvalidMaxFlywheelPulses,
    InvalidTimeoutUs(u64),
    InvalidSmoothingAlpha(String),
    InvalidMedianWindow(usize),
    NonMonotonicTimestamp { current_us: u64, previous_us: u64 },
    InvalidPulseIntervalUs(u64),
    InvalidPeriodUs(String),
    InvalidBpmValue(String),
    InvalidSppValue(u16),
}

impl fmt::Display for MidiClockPllError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBpmRange { min_bpm, max_bpm } => {
                write!(f, "速度范围无效：最小 {min_bpm} BPM，最大 {max_bpm} BPM")
            }
            Self::InvalidInitialBpm(bpm) => write!(f, "初始速度无效：{bpm} BPM"),
            Self::InvalidGain(name) => write!(f, "锁相环增益参数无效：{name}"),
            Self::InvalidOutlierRatio(ratio) => write!(f, "离群抖动剔除比例无效：{ratio}"),
            Self::InvalidOutlierStreak => write!(f, "连续离群阈值必须大于 0"),
            Self::InvalidLockThreshold(ratio) => write!(f, "锁定误差阈值无效：{ratio}"),
            Self::InvalidLockStablePulses => write!(f, "锁定所需稳定脉冲数必须大于 0"),
            Self::InvalidMaxFlywheelPulses => write!(f, "飞轮维持最大脉冲数必须大于 0"),
            Self::InvalidTimeoutUs(timeout) => write!(f, "失锁超时阈值无效：{timeout} 微秒"),
            Self::InvalidSmoothingAlpha(alpha) => write!(f, "BPM 平滑系数无效：{alpha}"),
            Self::InvalidMedianWindow(len) => {
                write!(
                    f,
                    "中值滤波窗口长度无效：{len}（允许范围 {MIN_MEDIAN_WINDOW}..={MAX_MEDIAN_WINDOW}）"
                )
            }
            Self::NonMonotonicTimestamp {
                current_us,
                previous_us,
            } => {
                write!(
                    f,
                    "时间戳非单调递增：当前 {current_us} 微秒，先前 {previous_us} 微秒"
                )
            }
            Self::InvalidPulseIntervalUs(delta) => write!(f, "脉冲间隔无效：{delta} 微秒"),
            Self::InvalidPeriodUs(period) => write!(f, "时钟周期无效：{period} 微秒"),
            Self::InvalidBpmValue(bpm) => write!(f, "速度值无效：{bpm} BPM"),
            Self::InvalidSppValue(spp) => write!(f, "歌曲位置指针超出范围：{spp}"),
        }
    }
}

impl Error for MidiClockPllError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiRealtimeCommand {
    Clock,
    Start,
    Continue,
    Stop,
    SongPositionPointer(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockLockState {
    Unlocked,
    Acquiring,
    Locked,
    Flywheel,
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockPulseDisposition {
    Accepted,
    OutlierRejected,
    IgnoredStopped,
    Synchronized,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiClockPllConfig {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub initial_bpm: f64,
    pub proportional_gain: f64,
    pub integral_gain: f64,
    pub outlier_ratio_limit: f64,
    pub max_outlier_streak: u32,
    pub lock_error_ratio_limit: f64,
    pub lock_stable_pulses: u32,
    pub max_flywheel_pulses: u32,
    pub timeout_us: u64,
    pub bpm_smoothing_alpha: f64,
    pub median_window_len: usize,
}

impl Default for MidiClockPllConfig {
    fn default() -> Self {
        Self {
            min_bpm: MIN_ALLOWED_BPM,
            max_bpm: MAX_ALLOWED_BPM,
            initial_bpm: 120.0,
            proportional_gain: 0.35,
            integral_gain: 0.08,
            outlier_ratio_limit: 0.35,
            max_outlier_streak: 3,
            lock_error_ratio_limit: 0.08,
            lock_stable_pulses: 6,
            max_flywheel_pulses: 6,
            timeout_us: 500_000,
            bpm_smoothing_alpha: 0.25,
            median_window_len: 5,
        }
    }
}

impl MidiClockPllConfig {
    pub fn validate(&self) -> Result<(), MidiClockPllError> {
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm < MIN_ALLOWED_BPM
            || self.max_bpm > MAX_ALLOWED_BPM
            || self.min_bpm >= self.max_bpm
        {
            return Err(MidiClockPllError::InvalidBpmRange {
                min_bpm: format!("{:.2}", self.min_bpm),
                max_bpm: format!("{:.2}", self.max_bpm),
            });
        }

        if !self.initial_bpm.is_finite()
            || self.initial_bpm < self.min_bpm
            || self.initial_bpm > self.max_bpm
        {
            return Err(MidiClockPllError::InvalidInitialBpm(format!(
                "{:.2}",
                self.initial_bpm
            )));
        }

        if !self.proportional_gain.is_finite()
            || self.proportional_gain <= 0.0
            || self.proportional_gain > 1.0
        {
            return Err(MidiClockPllError::InvalidGain("比例增益 kp"));
        }

        if !self.integral_gain.is_finite() || self.integral_gain < 0.0 || self.integral_gain > 1.0 {
            return Err(MidiClockPllError::InvalidGain("积分增益 ki"));
        }

        if !self.outlier_ratio_limit.is_finite()
            || self.outlier_ratio_limit <= 0.0
            || self.outlier_ratio_limit >= 1.0
        {
            return Err(MidiClockPllError::InvalidOutlierRatio(format!(
                "{:.3}",
                self.outlier_ratio_limit
            )));
        }

        if self.max_outlier_streak == 0 {
            return Err(MidiClockPllError::InvalidOutlierStreak);
        }

        if !self.lock_error_ratio_limit.is_finite()
            || self.lock_error_ratio_limit <= 0.0
            || self.lock_error_ratio_limit >= 1.0
        {
            return Err(MidiClockPllError::InvalidLockThreshold(format!(
                "{:.3}",
                self.lock_error_ratio_limit
            )));
        }

        if self.lock_stable_pulses == 0 {
            return Err(MidiClockPllError::InvalidLockStablePulses);
        }

        if self.max_flywheel_pulses == 0 {
            return Err(MidiClockPllError::InvalidMaxFlywheelPulses);
        }

        if self.timeout_us == 0 {
            return Err(MidiClockPllError::InvalidTimeoutUs(self.timeout_us));
        }

        if !self.bpm_smoothing_alpha.is_finite()
            || self.bpm_smoothing_alpha <= 0.0
            || self.bpm_smoothing_alpha > 1.0
        {
            return Err(MidiClockPllError::InvalidSmoothingAlpha(format!(
                "{:.3}",
                self.bpm_smoothing_alpha
            )));
        }

        if self.median_window_len < MIN_MEDIAN_WINDOW || self.median_window_len > MAX_MEDIAN_WINDOW
        {
            return Err(MidiClockPllError::InvalidMedianWindow(
                self.median_window_len,
            ));
        }

        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockSyncSnapshot {
    pub state: ClockLockState,
    pub running: bool,
    pub pulse_count: u64,
    pub spp_sixteenths: u16,
    pub estimated_period_us: f64,
    pub instant_bpm: f64,
    pub smoothed_bpm: f64,
    pub phase_error_us: f64,
    pub frequency_error_ratio: f64,
    pub integrator_us: f64,
    pub consecutive_outliers: u32,
    pub flywheel_pulses_emitted: u32,
    pub total_outliers_rejected: u64,
    pub last_disposition: ClockPulseDisposition,
    pub last_timestamp_us: Option<u64>,
}

impl ClockSyncSnapshot {
    pub fn bar_beat_position(&self) -> (u64, u32, u32) {
        let ppqn = u64::from(MIDI_CLOCK_PPQN);
        let total_beats = self.pulse_count / ppqn;
        let tick = (self.pulse_count % ppqn) as u32;
        let bar = total_beats / 4 + 1;
        let beat = (total_beats % 4) as u32 + 1;
        (bar, beat, tick)
    }
}

pub fn bpm_to_pulse_period_us(bpm: f64) -> Result<f64, MidiClockPllError> {
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(MidiClockPllError::InvalidBpmValue(format!("{bpm:.2}")));
    }
    Ok(MICROS_PER_MINUTE / (bpm * f64::from(MIDI_CLOCK_PPQN)))
}

pub fn pulse_period_us_to_bpm(period_us: f64) -> Result<f64, MidiClockPllError> {
    if !period_us.is_finite() || period_us <= 0.0 {
        return Err(MidiClockPllError::InvalidPeriodUs(format!(
            "{period_us:.2}"
        )));
    }
    Ok(MICROS_PER_MINUTE / (period_us * f64::from(MIDI_CLOCK_PPQN)))
}

pub fn spp_to_pulses(spp: u16) -> Result<u64, MidiClockPllError> {
    if spp > MAX_SPP_VALUE {
        return Err(MidiClockPllError::InvalidSppValue(spp));
    }
    Ok(u64::from(spp) * PULSES_PER_SPP)
}

pub fn pulses_to_spp(pulses: u64) -> u16 {
    let raw = pulses / PULSES_PER_SPP;
    raw.min(u64::from(MAX_SPP_VALUE)) as u16
}

pub fn compute_median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted.get(mid).copied()
    } else {
        match (sorted.get(mid - 1), sorted.get(mid)) {
            (Some(left), Some(right)) => Some((*left + *right) * 0.5),
            _ => None,
        }
    }
}

pub fn validate_smoothed_bpm(
    bpm: f64,
    min_bpm: f64,
    max_bpm: f64,
) -> Result<f64, MidiClockPllError> {
    if !bpm.is_finite() || bpm < min_bpm || bpm > max_bpm {
        return Err(MidiClockPllError::InvalidBpmValue(format!("{bpm:.2}")));
    }
    Ok(bpm)
}

#[derive(Debug, Clone)]
pub struct MidiClockPll {
    config: MidiClockPllConfig,
    base_period_us: f64,
    min_period_us: f64,
    max_period_us: f64,
    state: ClockLockState,
    running: bool,
    pulse_count: u64,
    last_pulse_us: Option<u64>,
    expected_next_us: Option<f64>,
    estimated_period_us: f64,
    integrator_us: f64,
    smoothed_bpm: f64,
    last_phase_error_us: f64,
    last_freq_error_ratio: f64,
    stable_pulses: u32,
    outlier_streak: u32,
    total_outliers_rejected: u64,
    flywheel_pulses: u32,
    recent_periods: Vec<f64>,
    last_disposition: ClockPulseDisposition,
}

impl MidiClockPll {
    pub fn new(config: MidiClockPllConfig) -> Result<Self, MidiClockPllError> {
        config.validate()?;
        let base_period_us = bpm_to_pulse_period_us(config.initial_bpm)?;
        let min_period_us = bpm_to_pulse_period_us(config.max_bpm)?;
        let max_period_us = bpm_to_pulse_period_us(config.min_bpm)?;
        let initial_bpm = config.initial_bpm;
        let window_len = config.median_window_len;
        Ok(Self {
            config,
            base_period_us,
            min_period_us,
            max_period_us,
            state: ClockLockState::Unlocked,
            running: false,
            pulse_count: 0,
            last_pulse_us: None,
            expected_next_us: None,
            estimated_period_us: base_period_us,
            integrator_us: 0.0,
            smoothed_bpm: initial_bpm,
            last_phase_error_us: 0.0,
            last_freq_error_ratio: 0.0,
            stable_pulses: 0,
            outlier_streak: 0,
            total_outliers_rejected: 0,
            flywheel_pulses: 0,
            recent_periods: Vec::with_capacity(window_len),
            last_disposition: ClockPulseDisposition::Synchronized,
        })
    }

    pub fn config(&self) -> &MidiClockPllConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.state = ClockLockState::Unlocked;
        self.running = false;
        self.pulse_count = 0;
        self.last_pulse_us = None;
        self.expected_next_us = None;
        self.estimated_period_us = self.base_period_us;
        self.integrator_us = 0.0;
        self.smoothed_bpm = self.config.initial_bpm;
        self.last_phase_error_us = 0.0;
        self.last_freq_error_ratio = 0.0;
        self.stable_pulses = 0;
        self.outlier_streak = 0;
        self.total_outliers_rejected = 0;
        self.flywheel_pulses = 0;
        self.recent_periods.clear();
        self.last_disposition = ClockPulseDisposition::Synchronized;
    }

    pub fn handle_command(
        &mut self,
        command: MidiRealtimeCommand,
        timestamp_us: u64,
    ) -> Result<ClockSyncSnapshot, MidiClockPllError> {
        match command {
            MidiRealtimeCommand::Clock => self.process_clock_pulse(timestamp_us),
            MidiRealtimeCommand::Start => {
                self.check_monotonic(timestamp_us)?;
                self.running = true;
                self.pulse_count = 0;
                self.last_pulse_us = Some(timestamp_us);
                self.expected_next_us = Some(timestamp_us as f64 + self.estimated_period_us);
                self.state = ClockLockState::Acquiring;
                self.stable_pulses = 0;
                self.outlier_streak = 0;
                self.flywheel_pulses = 0;
                self.last_disposition = ClockPulseDisposition::Synchronized;
                Ok(self.snapshot())
            }
            MidiRealtimeCommand::Continue => {
                self.check_monotonic(timestamp_us)?;
                self.running = true;
                self.last_pulse_us = Some(timestamp_us);
                self.expected_next_us = Some(timestamp_us as f64 + self.estimated_period_us);
                self.state = ClockLockState::Acquiring;
                self.stable_pulses = 0;
                self.flywheel_pulses = 0;
                self.last_disposition = ClockPulseDisposition::Synchronized;
                Ok(self.snapshot())
            }
            MidiRealtimeCommand::Stop => {
                self.check_monotonic(timestamp_us)?;
                self.running = false;
                self.expected_next_us = None;
                self.flywheel_pulses = 0;
                self.state = ClockLockState::Unlocked;
                self.last_pulse_us = Some(timestamp_us);
                self.last_disposition = ClockPulseDisposition::Synchronized;
                Ok(self.snapshot())
            }
            MidiRealtimeCommand::SongPositionPointer(spp) => {
                self.check_monotonic(timestamp_us)?;
                let target_pulses = spp_to_pulses(spp)?;
                self.pulse_count = target_pulses;
                self.last_pulse_us = Some(timestamp_us);
                if self.running {
                    self.expected_next_us = Some(timestamp_us as f64 + self.estimated_period_us);
                }
                self.last_disposition = ClockPulseDisposition::Synchronized;
                Ok(self.snapshot())
            }
        }
    }

    pub fn process_clock_pulse(
        &mut self,
        timestamp_us: u64,
    ) -> Result<ClockSyncSnapshot, MidiClockPllError> {
        self.check_monotonic(timestamp_us)?;
        if !self.running {
            self.last_pulse_us = Some(timestamp_us);
            self.last_disposition = ClockPulseDisposition::IgnoredStopped;
            return Ok(self.snapshot());
        }

        let Some(prev_us) = self.last_pulse_us else {
            self.last_pulse_us = Some(timestamp_us);
            self.expected_next_us = Some(timestamp_us as f64 + self.estimated_period_us);
            self.state = ClockLockState::Acquiring;
            self.last_disposition = ClockPulseDisposition::Accepted;
            return Ok(self.snapshot());
        };

        let delta_us = timestamp_us - prev_us;
        if delta_us == 0 {
            return Err(MidiClockPllError::InvalidPulseIntervalUs(delta_us));
        }

        let raw_interval_us = delta_us as f64;
        if self.is_outlier(raw_interval_us) {
            self.outlier_streak = self.outlier_streak.saturating_add(1);
            if self.outlier_streak < self.config.max_outlier_streak {
                self.total_outliers_rejected = self.total_outliers_rejected.saturating_add(1);
                self.last_pulse_us = Some(timestamp_us);
                self.last_disposition = ClockPulseDisposition::OutlierRejected;
                return Ok(self.snapshot());
            }
            self.recent_periods.clear();
            self.outlier_streak = 0;
            let clamped = raw_interval_us.clamp(self.min_period_us, self.max_period_us);
            self.estimated_period_us = clamped;
            self.integrator_us = clamped - self.base_period_us;
            self.state = ClockLockState::Acquiring;
            self.stable_pulses = 0;
        } else {
            self.outlier_streak = 0;
        }

        self.push_period_sample(raw_interval_us);

        let phase_error_us = raw_interval_us - self.estimated_period_us;
        let freq_error_ratio = phase_error_us / self.estimated_period_us;
        let max_integrator = (self.max_period_us - self.min_period_us) * 0.5;
        let target_offset = raw_interval_us - self.base_period_us;
        let integrator_step = self.config.integral_gain * (target_offset - self.integrator_us);
        self.integrator_us =
            (self.integrator_us + integrator_step).clamp(-max_integrator, max_integrator);
        let pi_period = self.base_period_us
            + self.integrator_us
            + self.config.proportional_gain * phase_error_us;
        self.estimated_period_us = pi_period.clamp(self.min_period_us, self.max_period_us);

        let instant_bpm = pulse_period_us_to_bpm(self.estimated_period_us)?
            .clamp(self.config.min_bpm, self.config.max_bpm);
        let alpha = self.config.bpm_smoothing_alpha;
        self.smoothed_bpm = (alpha * instant_bpm + (1.0 - alpha) * self.smoothed_bpm)
            .clamp(self.config.min_bpm, self.config.max_bpm);

        self.last_phase_error_us = phase_error_us;
        self.last_freq_error_ratio = freq_error_ratio;
        self.flywheel_pulses = 0;
        self.pulse_count = self.pulse_count.saturating_add(1);
        self.last_pulse_us = Some(timestamp_us);
        self.expected_next_us = Some(timestamp_us as f64 + self.estimated_period_us);

        if freq_error_ratio.abs() <= self.config.lock_error_ratio_limit {
            self.stable_pulses = self.stable_pulses.saturating_add(1);
            if self.stable_pulses >= self.config.lock_stable_pulses {
                self.state = ClockLockState::Locked;
            } else {
                self.state = ClockLockState::Acquiring;
            }
        } else {
            self.stable_pulses = 0;
            self.state = ClockLockState::Acquiring;
        }

        self.last_disposition = ClockPulseDisposition::Accepted;
        Ok(self.snapshot())
    }

    pub fn poll_flywheel(
        &mut self,
        now_us: u64,
    ) -> Result<Vec<ClockSyncSnapshot>, MidiClockPllError> {
        self.check_monotonic(now_us)?;
        let mut emitted = Vec::new();
        if !self.running {
            return Ok(emitted);
        }

        let Some(last_us) = self.last_pulse_us else {
            return Ok(emitted);
        };

        if now_us.saturating_sub(last_us) >= self.config.timeout_us {
            self.state = ClockLockState::Lost;
            self.stable_pulses = 0;
            self.expected_next_us = None;
            emitted.push(self.snapshot());
            return Ok(emitted);
        }

        while let Some(next_us) = self.expected_next_us {
            if next_us > now_us as f64 {
                break;
            }
            if self.flywheel_pulses >= self.config.max_flywheel_pulses {
                self.state = ClockLockState::Lost;
                self.stable_pulses = 0;
                self.expected_next_us = None;
                emitted.push(self.snapshot());
                break;
            }
            self.flywheel_pulses = self.flywheel_pulses.saturating_add(1);
            self.pulse_count = self.pulse_count.saturating_add(1);
            self.state = ClockLockState::Flywheel;
            self.expected_next_us = Some(next_us + self.estimated_period_us);
            emitted.push(self.snapshot());
        }

        Ok(emitted)
    }

    pub fn snapshot(&self) -> ClockSyncSnapshot {
        let instant_bpm =
            MICROS_PER_MINUTE / (self.estimated_period_us * f64::from(MIDI_CLOCK_PPQN));
        ClockSyncSnapshot {
            state: self.state,
            running: self.running,
            pulse_count: self.pulse_count,
            spp_sixteenths: pulses_to_spp(self.pulse_count),
            estimated_period_us: self.estimated_period_us,
            instant_bpm,
            smoothed_bpm: self.smoothed_bpm,
            phase_error_us: self.last_phase_error_us,
            frequency_error_ratio: self.last_freq_error_ratio,
            integrator_us: self.integrator_us,
            consecutive_outliers: self.outlier_streak,
            flywheel_pulses_emitted: self.flywheel_pulses,
            total_outliers_rejected: self.total_outliers_rejected,
            last_disposition: self.last_disposition,
            last_timestamp_us: self.last_pulse_us,
        }
    }

    fn check_monotonic(&self, timestamp_us: u64) -> Result<(), MidiClockPllError> {
        if let Some(previous_us) = self.last_pulse_us
            && timestamp_us < previous_us
        {
            return Err(MidiClockPllError::NonMonotonicTimestamp {
                current_us: timestamp_us,
                previous_us,
            });
        }
        Ok(())
    }

    fn is_outlier(&self, raw_interval_us: f64) -> bool {
        if self.recent_periods.len() < MIN_SAMPLES_FOR_OUTLIER_CHECK {
            return false;
        }
        let Some(median) = compute_median(&self.recent_periods) else {
            return false;
        };
        if median <= 0.0 {
            return false;
        }
        let ratio = (raw_interval_us - median).abs() / median;
        ratio > self.config.outlier_ratio_limit
    }

    fn push_period_sample(&mut self, period_us: f64) {
        if self.recent_periods.len() >= self.config.median_window_len {
            self.recent_periods.remove(0);
        }
        self.recent_periods.push(period_us);
    }
}

#[cfg(test)]
mod tests;
