use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const US_PER_MINUTE: f64 = 60_000_000.0;
const US_PER_SECOND: f64 = 1_000_000.0;
const DEFAULT_PPQN: u16 = 24;
const DEFAULT_NOMINAL_BPM: f64 = 120.0;
const DEFAULT_MIN_BPM: f64 = 20.0;
const DEFAULT_MAX_BPM: f64 = 300.0;
const DEFAULT_NATURAL_FREQ_HZ: f64 = 0.35;
const DEFAULT_DAMPING_RATIO: f64 = 0.7071;
const DEFAULT_OUTLIER_RATIO_THRESHOLD: f64 = 0.35;
const DEFAULT_OUTLIER_ABS_FLOOR_US: f64 = 1500.0;
const DEFAULT_OUTLIER_SIGMA_MULT: f64 = 3.5;
const DEFAULT_MAX_CONSECUTIVE_OUTLIERS: u32 = 8;
const DEFAULT_LOCK_PHASE_ERROR_US: f64 = 1200.0;
const DEFAULT_LOCK_FREQ_DRIFT_PPM: f64 = 1500.0;
const DEFAULT_LOCK_CONFIRM_PULSES: u32 = 16;
const DEFAULT_UNLOCK_PHASE_ERROR_US: f64 = 4000.0;
const DEFAULT_UNLOCK_CONFIRM_PULSES: u32 = 4;
const DEFAULT_HOLDOVER_TIMEOUT_US: u64 = 500_000;
const DEFAULT_MAX_HISTORY_LEN: usize = 32;
const MIN_HISTORY_LEN: usize = 4;
const MAX_HISTORY_LEN_LIMIT: usize = 256;
const MIN_OMEGA_NORM: f64 = 0.01;
const MAX_OMEGA_NORM: f64 = 0.5;
const MAD_SCALE_FACTOR: f64 = 1.4826;
const MIN_SIGMA_FLOOR_US: f64 = 250.0;
const BPM_ABSOLUTE_MIN: f64 = 1.0;
const BPM_ABSOLUTE_MAX: f64 = 999.0;
const MAX_REGISTRY_SOURCES_LIMIT: usize = 1024;
const MIN_GAP_RATIO: f64 = 0.25;
const MAX_GAP_RATIO: f64 = 2.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClockSourceId(u32);

impl ClockSourceId {
    pub fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub fn raw(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiClockMsg {
    TimingClock,
    Start,
    Continue,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PllLockState {
    Unlocked,
    Acquiring,
    Locked,
    Holdover,
    Faulted,
}

impl PllLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Acquiring => "捕获中",
            Self::Locked => "已锁定",
            Self::Holdover => "失锁保持",
            Self::Faulted => "故障",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PulseRejectReason {
    NonMonotonicTimestamp,
    BelowMinPeriod,
    AboveMaxPeriod,
    JitterOutlier,
    InvalidState,
}

impl PulseRejectReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NonMonotonicTimestamp => "时间戳非单调递增",
            Self::BelowMinPeriod => "脉冲周期低于下限",
            Self::AboveMaxPeriod => "脉冲周期高于上限",
            Self::JitterOutlier => "异常抖动离群脉冲",
            Self::InvalidState => "当前状态不允许采样",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PllError {
    InvalidConfig(&'static str),
    InvalidTimestamp(&'static str),
    InvalidBpm(&'static str),
    SourceLimitExceeded(usize),
    DuplicateSource(u32),
    UnknownSource(u32),
}

impl PllError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidConfig(_) => "ERR_PLL_CONFIG",
            Self::InvalidTimestamp(_) => "ERR_PLL_TIMESTAMP",
            Self::InvalidBpm(_) => "ERR_PLL_BPM",
            Self::SourceLimitExceeded(_) => "ERR_PLL_SOURCE_LIMIT",
            Self::DuplicateSource(_) => "ERR_PLL_DUPLICATE_SOURCE",
            Self::UnknownSource(_) => "ERR_PLL_UNKNOWN_SOURCE",
        }
    }

    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidConfig(msg) => format!("锁相环配置无效：{}", msg),
            Self::InvalidTimestamp(msg) => format!("时钟时间戳无效：{}", msg),
            Self::InvalidBpm(msg) => format!("速度参数无效：{}", msg),
            Self::SourceLimitExceeded(limit) => {
                format!("时钟源数量已达上限：{}", limit)
            }
            Self::DuplicateSource(id) => format!("时钟源已存在：{}", id),
            Self::UnknownSource(id) => format!("未注册的时钟源：{}", id),
        }
    }
}

impl fmt::Display for PllError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code(), self.message_zh())
    }
}

