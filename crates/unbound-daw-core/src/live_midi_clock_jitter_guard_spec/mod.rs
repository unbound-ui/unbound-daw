use std::error::Error;
use std::fmt;

const MIDI_CLOCK_PPQN: u32 = 24;
const SECONDS_PER_MINUTE: f64 = 60.0;
const MICROS_PER_SECOND: f64 = 1_000_000.0;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 300.0;
const DEFAULT_BPM: f64 = 120.0;
const DEFAULT_KP: f64 = 0.35;
const DEFAULT_KI: f64 = 0.04;
const DEFAULT_DAMPING_RATIO: f64 = 0.707;
const DEFAULT_PHASE_DEADBAND_US: f64 = 80.0;
const DEFAULT_MAX_CORRECTION_PPM: f64 = 25_000.0;
const DEFAULT_LOCK_CONFIRM_TICKS: u32 = 12;
const DEFAULT_LOCK_WINDOW_US: f64 = 1_500.0;
const DEFAULT_MAX_HOLD_DROPS: u32 = 6;
const DEFAULT_DROPOUT_MULTIPLIER: f64 = 1.65;
const DEFAULT_UNLOCK_TIMEOUT_US: f64 = 250_000.0;
const DEFAULT_UNLOCK_COOLDOWN_TICKS: u32 = 8;
const DEFAULT_HISTORY_CAPACITY: usize = 32;
const MAX_VALID_TIMESTAMP_GAP_US: f64 = 10_000_000.0;
const PPM_SCALE: f64 = 1_000_000.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClockJitterGuardError {
    NonFiniteInput {
        field: &'static str,
    },
    OutOfRange {
        field: &'static str,
        detail: String,
    },
    NonMonotonicTimestamp {
        previous_us: String,
        current_us: String,
    },
    InvalidConfiguration {
        reason: String,
    },
    EmptyTelemetryWindow,
}

impl fmt::Display for ClockJitterGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => {
                write!(f, "字段“{field}”包含非有限数值")
            }
            Self::OutOfRange { field, detail } => {
                write!(f, "字段“{field}”超出允许范围：{detail}")
            }
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => {
                write!(
                    f,
                    "时钟脉冲时间戳未单调递增：前次 {previous_us} 微秒，当前 {current_us} 微秒"
                )
            }
            Self::InvalidConfiguration { reason } => {
                write!(f, "时钟抖动滤波配置无效：{reason}")
            }
            Self::EmptyTelemetryWindow => {
                write!(f, "遥测采样窗口为空，无法计算抖动统计指标")
            }
        }
    }
}

impl Error for ClockJitterGuardError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockLockState {
    Acquiring,
    Locked,
    Holdover,
    DegradedFreeRun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DegradationAction {
    TrackExternalPll,
    ExtrapolateLastPeriod,
    FallbackInternalClock,
    ReacquireExternalClock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockPulseKind {
    TimingClock,
    Start,
    Continue,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockGuardConfig {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub initial_bpm: f64,
    pub kp: f64,
    pub ki: f64,
    pub damping_ratio: f64,
    pub phase_deadband_us: f64,
    pub max_correction_ppm: f64,
    pub lock_confirm_ticks: u32,
    pub lock_window_us: f64,
    pub max_hold_drops: u32,
    pub dropout_multiplier: f64,
    pub unlock_timeout_us: f64,
    pub unlock_cooldown_ticks: u32,
    pub history_capacity: usize,
}

impl Default for ClockGuardConfig {
    fn default() -> Self {
        Self {
            min_bpm: MIN_BPM,
            max_bpm: MAX_BPM,
            initial_bpm: DEFAULT_BPM,
            kp: DEFAULT_KP,
            ki: DEFAULT_KI,
            damping_ratio: DEFAULT_DAMPING_RATIO,
            phase_deadband_us: DEFAULT_PHASE_DEADBAND_US,
            max_correction_ppm: DEFAULT_MAX_CORRECTION_PPM,
            lock_confirm_ticks: DEFAULT_LOCK_CONFIRM_TICKS,
            lock_window_us: DEFAULT_LOCK_WINDOW_US,
            max_hold_drops: DEFAULT_MAX_HOLD_DROPS,
            dropout_multiplier: DEFAULT_DROPOUT_MULTIPLIER,
            unlock_timeout_us: DEFAULT_UNLOCK_TIMEOUT_US,
            unlock_cooldown_ticks: DEFAULT_UNLOCK_COOLDOWN_TICKS,
            history_capacity: DEFAULT_HISTORY_CAPACITY,
        }
    }
}

impl ClockGuardConfig {
    pub fn validate(&self) -> Result<(), ClockJitterGuardError> {
        ensure_finite("min_bpm", self.min_bpm)?;
        ensure_finite("max_bpm", self.max_bpm)?;
        ensure_finite("initial_bpm", self.initial_bpm)?;
        ensure_finite("kp", self.kp)?;
        ensure_finite("ki", self.ki)?;
        ensure_finite("damping_ratio", self.damping_ratio)?;
        ensure_finite("phase_deadband_us", self.phase_deadband_us)?;
        ensure_finite("max_correction_ppm", self.max_correction_ppm)?;
        ensure_finite("lock_window_us", self.lock_window_us)?;
        ensure_finite("dropout_multiplier", self.dropout_multiplier)?;
        ensure_finite("unlock_timeout_us", self.unlock_timeout_us)?;

        if self.min_bpm <= 0.0 || self.min_bpm >= self.max_bpm {
            return Err(ClockJitterGuardError::InvalidConfiguration {
                reason: "最小速度必须大于零且小于最大速度".to_string(),
            });
        }
        if self.initial_bpm < self.min_bpm || self.initial_bpm > self.max_bpm {
            return Err(ClockJitterGuardError::OutOfRange {
                field: "initial_bpm",
                detail: format!("必须在 {:.1} 至 {:.1} BPM 之间", self.min_bpm, self.max_bpm),
            });
        }
        if self.kp <= 0.0 || self.kp > 1.0 {
            return Err(ClockJitterGuardError::OutOfRange {
                field: "kp",
                detail: "比例增益必须在 (0, 1] 区间内".to_string(),
            });
        }
        if self.ki < 0.0 || self.ki > 0.5 {
            return Err(ClockJitterGuardError::OutOfRange {
                field: "ki",
                detail: "积分增益必须在 [0, 0.5] 区间内".to_string(),
            });
        }
        if self.damping_ratio <= 0.0 || self.damping_ratio > 2.0 {
            return Err(ClockJitterGuardError::OutOfRange {
                field: "damping_ratio",
                detail: "阻尼比必须在 (0, 2] 区间内".to_string(),
            });
        }
        if self.phase_deadband_us < 0.0 || self.phase_deadband_us > 10_000.0 {
            return Err(ClockJitterGuardError::OutOfRange {
                field: "phase_deadband_us",
                detail: "相位死区必须在 0 至 10000 微秒之间".to_string(),
            });
        }
        if self.max_correction_ppm <= 0.0 || self.max_correction_ppm > 200_000.0 {
            return Err(ClockJitterGuardError::OutOfRange {
                field: "max_correction_ppm",
                detail: "最大频偏修正幅度必须在 (0, 200000] ppm 之间".to_string(),
            });
        }
        if self.lock_confirm_ticks == 0 {
            return Err(ClockJitterGuardError::InvalidConfiguration {
                reason: "锁相确认脉冲数必须大于零".to_string(),
            });
        }
        if self.lock_window_us <= 0.0 {
            return Err(ClockJitterGuardError::InvalidConfiguration {
                reason: "锁相误差窗口必须大于零微秒".to_string(),
            });
        }
        if self.max_hold_drops == 0 {
            return Err(ClockJitterGuardError::InvalidConfiguration {
                reason: "掉帧保持上限必须大于零".to_string(),
            });
        }
        if self.dropout_multiplier <= 1.0 || self.dropout_multiplier > 5.0 {
            return Err(ClockJitterGuardError::OutOfRange {
                field: "dropout_multiplier",
                detail: "掉帧判定倍率必须在 (1, 5] 区间内".to_string(),
            });
        }
        if self.unlock_timeout_us <= 0.0 || self.unlock_timeout_us > MAX_VALID_TIMESTAMP_GAP_US {
            return Err(ClockJitterGuardError::OutOfRange {
                field: "unlock_timeout_us",
                detail: "失锁超时阈值必须大于零且不超过 10 秒".to_string(),
            });
        }
        if self.unlock_cooldown_ticks == 0 {
            return Err(ClockJitterGuardError::InvalidConfiguration {
                reason: "失锁冷却脉冲数必须大于零".to_string(),
            });
        }
        if self.history_capacity == 0 {
            return Err(ClockJitterGuardError::InvalidConfiguration {
                reason: "采样历史窗口容量必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockTickReport {
    pub state: ClockLockState,
    pub action: DegradationAction,
    pub estimated_bpm: f64,
    pub filtered_period_us: f64,
    pub phase_error_us: f64,
    pub jitter_rms_us: f64,
    pub pll_correction_ppm: f64,
    pub consecutive_drops: u32,
    pub total_pulses: u64,
    pub total_dropped_frames: u64,
    pub lock_transitions: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockGuardTelemetry {
    pub state: ClockLockState,
    pub estimated_bpm: f64,
    pub nominal_period_us: f64,
    pub filtered_period_us: f64,
    pub jitter_peak_us: f64,
    pub jitter_rms_us: f64,
    pub consecutive_drops: u32,
    pub total_pulses: u64,
    pub total_dropped_frames: u64,
    pub total_unlock_events: u32,
    pub sample_count: usize,
}

#[derive(Clone, Debug)]
pub struct MidiClockJitterGuard {
    config: ClockGuardConfig,
    state: ClockLockState,
    running: bool,
    nominal_period_us: f64,
    filtered_period_us: f64,
    last_locked_period_us: f64,
    last_timestamp_us: Option<f64>,
    integrator_us: f64,
    last_phase_error_us: f64,
    last_correction_ppm: f64,
    stable_ticks: u32,
    cooldown_remaining: u32,
    consecutive_drops: u32,
    total_pulses: u64,
    total_dropped_frames: u64,
    lock_transitions: u32,
    total_unlock_events: u32,
    jitter_history: Vec<f64>,
    jitter_write_idx: usize,
}

impl MidiClockJitterGuard {
    pub fn new(config: ClockGuardConfig) -> Result<Self, ClockJitterGuardError> {
        config.validate()?;
        let period_us = bpm_to_tick_period_us(config.initial_bpm)?;
        Ok(Self {
            config,
            state: ClockLockState::Acquiring,
            running: false,
            nominal_period_us: period_us,
            filtered_period_us: period_us,
            last_locked_period_us: period_us,
            last_timestamp_us: None,
            integrator_us: 0.0,
            last_phase_error_us: 0.0,
            last_correction_ppm: 0.0,
            stable_ticks: 0,
            cooldown_remaining: 0,
            consecutive_drops: 0,
            total_pulses: 0,
            total_dropped_frames: 0,
            lock_transitions: 0,
            total_unlock_events: 0,
            jitter_history: Vec::with_capacity(config.history_capacity),
            jitter_write_idx: 0,
        })
    }

    pub fn from_default() -> Result<Self, ClockJitterGuardError> {
        Self::new(ClockGuardConfig::default())
    }

    pub fn state(&self) -> ClockLockState {
        self.state
    }

    pub fn estimated_bpm(&self) -> f64 {
        let period = if self.filtered_period_us > 0.0 {
            self.filtered_period_us
        } else {
            self.nominal_period_us
        };
        (SECONDS_PER_MINUTE * MICROS_PER_SECOND) / (period * f64::from(MIDI_CLOCK_PPQN))
    }

    pub fn reset_transport(&mut self, bpm: f64) -> Result<(), ClockJitterGuardError> {
        ensure_finite("bpm", bpm)?;
        if bpm < self.config.min_bpm || bpm > self.config.max_bpm {
            return Err(ClockJitterGuardError::OutOfRange {
                field: "bpm",
                detail: format!(
                    "目标速度必须在 {:.1} 至 {:.1} BPM 之间",
                    self.config.min_bpm, self.config.max_bpm
                ),
            });
        }
        let period_us = bpm_to_tick_period_us(bpm)?;
        self.nominal_period_us = period_us;
        self.filtered_period_us = period_us;
        self.last_locked_period_us = period_us;
        self.last_timestamp_us = None;
        self.integrator_us = 0.0;
        self.last_phase_error_us = 0.0;
        self.last_correction_ppm = 0.0;
        self.stable_ticks = 0;
        self.cooldown_remaining = 0;
        self.consecutive_drops = 0;
        self.jitter_history.clear();
        self.jitter_write_idx = 0;
        self.transition_to(ClockLockState::Acquiring);
        Ok(())
    }

    pub fn handle_control_pulse(
        &mut self,
        kind: ClockPulseKind,
        timestamp_us: f64,
    ) -> Result<ClockTickReport, ClockJitterGuardError> {
        ensure_finite("timestamp_us", timestamp_us)?;
        if timestamp_us < 0.0 {
            return Err(ClockJitterGuardError::OutOfRange {
                field: "timestamp_us",
                detail: "时间戳不能为负数".to_string(),
            });
        }
        match kind {
            ClockPulseKind::TimingClock => self.ingest_clock_tick(timestamp_us),
            ClockPulseKind::Start => {
                self.running = true;
                self.last_timestamp_us = Some(timestamp_us);
                self.integrator_us = 0.0;
                self.last_phase_error_us = 0.0;
                self.last_correction_ppm = 0.0;
                self.stable_ticks = 0;
                self.consecutive_drops = 0;
                self.transition_to(ClockLockState::Acquiring);
                Ok(self.build_report(DegradationAction::ReacquireExternalClock))
            }
            ClockPulseKind::Continue => {
                self.running = true;
                self.last_timestamp_us = Some(timestamp_us);
                self.consecutive_drops = 0;
                Ok(self.build_report(self.current_action()))
            }
            ClockPulseKind::Stop => {
                self.running = false;
                self.last_phase_error_us = 0.0;
                self.last_correction_ppm = 0.0;
                self.consecutive_drops = 0;
                Ok(self.build_report(DegradationAction::ExtrapolateLastPeriod))
            }
        }
    }

    pub fn ingest_clock_tick(
        &mut self,
        timestamp_us: f64,
    ) -> Result<ClockTickReport, ClockJitterGuardError> {
        ensure_finite("timestamp_us", timestamp_us)?;
        if timestamp_us < 0.0 {
            return Err(ClockJitterGuardError::OutOfRange {
                field: "timestamp_us",
                detail: "时间戳不能为负数".to_string(),
            });
        }

        let Some(prev_us) = self.last_timestamp_us else {
            self.running = true;
            self.last_timestamp_us = Some(timestamp_us);
            self.total_pulses = self.total_pulses.saturating_add(1);
            return Ok(self.build_report(DegradationAction::ReacquireExternalClock));
        };

        if timestamp_us <= prev_us {
            return Err(ClockJitterGuardError::NonMonotonicTimestamp {
                previous_us: format!("{prev_us:.3}"),
                current_us: format!("{timestamp_us:.3}"),
            });
        }

        let delta_us = timestamp_us - prev_us;
        if delta_us > MAX_VALID_TIMESTAMP_GAP_US {
            return Err(ClockJitterGuardError::OutOfRange {
                field: "delta_us",
                detail: "相邻时钟脉冲间隔超过 10 秒安全上限".to_string(),
            });
        }

        self.running = true;
        self.last_timestamp_us = Some(timestamp_us);
        self.total_pulses = self.total_pulses.saturating_add(1);

        let min_period = bpm_to_tick_period_us(self.config.max_bpm)?;
        let max_period = bpm_to_tick_period_us(self.config.min_bpm)?;
        let dropout_threshold = self.filtered_period_us * self.config.dropout_multiplier;

        if delta_us > dropout_threshold && self.state != ClockLockState::DegradedFreeRun {
            let estimated_missing = ((delta_us / self.filtered_period_us).round() as u32)
                .saturating_sub(1)
                .max(1);
            self.consecutive_drops = self.consecutive_drops.saturating_add(estimated_missing);
            self.total_dropped_frames = self
                .total_dropped_frames
                .saturating_add(u64::from(estimated_missing));
            self.last_phase_error_us = delta_us - self.filtered_period_us;
            self.record_jitter(self.last_phase_error_us);
            self.stable_ticks = 0;

            if self.consecutive_drops <= self.config.max_hold_drops {
                self.filtered_period_us = self.last_locked_period_us.clamp(min_period, max_period);
                self.last_correction_ppm = 0.0;
                self.transition_to(ClockLockState::Holdover);
                return Ok(self.build_report(DegradationAction::ExtrapolateLastPeriod));
            }

            self.trigger_unlock(min_period, max_period);
            return Ok(self.build_report(DegradationAction::FallbackInternalClock));
        }

        if delta_us < min_period || delta_us > max_period {
            self.consecutive_drops = self.consecutive_drops.saturating_add(1);
            self.total_dropped_frames = self.total_dropped_frames.saturating_add(1);
            self.stable_ticks = 0;
            self.last_phase_error_us = delta_us - self.filtered_period_us;
            self.record_jitter(self.last_phase_error_us);

            if self.consecutive_drops > self.config.max_hold_drops {
                self.trigger_unlock(min_period, max_period);
                return Ok(self.build_report(DegradationAction::FallbackInternalClock));
            }

            self.transition_to(ClockLockState::Holdover);
            return Ok(self.build_report(DegradationAction::ExtrapolateLastPeriod));
        }

        let raw_error = delta_us - self.filtered_period_us;
        self.record_jitter(raw_error);
        let deadband = self.config.phase_deadband_us;
        let effective_error = if raw_error.abs() <= deadband {
            0.0
        } else {
            raw_error
        };
        self.last_phase_error_us = raw_error;

        let (eff_kp, eff_ki) =
            compute_damped_gains(self.config.kp, self.config.ki, self.config.damping_ratio);
        let max_integrator =
            self.filtered_period_us * (self.config.max_correction_ppm / PPM_SCALE) * 0.5;
        self.integrator_us =
            (self.integrator_us + eff_ki * effective_error).clamp(-max_integrator, max_integrator);

        let raw_correction_us = eff_kp * effective_error + self.integrator_us;
        let max_step_us = self.filtered_period_us * (self.config.max_correction_ppm / PPM_SCALE);
        let clamped_correction_us = raw_correction_us.clamp(-max_step_us, max_step_us);

        self.last_correction_ppm = if self.filtered_period_us > 0.0 {
            (clamped_correction_us / self.filtered_period_us) * PPM_SCALE
        } else {
            0.0
        };

        self.filtered_period_us =
            (self.filtered_period_us + clamped_correction_us).clamp(min_period, max_period);
        self.consecutive_drops = 0;

        if self.cooldown_remaining > 0 {
            self.cooldown_remaining = self.cooldown_remaining.saturating_sub(1);
            self.stable_ticks = 0;
            self.transition_to(ClockLockState::Acquiring);
            return Ok(self.build_report(DegradationAction::ReacquireExternalClock));
        }

        if raw_error.abs() <= self.config.lock_window_us {
            self.stable_ticks = self.stable_ticks.saturating_add(1);
            if self.stable_ticks >= self.config.lock_confirm_ticks {
                self.last_locked_period_us = self.filtered_period_us;
                self.transition_to(ClockLockState::Locked);
                return Ok(self.build_report(DegradationAction::TrackExternalPll));
            }
        } else {
            self.stable_ticks = 0;
        }

        if self.state == ClockLockState::Locked {
            self.last_locked_period_us = self.filtered_period_us;
            Ok(self.build_report(DegradationAction::TrackExternalPll))
        } else {
            self.transition_to(ClockLockState::Acquiring);
            Ok(self.build_report(DegradationAction::ReacquireExternalClock))
        }
    }

    pub fn advance_watchdog(
        &mut self,
        now_us: f64,
    ) -> Result<ClockTickReport, ClockJitterGuardError> {
        ensure_finite("now_us", now_us)?;
        if now_us < 0.0 {
            return Err(ClockJitterGuardError::OutOfRange {
                field: "now_us",
                detail: "时间戳不能为负数".to_string(),
            });
        }

        let Some(prev_us) = self.last_timestamp_us else {
            return Ok(self.build_report(DegradationAction::ReacquireExternalClock));
        };

        if now_us < prev_us {
            return Err(ClockJitterGuardError::NonMonotonicTimestamp {
                previous_us: format!("{prev_us:.3}"),
                current_us: format!("{now_us:.3}"),
            });
        }

        if !self.running {
            return Ok(self.build_report(DegradationAction::ExtrapolateLastPeriod));
        }

        let elapsed = now_us - prev_us;
        if elapsed >= self.config.unlock_timeout_us {
            let min_period = bpm_to_tick_period_us(self.config.max_bpm)?;
            let max_period = bpm_to_tick_period_us(self.config.min_bpm)?;
            self.consecutive_drops = self
                .consecutive_drops
                .max(self.config.max_hold_drops.saturating_add(1));
            self.trigger_unlock(min_period, max_period);
            return Ok(self.build_report(DegradationAction::FallbackInternalClock));
        }

        let hold_threshold = self.filtered_period_us * self.config.dropout_multiplier;
        if elapsed > hold_threshold {
            self.transition_to(ClockLockState::Holdover);
            return Ok(self.build_report(DegradationAction::ExtrapolateLastPeriod));
        }

        Ok(self.build_report(self.current_action()))
    }

    pub fn telemetry(&self) -> Result<ClockGuardTelemetry, ClockJitterGuardError> {
        if self.jitter_history.is_empty() {
            return Err(ClockJitterGuardError::EmptyTelemetryWindow);
        }
        let mut peak = 0.0_f64;
        let mut sum_sq = 0.0_f64;
        for &sample in &self.jitter_history {
            let abs_val = sample.abs();
            if abs_val > peak {
                peak = abs_val;
            }
            sum_sq += sample * sample;
        }
        let rms = (sum_sq / (self.jitter_history.len() as f64)).sqrt();
        Ok(ClockGuardTelemetry {
            state: self.state,
            estimated_bpm: self.estimated_bpm(),
            nominal_period_us: self.nominal_period_us,
            filtered_period_us: self.filtered_period_us,
            jitter_peak_us: peak,
            jitter_rms_us: rms,
            consecutive_drops: self.consecutive_drops,
            total_pulses: self.total_pulses,
            total_dropped_frames: self.total_dropped_frames,
            total_unlock_events: self.total_unlock_events,
            sample_count: self.jitter_history.len(),
        })
    }

    fn trigger_unlock(&mut self, min_period: f64, max_period: f64) {
        if self.state != ClockLockState::DegradedFreeRun {
            self.total_unlock_events = self.total_unlock_events.saturating_add(1);
        }
        self.integrator_us = 0.0;
        self.last_correction_ppm = 0.0;
        self.stable_ticks = 0;
        self.cooldown_remaining = self.config.unlock_cooldown_ticks;
        self.filtered_period_us = self.nominal_period_us.clamp(min_period, max_period);
        self.transition_to(ClockLockState::DegradedFreeRun);
    }

    fn transition_to(&mut self, next: ClockLockState) {
        if self.state != next {
            self.state = next;
            self.lock_transitions = self.lock_transitions.saturating_add(1);
        }
    }

    fn current_action(&self) -> DegradationAction {
        match self.state {
            ClockLockState::Acquiring => DegradationAction::ReacquireExternalClock,
            ClockLockState::Locked => DegradationAction::TrackExternalPll,
            ClockLockState::Holdover => DegradationAction::ExtrapolateLastPeriod,
            ClockLockState::DegradedFreeRun => DegradationAction::FallbackInternalClock,
        }
    }

    fn record_jitter(&mut self, error_us: f64) {
        if !error_us.is_finite() {
            return;
        }
        if self.jitter_history.len() < self.config.history_capacity {
            self.jitter_history.push(error_us);
            self.jitter_write_idx = self.jitter_history.len() % self.config.history_capacity;
        } else if !self.jitter_history.is_empty() {
            self.jitter_history[self.jitter_write_idx] = error_us;
            self.jitter_write_idx = (self.jitter_write_idx + 1) % self.config.history_capacity;
        }
    }

    fn compute_rms_jitter(&self) -> f64 {
        if self.jitter_history.is_empty() {
            return 0.0;
        }
        let mut sum_sq = 0.0_f64;
        for &sample in &self.jitter_history {
            sum_sq += sample * sample;
        }
        (sum_sq / (self.jitter_history.len() as f64)).sqrt()
    }

    fn build_report(&self, action: DegradationAction) -> ClockTickReport {
        ClockTickReport {
            state: self.state,
            action,
            estimated_bpm: self.estimated_bpm(),
            filtered_period_us: self.filtered_period_us,
            phase_error_us: self.last_phase_error_us,
            jitter_rms_us: self.compute_rms_jitter(),
            pll_correction_ppm: self.last_correction_ppm,
            consecutive_drops: self.consecutive_drops,
            total_pulses: self.total_pulses,
            total_dropped_frames: self.total_dropped_frames,
            lock_transitions: self.lock_transitions,
        }
    }
}

pub fn bpm_to_tick_period_us(bpm: f64) -> Result<f64, ClockJitterGuardError> {
    ensure_finite("bpm", bpm)?;
    if bpm <= 0.0 {
        return Err(ClockJitterGuardError::OutOfRange {
            field: "bpm",
            detail: "速度必须大于零 BPM".to_string(),
        });
    }
    Ok((SECONDS_PER_MINUTE * MICROS_PER_SECOND) / (bpm * f64::from(MIDI_CLOCK_PPQN)))
}

pub fn tick_period_us_to_bpm(period_us: f64) -> Result<f64, ClockJitterGuardError> {
    ensure_finite("period_us", period_us)?;
    if period_us <= 0.0 {
        return Err(ClockJitterGuardError::OutOfRange {
            field: "period_us",
            detail: "时钟周期必须大于零微秒".to_string(),
        });
    }
    Ok((SECONDS_PER_MINUTE * MICROS_PER_SECOND) / (period_us * f64::from(MIDI_CLOCK_PPQN)))
}

pub fn compute_damped_gains(kp: f64, ki: f64, damping_ratio: f64) -> (f64, f64) {
    let safe_zeta = damping_ratio.max(0.1);
    let eff_kp = (kp * (1.0 / (0.5 + 0.5 * safe_zeta))).clamp(0.01, 1.0);
    let eff_ki = (ki / (safe_zeta * safe_zeta).max(0.25)).clamp(0.0, 0.5);
    (eff_kp, eff_ki)
}

fn ensure_finite(field: &'static str, value: f64) -> Result<(), ClockJitterGuardError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(ClockJitterGuardError::NonFiniteInput { field })
    }
}

#[cfg(test)]
mod tests;