impl std::error::Error for PllError {}

#[derive(Debug, Clone, PartialEq)]
pub struct PllConfig {
    pub ppqn: u16,
    pub nominal_bpm: f64,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub natural_freq_hz: f64,
    pub damping_ratio: f64,
    pub outlier_ratio_threshold: f64,
    pub outlier_abs_floor_us: f64,
    pub outlier_sigma_multiplier: f64,
    pub max_consecutive_outliers: u32,
    pub lock_phase_error_us: f64,
    pub lock_freq_drift_ppm: f64,
    pub lock_confirm_pulses: u32,
    pub unlock_phase_error_us: f64,
    pub unlock_confirm_pulses: u32,
    pub holdover_timeout_us: u64,
    pub max_history_len: usize,
}

impl Default for PllConfig {
    fn default() -> Self {
        Self {
            ppqn: DEFAULT_PPQN,
            nominal_bpm: DEFAULT_NOMINAL_BPM,
            min_bpm: DEFAULT_MIN_BPM,
            max_bpm: DEFAULT_MAX_BPM,
            natural_freq_hz: DEFAULT_NATURAL_FREQ_HZ,
            damping_ratio: DEFAULT_DAMPING_RATIO,
            outlier_ratio_threshold: DEFAULT_OUTLIER_RATIO_THRESHOLD,
            outlier_abs_floor_us: DEFAULT_OUTLIER_ABS_FLOOR_US,
            outlier_sigma_multiplier: DEFAULT_OUTLIER_SIGMA_MULT,
            max_consecutive_outliers: DEFAULT_MAX_CONSECUTIVE_OUTLIERS,
            lock_phase_error_us: DEFAULT_LOCK_PHASE_ERROR_US,
            lock_freq_drift_ppm: DEFAULT_LOCK_FREQ_DRIFT_PPM,
            lock_confirm_pulses: DEFAULT_LOCK_CONFIRM_PULSES,
            unlock_phase_error_us: DEFAULT_UNLOCK_PHASE_ERROR_US,
            unlock_confirm_pulses: DEFAULT_UNLOCK_CONFIRM_PULSES,
            holdover_timeout_us: DEFAULT_HOLDOVER_TIMEOUT_US,
            max_history_len: DEFAULT_MAX_HISTORY_LEN,
        }
    }
}

impl PllConfig {
    pub fn validate(&self) -> Result<(), PllError> {
        if self.ppqn == 0 {
            return Err(PllError::InvalidConfig("每拍脉冲数必须大于零"));
        }
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm < BPM_ABSOLUTE_MIN
            || self.max_bpm > BPM_ABSOLUTE_MAX
            || self.min_bpm >= self.max_bpm
        {
            return Err(PllError::InvalidConfig("速度上下限区间不合法"));
        }
        if !self.nominal_bpm.is_finite()
            || self.nominal_bpm < self.min_bpm
            || self.nominal_bpm > self.max_bpm
        {
            return Err(PllError::InvalidBpm("标称速度超出允许范围"));
        }
        if !self.natural_freq_hz.is_finite() || self.natural_freq_hz <= 0.0 {
            return Err(PllError::InvalidConfig("环路自然频率必须为正有限数"));
        }
        if !self.damping_ratio.is_finite() || self.damping_ratio < 0.25 || self.damping_ratio > 4.0
        {
            return Err(PllError::InvalidConfig("阻尼比必须在 0.25 至 4.0 之间"));
        }
        if !self.outlier_ratio_threshold.is_finite()
            || self.outlier_ratio_threshold <= 0.0
            || self.outlier_ratio_threshold >= 1.0
        {
            return Err(PllError::InvalidConfig("离群比例阈值必须在 0 至 1 之间"));
        }
        if !self.outlier_abs_floor_us.is_finite() || self.outlier_abs_floor_us <= 0.0 {
            return Err(PllError::InvalidConfig("离群绝对下限必须大于零"));
        }
        if !self.outlier_sigma_multiplier.is_finite() || self.outlier_sigma_multiplier <= 0.0 {
            return Err(PllError::InvalidConfig("离群标准差倍数必须大于零"));
        }
        if self.max_consecutive_outliers == 0 {
            return Err(PllError::InvalidConfig("连续离群上限必须大于零"));
        }
        if !self.lock_phase_error_us.is_finite()
            || !self.unlock_phase_error_us.is_finite()
            || self.lock_phase_error_us <= 0.0
            || self.unlock_phase_error_us < self.lock_phase_error_us
        {
            return Err(PllError::InvalidConfig("锁定与失锁相位误差阈值关系不合法"));
        }
        if !self.lock_freq_drift_ppm.is_finite() || self.lock_freq_drift_ppm <= 0.0 {
            return Err(PllError::InvalidConfig("锁定频偏阈值必须大于零"));
        }
        if self.lock_confirm_pulses == 0 || self.unlock_confirm_pulses == 0 {
            return Err(PllError::InvalidConfig("状态确认脉冲数必须大于零"));
        }
        if self.holdover_timeout_us == 0 {
            return Err(PllError::InvalidConfig("失锁保持超时时间必须大于零"));
        }
        if self.max_history_len < MIN_HISTORY_LEN || self.max_history_len > MAX_HISTORY_LEN_LIMIT {
            return Err(PllError::InvalidConfig("误差历史窗口长度超出允许范围"));
        }
        Ok(())
    }

    pub fn period_us_for_bpm(&self, bpm: f64) -> Result<f64, PllError> {
        if !bpm.is_finite() || bpm < self.min_bpm || bpm > self.max_bpm {
            return Err(PllError::InvalidBpm("目标速度超出允许范围"));
        }
        Ok(US_PER_MINUTE / (bpm * f64::from(self.ppqn)))
    }

    pub fn bpm_for_period_us(&self, period_us: f64) -> Result<f64, PllError> {
        if !period_us.is_finite() || period_us <= 0.0 {
            return Err(PllError::InvalidBpm("脉冲周期必须为正有限数"));
        }
        Ok(US_PER_MINUTE / (period_us * f64::from(self.ppqn)))
    }

    pub fn loop_gains(&self, pulse_period_us: f64) -> (f64, f64) {
        let period_s = (pulse_period_us / US_PER_SECOND).max(1e-6);
        let raw_omega = 2.0 * PI * self.natural_freq_hz * period_s;
        let omega = raw_omega.clamp(MIN_OMEGA_NORM, MAX_OMEGA_NORM);
        let zeta = self.damping_ratio;
        let theta = omega / (zeta + 0.25 / zeta);
        let denom = 1.0 + 2.0 * zeta * theta + theta * theta;
        let kp = (4.0 * zeta * theta) / denom;
        let ki = (4.0 * theta * theta) / denom;
        (kp, ki)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PulseOutcome {
    Initialized {
        timestamp_us: u64,
        estimated_bpm: f64,
    },
    Accepted {
        timestamp_us: u64,
        raw_period_us: f64,
        filtered_period_us: f64,
        phase_error_us: f64,
        estimated_bpm: f64,
        drift_ppm: f64,
        state: PllLockState,
    },
    Rejected {
        timestamp_us: u64,
        reason: PulseRejectReason,
        deviation_us: f64,
        consecutive_outliers: u32,
        state: PllLockState,
    },
    Reacquired {
        timestamp_us: u64,
        estimated_bpm: f64,
        state: PllLockState,
    },
    TransportChanged {
        timestamp_us: u64,
        running: bool,
        state: PllLockState,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllSnapshot {
    pub state: PllLockState,
    pub running: bool,
    pub estimated_bpm: f64,
    pub nominal_bpm: f64,
    pub estimated_period_us: f64,
    pub predicted_next_ts_us: f64,
    pub last_accepted_ts_us: Option<u64>,
    pub last_phase_error_us: f64,
    pub rms_jitter_us: f64,
    pub max_abs_jitter_us: f64,
    pub drift_ppm: f64,
    pub accepted_pulses: u64,
    pub rejected_pulses: u64,
    pub holdover_ticks: u64,
    pub pulse_index: u64,
    pub consecutive_outliers: u32,
    pub last_reject_reason: Option<PulseRejectReason>,
}

#[derive(Debug, Clone)]
pub struct MidiClockPllTracker {
    config: PllConfig,
    state: PllLockState,
    running: bool,
    estimated_period_us: f64,
    predicted_next_ts_us: f64,
    last_accepted_ts_us: Option<u64>,
    last_any_ts_us: Option<u64>,
    last_outlier_ts_us: Option<u64>,
    last_phase_error_us: f64,
    last_period_delta_us: f64,
    max_abs_jitter_us: f64,
    accepted_pulses: u64,
    rejected_pulses: u64,
    holdover_ticks: u64,
    pulse_index: u64,
    lock_streak: u32,
    unlock_streak: u32,
    consecutive_outliers: u32,
    last_reject_reason: Option<PulseRejectReason>,
    error_history_us: VecDeque<f64>,
    reject_counts: BTreeMap<PulseRejectReason, u64>,
}

impl MidiClockPllTracker {
    pub fn new(config: PllConfig) -> Result<Self, PllError> {
        config.validate()?;
        let initial_period_us = config.period_us_for_bpm(config.nominal_bpm)?;
        Ok(Self {
            config,
            state: PllLockState::Unlocked,
            running: false,
            estimated_period_us: initial_period_us,
            predicted_next_ts_us: 0.0,
            last_accepted_ts_us: None,
            last_any_ts_us: None,
            last_outlier_ts_us: None,
            last_phase_error_us: 0.0,
            last_period_delta_us: 0.0,
            max_abs_jitter_us: 0.0,
            accepted_pulses: 0,
            rejected_pulses: 0,
            holdover_ticks: 0,
            pulse_index: 0,
            lock_streak: 0,
            unlock_streak: 0,
            consecutive_outliers: 0,
            last_reject_reason: None,
            error_history_us: VecDeque::new(),
            reject_counts: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &PllConfig {
        &self.config
    }

    pub fn state(&self) -> PllLockState {
        self.state
    }

    pub fn running(&self) -> bool {
        self.running
    }

    pub fn song_position_ppqn(&self) -> u64 {
        self.pulse_index
    }

    pub fn reject_counts(&self) -> &BTreeMap<PulseRejectReason, u64> {
        &self.reject_counts
    }

    pub fn set_nominal_bpm(&mut self, bpm: f64) -> Result<(), PllError> {
        let period = self.config.period_us_for_bpm(bpm)?;
        self.config.nominal_bpm = bpm;
        if self.last_accepted_ts_us.is_none() {
            self.estimated_period_us = period;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        let fallback_period =
            US_PER_MINUTE / (self.config.nominal_bpm * f64::from(self.config.ppqn));
        self.state = PllLockState::Unlocked;
        self.running = false;
        self.estimated_period_us = fallback_period;
        self.predicted_next_ts_us = 0.0;
        self.last_accepted_ts_us = None;
        self.last_any_ts_us = None;
        self.last_outlier_ts_us = None;
        self.last_phase_error_us = 0.0;
        self.last_period_delta_us = 0.0;
        self.max_abs_jitter_us = 0.0;
        self.accepted_pulses = 0;
        self.rejected_pulses = 0;
        self.holdover_ticks = 0;
        self.pulse_index = 0;
        self.lock_streak = 0;
        self.unlock_streak = 0;
        self.consecutive_outliers = 0;
        self.last_reject_reason = None;
        self.error_history_us.clear();
        self.reject_counts.clear();
    }

    pub fn on_message(
        &mut self,
        msg: MidiClockMsg,
        timestamp_us: u64,
    ) -> Result<PulseOutcome, PllError> {
        match msg {
            MidiClockMsg::TimingClock => self.on_timing_clock(timestamp_us),
            MidiClockMsg::Start => {
                self.validate_monotonic_if_needed(timestamp_us)?;
                self.pulse_index = 0;
                self.running = true;
                self.lock_streak = 0;
                self.unlock_streak = 0;
                self.consecutive_outliers = 0;
                self.last_accepted_ts_us = None;
                self.last_outlier_ts_us = None;
                self.last_any_ts_us = Some(timestamp_us);
                self.error_history_us.clear();
                self.state = PllLockState::Acquiring;
                Ok(PulseOutcome::TransportChanged {
                    timestamp_us,
                    running: true,
                    state: self.state,
                })
            }
            MidiClockMsg::Continue => {
                self.validate_monotonic_if_needed(timestamp_us)?;
                self.running = true;
                self.last_any_ts_us = Some(timestamp_us);
                if matches!(self.state, PllLockState::Holdover | PllLockState::Unlocked) {
                    self.state = PllLockState::Acquiring;
                }
                Ok(PulseOutcome::TransportChanged {
                    timestamp_us,
                    running: true,
                    state: self.state,
                })
            }
            MidiClockMsg::Stop => {
                self.validate_monotonic_if_needed(timestamp_us)?;
                self.running = false;
                self.last_any_ts_us = Some(timestamp_us);
                if matches!(self.state, PllLockState::Locked | PllLockState::Acquiring) {
                    self.state = PllLockState::Holdover;
                }
                Ok(PulseOutcome::TransportChanged {
                    timestamp_us,
                    running: false,
                    state: self.state,
                })
            }
        }
    }

    pub fn on_timing_clock(&mut self, timestamp_us: u64) -> Result<PulseOutcome, PllError> {
        if self.state == PllLockState::Faulted {
            return Ok(self.record_rejection(timestamp_us, PulseRejectReason::InvalidState, 0.0));
        }

        let Some(prev_ts) = self.last_accepted_ts_us else {
            if let Some(any_ts) = self.last_any_ts_us
                && timestamp_us < any_ts
            {
                return Ok(self.record_rejection(
                    timestamp_us,
                    PulseRejectReason::NonMonotonicTimestamp,
                    (any_ts - timestamp_us) as f64,
                ));
            }
            let init_period = self.config.period_us_for_bpm(self.config.nominal_bpm)?;
            self.estimated_period_us = init_period;
            self.predicted_next_ts_us = timestamp_us as f64 + init_period;
            self.last_accepted_ts_us = Some(timestamp_us);
            self.last_any_ts_us = Some(timestamp_us);
            self.last_outlier_ts_us = None;
            self.accepted_pulses = self.accepted_pulses.saturating_add(1);
            self.pulse_index = self.pulse_index.saturating_add(1);
            self.state = PllLockState::Acquiring;
            let bpm = self.config.bpm_for_period_us(self.estimated_period_us)?;
            return Ok(PulseOutcome::Initialized {
                timestamp_us,
                estimated_bpm: bpm,
            });
        };

        if timestamp_us <= prev_ts {
            return Ok(self.record_rejection(
                timestamp_us,
                PulseRejectReason::NonMonotonicTimestamp,
                (prev_ts.saturating_sub(timestamp_us)) as f64,
            ));
        }

        self.last_any_ts_us = Some(timestamp_us);

        if self.state == PllLockState::Holdover && self.accepted_pulses >= 1 {
            self.state = PllLockState::Acquiring;
            self.lock_streak = 0;
            self.unlock_streak = 0;
            self.predicted_next_ts_us = timestamp_us as f64 + self.estimated_period_us;
            self.last_accepted_ts_us = Some(timestamp_us);
            self.last_outlier_ts_us = None;
            self.accepted_pulses = self.accepted_pulses.saturating_add(1);
            self.pulse_index = self.pulse_index.saturating_add(1);
            self.consecutive_outliers = 0;
            let bpm = self.config.bpm_for_period_us(self.estimated_period_us)?;
            return Ok(PulseOutcome::Reacquired {
                timestamp_us,
                estimated_bpm: bpm,
                state: self.state,
            });
        }

        let raw_period_us = (timestamp_us - prev_ts) as f64;
        let min_period_us = US_PER_MINUTE / (self.config.max_bpm * f64::from(self.config.ppqn));
        let max_period_us = US_PER_MINUTE / (self.config.min_bpm * f64::from(self.config.ppqn));

        if raw_period_us < min_period_us {
            return Ok(self.record_rejection(
                timestamp_us,
                PulseRejectReason::BelowMinPeriod,
                min_period_us - raw_period_us,
            ));
        }
        if raw_period_us > max_period_us {
            return Ok(self.record_rejection(
                timestamp_us,
                PulseRejectReason::AboveMaxPeriod,
                raw_period_us - max_period_us,
            ));
        }

        let phase_error_us = timestamp_us as f64 - self.predicted_next_ts_us;
        let period_error_us = raw_period_us - self.estimated_period_us;

        if self.accepted_pulses >= 2 && self.is_outlier(raw_period_us, phase_error_us) {
            if self.consecutive_outliers.saturating_add(1) >= self.config.max_consecutive_outliers {
                let reacquire_period = match self.last_outlier_ts_us {
                    Some(prev_outlier) if timestamp_us > prev_outlier => {
                        let span = (timestamp_us - prev_outlier) as f64;
                        span.clamp(min_period_us, max_period_us)
                    }
                    _ => raw_period_us.clamp(min_period_us, max_period_us),
                };
                self.estimated_period_us = reacquire_period;
                self.predicted_next_ts_us = timestamp_us as f64 + self.estimated_period_us;
                self.last_accepted_ts_us = Some(timestamp_us);
                self.last_outlier_ts_us = None;
                self.last_phase_error_us = 0.0;
                self.last_period_delta_us = 0.0;
                self.consecutive_outliers = 0;
                self.lock_streak = 0;
                self.unlock_streak = 0;
                self.error_history_us.clear();
                self.accepted_pulses = self.accepted_pulses.saturating_add(1);
                self.pulse_index = self.pulse_index.saturating_add(1);
                self.state = PllLockState::Acquiring;
                let bpm = self.config.bpm_for_period_us(self.estimated_period_us)?;
                return Ok(PulseOutcome::Reacquired {
                    timestamp_us,
                    estimated_bpm: bpm,
                    state: self.state,
                });
            }
            self.last_outlier_ts_us = Some(timestamp_us);
            return Ok(self.record_rejection(
                timestamp_us,
                PulseRejectReason::JitterOutlier,
                phase_error_us.abs().max(period_error_us.abs()),
            ));
        }

        self.consecutive_outliers = 0;
        self.last_outlier_ts_us = None;

        let prev_period = self.estimated_period_us;
        if self.accepted_pulses == 1 {
            self.estimated_period_us = raw_period_us.clamp(min_period_us, max_period_us);
            self.predicted_next_ts_us = timestamp_us as f64 + self.estimated_period_us;
            self.last_phase_error_us = 0.0;
            self.last_period_delta_us = 0.0;
        } else {
            let (kp, ki) = self.config.loop_gains(self.estimated_period_us);
            let next_period = (self.estimated_period_us + ki * phase_error_us)
                .clamp(min_period_us, max_period_us);
            self.estimated_period_us = next_period;
            self.predicted_next_ts_us =
                self.predicted_next_ts_us + self.estimated_period_us + kp * phase_error_us;
            self.last_phase_error_us = phase_error_us;
            self.last_period_delta_us = self.estimated_period_us - prev_period;
        }

        self.last_accepted_ts_us = Some(timestamp_us);
        self.accepted_pulses = self.accepted_pulses.saturating_add(1);
        self.pulse_index = self.pulse_index.saturating_add(1);
        self.push_error_sample(self.last_phase_error_us);
        if self.last_phase_error_us.abs() > self.max_abs_jitter_us {
            self.max_abs_jitter_us = self.last_phase_error_us.abs();
        }

        let drift_ppm = self.current_drift_ppm();
        self.update_lock_state(self.last_phase_error_us.abs(), drift_ppm.abs());
        let bpm = self.config.bpm_for_period_us(self.estimated_period_us)?;

        Ok(PulseOutcome::Accepted {
            timestamp_us,
            raw_period_us,
            filtered_period_us: self.estimated_period_us,
            phase_error_us: self.last_phase_error_us,
            estimated_bpm: bpm,
            drift_ppm,
            state: self.state,
        })
    }

    pub fn poll_holdover(&mut self, now_us: u64) -> Result<PllLockState, PllError> {
        let Some(last_ts) = self.last_accepted_ts_us else {
            return Ok(self.state);
        };
        if now_us < last_ts {
            return Err(PllError::InvalidTimestamp("查询时间早于最近采样脉冲"));
        }
        let elapsed_us = now_us - last_ts;
        if elapsed_us >= self.config.holdover_timeout_us
            && matches!(self.state, PllLockState::Locked | PllLockState::Acquiring)
        {
            self.state = PllLockState::Holdover;
            self.lock_streak = 0;
            self.unlock_streak = 0;
            self.holdover_ticks = self.holdover_ticks.saturating_add(1);
        } else if self.state == PllLockState::Holdover
            && elapsed_us >= self.config.holdover_timeout_us
        {
            self.holdover_ticks = self.holdover_ticks.saturating_add(1);
        }
        Ok(self.state)
    }

    pub fn predict_pulse_time_us(&self, pulses_ahead: u32) -> Option<f64> {
        let _ = self.last_accepted_ts_us?;
        let extra = f64::from(pulses_ahead.saturating_sub(1)) * self.estimated_period_us;
        if pulses_ahead == 0 {
            self.last_accepted_ts_us.map(|ts| ts as f64)
        } else {
            Some(self.predicted_next_ts_us + extra)
        }
    }

    pub fn rms_jitter_us(&self) -> f64 {
        if self.error_history_us.is_empty() {
            return 0.0;
        }
        let sum_sq: f64 = self.error_history_us.iter().map(|e| e * e).sum();
        (sum_sq / self.error_history_us.len() as f64).sqrt()
    }

    pub fn median_abs_deviation_us(&self) -> f64 {
        if self.error_history_us.is_empty() {
            return 0.0;
        }
        let mut sorted: Vec<f64> = self.error_history_us.iter().copied().collect();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let median = sorted[sorted.len() / 2];
        let mut abs_devs: Vec<f64> = sorted.iter().map(|v| (v - median).abs()).collect();
        abs_devs.sort_by(|a, b| a.total_cmp(b));
        abs_devs[abs_devs.len() / 2]
    }

    pub fn snapshot(&self) -> PllSnapshot {
        let bpm = US_PER_MINUTE / (self.estimated_period_us * f64::from(self.config.ppqn));
        PllSnapshot {
            state: self.state,
            running: self.running,
            estimated_bpm: bpm,
            nominal_bpm: self.config.nominal_bpm,
            estimated_period_us: self.estimated_period_us,
            predicted_next_ts_us: self.predicted_next_ts_us,
            last_accepted_ts_us: self.last_accepted_ts_us,
            last_phase_error_us: self.last_phase_error_us,
            rms_jitter_us: self.rms_jitter_us(),
            max_abs_jitter_us: self.max_abs_jitter_us,
            drift_ppm: self.current_drift_ppm(),
            accepted_pulses: self.accepted_pulses,
            rejected_pulses: self.rejected_pulses,
            holdover_ticks: self.holdover_ticks,
            pulse_index: self.pulse_index,
            consecutive_outliers: self.consecutive_outliers,
            last_reject_reason: self.last_reject_reason,
        }
    }

    fn validate_monotonic_if_needed(&self, timestamp_us: u64) -> Result<(), PllError> {
        if let Some(last_any) = self.last_any_ts_us
            && timestamp_us < last_any
        {
            return Err(PllError::InvalidTimestamp("控制消息时间戳回退"));
        }
        Ok(())
    }

    fn is_outlier(&self, raw_period_us: f64, phase_error_us: f64) -> bool {
        let est = self.estimated_period_us.max(1.0);
        let ratio_dev = (raw_period_us - est).abs() / est;
        let abs_phase = phase_error_us.abs();

        if raw_period_us < est * MIN_GAP_RATIO || raw_period_us > est * MAX_GAP_RATIO {
            return true;
        }
        if ratio_dev > self.config.outlier_ratio_threshold
            && abs_phase > self.config.outlier_abs_floor_us
        {
            return true;
        }
        if self.error_history_us.len() >= MIN_HISTORY_LEN {
            let mad = self.median_abs_deviation_us();
            let sigma = (mad * MAD_SCALE_FACTOR).max(MIN_SIGMA_FLOOR_US);
            let gate = (sigma * self.config.outlier_sigma_multiplier)
                .max(self.config.outlier_abs_floor_us);
            if abs_phase > gate && (raw_period_us - est).abs() > gate {
                return true;
            }
        }
        false
    }

    fn push_error_sample(&mut self, error_us: f64) {
        if self.error_history_us.len() >= self.config.max_history_len {
            let _ = self.error_history_us.pop_front();
        }
        self.error_history_us.push_back(error_us);
    }

    fn current_drift_ppm(&self) -> f64 {
        let nominal_period =
            US_PER_MINUTE / (self.config.nominal_bpm * f64::from(self.config.ppqn));
        if nominal_period <= 0.0 {
            return 0.0;
        }
        ((self.estimated_period_us - nominal_period) / nominal_period) * US_PER_SECOND
    }

    fn update_lock_state(&mut self, abs_phase_error_us: f64, abs_drift_ppm: f64) {
        let within_lock = abs_phase_error_us <= self.config.lock_phase_error_us
            && abs_drift_ppm <= self.config.lock_freq_drift_ppm;
        let exceeds_unlock = abs_phase_error_us > self.config.unlock_phase_error_us;

        match self.state {
            PllLockState::Unlocked | PllLockState::Acquiring | PllLockState::Holdover => {
                if within_lock {
                    self.lock_streak = self.lock_streak.saturating_add(1);
                    self.unlock_streak = 0;
                    if self.lock_streak >= self.config.lock_confirm_pulses {
                        self.state = PllLockState::Locked;
                    } else {
                        self.state = PllLockState::Acquiring;
                    }
                } else {
                    self.lock_streak = 0;
                    self.state = PllLockState::Acquiring;
                }
            }
            PllLockState::Locked => {
                if exceeds_unlock {
                    self.unlock_streak = self.unlock_streak.saturating_add(1);
                    if self.unlock_streak >= self.config.unlock_confirm_pulses {
                        self.state = PllLockState::Holdover;
                        self.lock_streak = 0;
                        self.unlock_streak = 0;
                    }
                } else {
                    self.unlock_streak = 0;
                }
            }
            PllLockState::Faulted => {}
        }
    }

    fn record_rejection(
        &mut self,
        timestamp_us: u64,
        reason: PulseRejectReason,
        deviation_us: f64,
    ) -> PulseOutcome {
        self.rejected_pulses = self.rejected_pulses.saturating_add(1);
        self.consecutive_outliers = self.consecutive_outliers.saturating_add(1);
        self.last_reject_reason = Some(reason);
        let count = self.reject_counts.entry(reason).or_insert(0);
        *count = count.saturating_add(1);
        PulseOutcome::Rejected {
            timestamp_us,
            reason,
            deviation_us,
            consecutive_outliers: self.consecutive_outliers,
            state: self.state,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClockTrackerRegistry {
    max_sources: usize,
    trackers: BTreeMap<ClockSourceId, MidiClockPllTracker>,
}

impl ClockTrackerRegistry {
    pub fn new(max_sources: usize) -> Result<Self, PllError> {
        if max_sources == 0 || max_sources > MAX_REGISTRY_SOURCES_LIMIT {
            return Err(PllError::InvalidConfig("时钟源注册表容量超出允许范围"));
        }
        Ok(Self {
            max_sources,
            trackers: BTreeMap::new(),
        })
    }

    pub fn len(&self) -> usize {
        self.trackers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.trackers.is_empty()
    }

    pub fn register(&mut self, id: ClockSourceId, config: PllConfig) -> Result<(), PllError> {
        if self.trackers.contains_key(&id) {
            return Err(PllError::DuplicateSource(id.raw()));
        }
        if self.trackers.len() >= self.max_sources {
            return Err(PllError::SourceLimitExceeded(self.max_sources));
        }
        let tracker = MidiClockPllTracker::new(config)?;
        let _ = self.trackers.insert(id, tracker);
        Ok(())
    }

    pub fn unregister(&mut self, id: ClockSourceId) -> Result<(), PllError> {
        if self.trackers.remove(&id).is_none() {
            return Err(PllError::UnknownSource(id.raw()));
        }
        Ok(())
    }

    pub fn process(
        &mut self,
        id: ClockSourceId,
        msg: MidiClockMsg,
        timestamp_us: u64,
    ) -> Result<PulseOutcome, PllError> {
        let tracker = self
            .trackers
            .get_mut(&id)
            .ok_or_else(|| PllError::UnknownSource(id.raw()))?;
        tracker.on_message(msg, timestamp_us)
    }

    pub fn poll_all_holdover(
        &mut self,
        now_us: u64,
    ) -> Result<BTreeMap<ClockSourceId, PllLockState>, PllError> {
        let mut states = BTreeMap::new();
        for (id, tracker) in &mut self.trackers {
            let state = tracker.poll_holdover(now_us)?;
            let _ = states.insert(*id, state);
        }
        Ok(states)
    }

    pub fn locked_sources(&self) -> BTreeSet<ClockSourceId> {
        let mut set = BTreeSet::new();
        for (id, tracker) in &self.trackers {
            if tracker.state() == PllLockState::Locked {
                let _ = set.insert(*id);
            }
        }
        set
    }

    pub fn snapshot(&self, id: ClockSourceId) -> Result<PllSnapshot, PllError> {
        let tracker = self
            .trackers
            .get(&id)
            .ok_or_else(|| PllError::UnknownSource(id.raw()))?;
        Ok(tracker.snapshot())
    }

    pub fn select_primary_source(&self) -> Option<ClockSourceId> {
        let mut best_locked: Option<(ClockSourceId, f64)> = None;
        let mut best_acquiring: Option<(ClockSourceId, f64)> = None;

        for (id, tracker) in &self.trackers {
            let jitter = tracker.rms_jitter_us();
            match tracker.state() {
                PllLockState::Locked => {
                    if best_locked.is_none_or(|(_, best)| jitter < best) {
                        best_locked = Some((*id, jitter));
                    }
                }
                PllLockState::Acquiring => {
                    if best_acquiring.is_none_or(|(_, best)| jitter < best) {
                        best_acquiring = Some((*id, jitter));
                    }
                }
                PllLockState::Unlocked | PllLockState::Holdover | PllLockState::Faulted => {}
            }
        }

        best_locked.or(best_acquiring).map(|(id, _)| id)
    }
}

#[cfg(test)]
mod tests;
