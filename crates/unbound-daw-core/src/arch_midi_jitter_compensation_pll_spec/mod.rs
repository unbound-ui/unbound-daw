use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_PPQN: u32 = 24;
const MIN_PPQN: u32 = 1;
const MAX_PPQN: u32 = 960;
const DEFAULT_NOMINAL_BPM: f64 = 120.0;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_BANDWIDTH_HZ: f64 = 0.05;
const MAX_BANDWIDTH_HZ: f64 = 20.0;
const MIN_DAMPING_RATIO: f64 = 0.2;
const MAX_DAMPING_RATIO: f64 = 4.0;
const MIN_DRIFT_PPM_LIMIT: f64 = 10.0;
const MAX_DRIFT_PPM_LIMIT: f64 = 50_000.0;
const MIN_OUTLIER_RATIO: f64 = 0.02;
const MAX_OUTLIER_RATIO: f64 = 0.90;
const MIN_OUTLIER_SIGMA: f64 = 1.5;
const MAX_OUTLIER_SIGMA: f64 = 20.0;
const MAX_STATS_WINDOW: usize = 512;
const MIN_STATS_WINDOW: usize = 5;
const MAX_HISTORY_RECORDS: usize = 256;
const MAX_PREDICTION_BATCH: usize = 1024;
const MAX_OMEGA_NORMALIZED: f64 = 0.85;
const MIN_OMEGA_NORMALIZED: f64 = 0.0001;
const MAD_NORMAL_SCALE: f64 = 1.4826;
const TWO_PI: f64 = 6.283_185_307_179_586;
const PPM_SCALE: f64 = 1_000_000.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum MidiClockPllError {
    InvalidSampleRate(f64),
    InvalidPpqn(u32),
    InvalidBpm(f64),
    InvalidBandwidth(f64),
    InvalidDampingRatio(f64),
    InvalidPpmLimit(f64),
    InvalidOutlierThreshold(String),
    InvalidLockThresholds(String),
    InvalidWindowCapacity(usize),
    InvalidTimestamp(f64),
    NonMonotonicTimestamp { previous: f64, incoming: f64 },
    InvalidPredictionCount(usize),
    InvalidBufferFrames(u32),
    UnsupportedMidiStatus(u8),
    UninitializedClock,
    ClockUnlocked,
    SubSampleOverflow(f64),
    InvalidPhasePosition(f64),
}

impl MidiClockPllError {
    pub fn code(&self) -> u32 {
        match self {
            Self::InvalidSampleRate(_) => 1401,
            Self::InvalidPpqn(_) => 1402,
            Self::InvalidBpm(_) => 1403,
            Self::InvalidBandwidth(_) => 1404,
            Self::InvalidDampingRatio(_) => 1405,
            Self::InvalidPpmLimit(_) => 1406,
            Self::InvalidOutlierThreshold(_) => 1407,
            Self::InvalidLockThresholds(_) => 1408,
            Self::InvalidWindowCapacity(_) => 1409,
            Self::InvalidTimestamp(_) => 1410,
            Self::NonMonotonicTimestamp { .. } => 1411,
            Self::InvalidPredictionCount(_) => 1412,
            Self::InvalidBufferFrames(_) => 1413,
            Self::UnsupportedMidiStatus(_) => 1414,
            Self::UninitializedClock => 1415,
            Self::ClockUnlocked => 1416,
            Self::SubSampleOverflow(_) => 1417,
            Self::InvalidPhasePosition(_) => 1418,
        }
    }
}

impl fmt::Display for MidiClockPllError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "采样率无效：{sr} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidPpqn(ppqn) => {
                write!(
                    f,
                    "每四分音符脉冲数无效：{ppqn}，允许范围为 {MIN_PPQN} 至 {MAX_PPQN}"
                )
            }
            Self::InvalidBpm(bpm) => {
                write!(
                    f,
                    "标称速度无效：{bpm} BPM，允许范围为 {MIN_BPM} 至 {MAX_BPM} BPM"
                )
            }
            Self::InvalidBandwidth(bw) => {
                write!(
                    f,
                    "环路带宽无效：{bw} Hz，允许范围为 {MIN_BANDWIDTH_HZ} 至 {MAX_BANDWIDTH_HZ} Hz"
                )
            }
            Self::InvalidDampingRatio(zeta) => {
                write!(
                    f,
                    "阻尼系数无效：{zeta}，允许范围为 {MIN_DAMPING_RATIO} 至 {MAX_DAMPING_RATIO}"
                )
            }
            Self::InvalidPpmLimit(limit) => {
                write!(
                    f,
                    "漂移 PPM 上限无效：{limit}，允许范围为 {MIN_DRIFT_PPM_LIMIT} 至 {MAX_DRIFT_PPM_LIMIT}"
                )
            }
            Self::InvalidOutlierThreshold(detail) => {
                write!(f, "异常抖动抑制阈值配置无效：{detail}")
            }
            Self::InvalidLockThresholds(detail) => {
                write!(f, "锁定与失锁阈值配置无效：{detail}")
            }
            Self::InvalidWindowCapacity(cap) => {
                write!(
                    f,
                    "统计窗口容量无效：{cap}，允许范围为 {MIN_STATS_WINDOW} 至 {MAX_STATS_WINDOW}"
                )
            }
            Self::InvalidTimestamp(ts) => {
                write!(f, "脉冲时间戳无效：{ts}，必须为非负有限浮点数")
            }
            Self::NonMonotonicTimestamp { previous, incoming } => {
                write!(f, "脉冲时间戳非单调递增：前序 {previous}，当前 {incoming}")
            }
            Self::InvalidPredictionCount(count) => {
                write!(
                    f,
                    "预测脉冲数量无效：{count}，允许范围为 1 至 {MAX_PREDICTION_BATCH}"
                )
            }
            Self::InvalidBufferFrames(frames) => {
                write!(f, "音频块帧数无效：{frames}，必须大于 0")
            }
            Self::UnsupportedMidiStatus(status) => {
                write!(f, "不支持的 MIDI 实时时钟状态字节：0x{status:02X}")
            }
            Self::UninitializedClock => {
                write!(f, "锁相环尚未收到有效 MIDI 时钟脉冲，无法执行预测")
            }
            Self::ClockUnlocked => {
                write!(f, "外部 MIDI 时钟当前处于失锁或停止状态，预测已中止")
            }
            Self::SubSampleOverflow(value) => {
                write!(f, "亚采样时间戳转换溢出：{value}")
            }
            Self::InvalidPhasePosition(phase) => {
                write!(f, "脉冲相位位置无效：{phase}，必须为有限数值")
            }
        }
    }
}

impl Error for MidiClockPllError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoopBandwidthMode {
    FastAcquisition,
    BalancedTracking,
    UltraSmooth,
    Custom,
}

impl LoopBandwidthMode {
    pub fn default_bandwidth_hz(self) -> f64 {
        match self {
            Self::FastAcquisition => 3.5,
            Self::BalancedTracking => 1.2,
            Self::UltraSmooth => 0.35,
            Self::Custom => 1.2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FastAcquisition => "快速捕获",
            Self::BalancedTracking => "均衡追踪",
            Self::UltraSmooth => "超平滑滤波",
            Self::Custom => "自定义带宽",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutlierPolicy {
    RejectAndHold,
    SoftClamp,
    ForceResyncOnBurst,
}

impl OutlierPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RejectAndHold => "拒绝异常并保持周期",
            Self::SoftClamp => "软限幅衰减更新",
            Self::ForceResyncOnBurst => "连续异常强制重捕获",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutlierReason {
    None,
    RelativeRatioExceeded,
    RobustSigmaExceeded,
    NegativeOrZeroDelta,
    TempoJumpBurst,
}

impl OutlierReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "正常脉冲",
            Self::RelativeRatioExceeded => "周期相对偏差超限",
            Self::RobustSigmaExceeded => "稳健标准差偏离超限",
            Self::NegativeOrZeroDelta => "脉冲间隔非正",
            Self::TempoJumpBurst => "连续突跳触发重同步",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockLockState {
    Idle,
    Acquiring,
    Locked,
    Holdover,
    Unlocked,
}

impl ClockLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲待机",
            Self::Acquiring => "捕获同步中",
            Self::Locked => "已稳定锁定",
            Self::Holdover => "短时保持",
            Self::Unlocked => "已失锁",
        }
    }

    pub fn is_predictable(self) -> bool {
        matches!(self, Self::Acquiring | Self::Locked | Self::Holdover)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiClockRealtimeByte {
    TimingClock,
    Start,
    Continue,
    Stop,
    ActiveSensing,
}

impl MidiClockRealtimeByte {
    pub fn from_status(status: u8) -> Result<Self, MidiClockPllError> {
        match status {
            0xF8 => Ok(Self::TimingClock),
            0xFA => Ok(Self::Start),
            0xFB => Ok(Self::Continue),
            0xFC => Ok(Self::Stop),
            0xFE => Ok(Self::ActiveSensing),
            other => Err(MidiClockPllError::UnsupportedMidiStatus(other)),
        }
    }

    pub fn to_status(self) -> u8 {
        match self {
            Self::TimingClock => 0xF8,
            Self::Start => 0xFA,
            Self::Continue => 0xFB,
            Self::Stop => 0xFC,
            Self::ActiveSensing => 0xFE,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TimingClock => "MIDI 时钟脉冲",
            Self::Start => "播放启动",
            Self::Continue => "播放继续",
            Self::Stop => "播放停止",
            Self::ActiveSensing => "活性检测心跳",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllLoopConfig {
    pub sample_rate_hz: f64,
    pub ppqn: u32,
    pub nominal_bpm: f64,
    pub bandwidth_mode: LoopBandwidthMode,
    pub loop_bandwidth_hz: f64,
    pub damping_ratio: f64,
    pub max_drift_ppm: f64,
    pub outlier_policy: OutlierPolicy,
    pub outlier_reject_ratio: f64,
    pub outlier_sigma_threshold: f64,
    pub consecutive_outliers_for_relock: u32,
    pub lock_phase_tolerance_samples: f64,
    pub lock_consecutive_pulses: u32,
    pub unlock_phase_tolerance_samples: f64,
    pub unlock_consecutive_pulses: u32,
    pub holdover_timeout_periods: f64,
    pub unlock_timeout_periods: f64,
    pub stats_window_size: usize,
    pub enable_auto_bandwidth_switch: bool,
    pub acquisition_bandwidth_multiplier: f64,
}

impl Default for PllLoopConfig {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ, DEFAULT_NOMINAL_BPM)
    }
}

impl PllLoopConfig {
    pub fn new(sample_rate_hz: f64, nominal_bpm: f64) -> Self {
        let mode = LoopBandwidthMode::BalancedTracking;
        Self {
            sample_rate_hz,
            ppqn: DEFAULT_PPQN,
            nominal_bpm,
            bandwidth_mode: mode,
            loop_bandwidth_hz: mode.default_bandwidth_hz(),
            damping_ratio: 0.707_106_78,
            max_drift_ppm: 5_000.0,
            outlier_policy: OutlierPolicy::RejectAndHold,
            outlier_reject_ratio: 0.25,
            outlier_sigma_threshold: 4.0,
            consecutive_outliers_for_relock: 4,
            lock_phase_tolerance_samples: 8.0,
            lock_consecutive_pulses: 6,
            unlock_phase_tolerance_samples: 64.0,
            unlock_consecutive_pulses: 4,
            holdover_timeout_periods: 2.5,
            unlock_timeout_periods: 8.0,
            stats_window_size: 48,
            enable_auto_bandwidth_switch: true,
            acquisition_bandwidth_multiplier: 2.0,
        }
    }

    pub fn nominal_period_samples(&self) -> f64 {
        (60.0 * self.sample_rate_hz) / (self.nominal_bpm * f64::from(self.ppqn))
    }

    pub fn validate(&self) -> Result<(), MidiClockPllError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(MidiClockPllError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.ppqn < MIN_PPQN || self.ppqn > MAX_PPQN {
            return Err(MidiClockPllError::InvalidPpqn(self.ppqn));
        }
        if !self.nominal_bpm.is_finite() || self.nominal_bpm < MIN_BPM || self.nominal_bpm > MAX_BPM
        {
            return Err(MidiClockPllError::InvalidBpm(self.nominal_bpm));
        }
        if !self.loop_bandwidth_hz.is_finite()
            || self.loop_bandwidth_hz < MIN_BANDWIDTH_HZ
            || self.loop_bandwidth_hz > MAX_BANDWIDTH_HZ
        {
            return Err(MidiClockPllError::InvalidBandwidth(self.loop_bandwidth_hz));
        }
        if !self.damping_ratio.is_finite()
            || self.damping_ratio < MIN_DAMPING_RATIO
            || self.damping_ratio > MAX_DAMPING_RATIO
        {
            return Err(MidiClockPllError::InvalidDampingRatio(self.damping_ratio));
        }
        if !self.max_drift_ppm.is_finite()
            || self.max_drift_ppm < MIN_DRIFT_PPM_LIMIT
            || self.max_drift_ppm > MAX_DRIFT_PPM_LIMIT
        {
            return Err(MidiClockPllError::InvalidPpmLimit(self.max_drift_ppm));
        }
        if !self.outlier_reject_ratio.is_finite()
            || self.outlier_reject_ratio < MIN_OUTLIER_RATIO
            || self.outlier_reject_ratio > MAX_OUTLIER_RATIO
        {
            return Err(MidiClockPllError::InvalidOutlierThreshold(format!(
                "相对偏差阈值 {} 超出范围 [{MIN_OUTLIER_RATIO}, {MAX_OUTLIER_RATIO}]",
                self.outlier_reject_ratio
            )));
        }
        if !self.outlier_sigma_threshold.is_finite()
            || self.outlier_sigma_threshold < MIN_OUTLIER_SIGMA
            || self.outlier_sigma_threshold > MAX_OUTLIER_SIGMA
        {
            return Err(MidiClockPllError::InvalidOutlierThreshold(format!(
                "稳健标准差倍数 {} 超出范围 [{MIN_OUTLIER_SIGMA}, {MAX_OUTLIER_SIGMA}]",
                self.outlier_sigma_threshold
            )));
        }
        if self.consecutive_outliers_for_relock == 0 {
            return Err(MidiClockPllError::InvalidOutlierThreshold(
                "连续异常重捕获阈值必须大于 0".to_string(),
            ));
        }
        if !self.lock_phase_tolerance_samples.is_finite()
            || self.lock_phase_tolerance_samples <= 0.0
        {
            return Err(MidiClockPllError::InvalidLockThresholds(
                "锁定相位容差必须为正有限数值".to_string(),
            ));
        }
        if !self.unlock_phase_tolerance_samples.is_finite()
            || self.unlock_phase_tolerance_samples <= self.lock_phase_tolerance_samples
        {
            return Err(MidiClockPllError::InvalidLockThresholds(
                "失锁相位容差必须严格大于锁定相位容差".to_string(),
            ));
        }
        if self.lock_consecutive_pulses == 0 || self.unlock_consecutive_pulses == 0 {
            return Err(MidiClockPllError::InvalidLockThresholds(
                "锁定与失锁连续脉冲计数必须大于 0".to_string(),
            ));
        }
        if !self.holdover_timeout_periods.is_finite()
            || self.holdover_timeout_periods <= 1.0
            || !self.unlock_timeout_periods.is_finite()
            || self.unlock_timeout_periods <= self.holdover_timeout_periods
        {
            return Err(MidiClockPllError::InvalidLockThresholds(
                "失锁超时周期数必须大于保持超时周期数且保持阈值大于 1.0".to_string(),
            ));
        }
        if self.stats_window_size < MIN_STATS_WINDOW || self.stats_window_size > MAX_STATS_WINDOW {
            return Err(MidiClockPllError::InvalidWindowCapacity(
                self.stats_window_size,
            ));
        }
        if !self.acquisition_bandwidth_multiplier.is_finite()
            || self.acquisition_bandwidth_multiplier < 1.0
            || self.acquisition_bandwidth_multiplier > 6.0
        {
            return Err(MidiClockPllError::InvalidBandwidth(
                self.acquisition_bandwidth_multiplier,
            ));
        }
        Ok(())
    }

    pub fn effective_bandwidth_hz(&self, state: ClockLockState) -> f64 {
        let base = match self.bandwidth_mode {
            LoopBandwidthMode::Custom => self.loop_bandwidth_hz,
            other => {
                if self.loop_bandwidth_hz > 0.0 {
                    self.loop_bandwidth_hz
                } else {
                    other.default_bandwidth_hz()
                }
            }
        };
        if self.enable_auto_bandwidth_switch && matches!(state, ClockLockState::Acquiring) {
            (base * self.acquisition_bandwidth_multiplier).min(MAX_BANDWIDTH_HZ)
        } else {
            base
        }
    }

    pub fn with_mode(mut self, mode: LoopBandwidthMode) -> Self {
        self.bandwidth_mode = mode;
        if mode != LoopBandwidthMode::Custom {
            self.loop_bandwidth_hz = mode.default_bandwidth_hz();
        }
        self
    }

    pub fn loop_gains(&self, period_samples: f64, state: ClockLockState) -> (f64, f64) {
        let bw = self.effective_bandwidth_hz(state);
        let raw_omega = TWO_PI * bw * period_samples / self.sample_rate_hz;
        let omega = raw_omega.clamp(MIN_OMEGA_NORMALIZED, MAX_OMEGA_NORMALIZED);
        let zeta = self.damping_ratio;
        let denom = 1.0 + 2.0 * zeta * omega + omega * omega;
        let kp = (2.0 * zeta * omega) / denom;
        let ki = (omega * omega) / denom;
        (kp, ki)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubSampleTime {
    pub integer_frame: u64,
    pub frac_sample: f64,
}

impl SubSampleTime {
    pub fn from_f64(total_samples: f64) -> Result<Self, MidiClockPllError> {
        if !total_samples.is_finite() || total_samples < 0.0 || total_samples > (u64::MAX as f64) {
            return Err(MidiClockPllError::SubSampleOverflow(total_samples));
        }
        let floored = total_samples.floor();
        let mut integer_frame = floored as u64;
        let mut frac_sample = total_samples - floored;
        if frac_sample >= 1.0 {
            integer_frame = integer_frame.saturating_add(1);
            frac_sample = 0.0;
        } else if frac_sample < 0.0 {
            frac_sample = 0.0;
        }
        Ok(Self {
            integer_frame,
            frac_sample,
        })
    }

    pub fn as_f64(self) -> f64 {
        (self.integer_frame as f64) + self.frac_sample
    }

    pub fn offset_within_block(self, block_start_frame: u64, block_frames: u32) -> Option<f64> {
        let end_frame = block_start_frame.saturating_add(u64::from(block_frames));
        if self.integer_frame < block_start_frame || self.integer_frame >= end_frame {
            return None;
        }
        let rel_frame = (self.integer_frame - block_start_frame) as f64;
        Some(rel_frame + self.frac_sample)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PredictedClockEvent {
    pub pulse_index: u64,
    pub beat_index: u64,
    pub pulse_in_beat: u32,
    pub timestamp: SubSampleTime,
    pub offset_in_block: Option<f64>,
    pub estimated_bpm: f64,
    pub drift_ppm: f64,
    pub lock_state: ClockLockState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockClockSchedule {
    pub block_start_frame: u64,
    pub block_frames: u32,
    pub events: Vec<PredictedClockEvent>,
    pub estimated_period_samples: f64,
    pub estimated_bpm: f64,
    pub lock_state: ClockLockState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LockTransitionRecord {
    pub pulse_index: u64,
    pub timestamp_samples: f64,
    pub from: ClockLockState,
    pub to: ClockLockState,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PulseUpdateReport {
    pub pulse_index: u64,
    pub raw_timestamp_samples: f64,
    pub predicted_timestamp_samples: f64,
    pub phase_error_samples: f64,
    pub applied_error_samples: f64,
    pub smoothed_timestamp_samples: f64,
    pub estimated_period_samples: f64,
    pub estimated_bpm: f64,
    pub frequency_drift_ppm: f64,
    pub outlier_rejected: bool,
    pub outlier_reason: OutlierReason,
    pub lock_state: ClockLockState,
    pub state_changed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftMetrics {
    pub nominal_period_samples: f64,
    pub smoothed_period_samples: f64,
    pub period_error_samples: f64,
    pub period_error_ppm: f64,
    pub frequency_drift_ppm: f64,
    pub estimated_bpm: f64,
    pub rms_jitter_samples: f64,
    pub peak_jitter_samples: f64,
    pub median_residual_samples: f64,
    pub mad_residual_samples: f64,
    pub outlier_rate: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllSnapshot {
    pub lock_state: ClockLockState,
    pub total_pulses: u64,
    pub accepted_pulses: u64,
    pub rejected_outliers: u64,
    pub relock_count: u64,
    pub smoothed_timestamp_samples: f64,
    pub estimated_period_samples: f64,
    pub frequency_drift_ppm: f64,
    pub estimated_bpm: f64,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllDiagnosticReport {
    pub summary_zh: String,
    pub lock_state: ClockLockState,
    pub metrics: DriftMetrics,
    pub state_visit_counts: BTreeMap<ClockLockState, u64>,
    pub outlier_reason_counts: BTreeMap<OutlierReason, u64>,
    pub recent_transitions: Vec<LockTransitionRecord>,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct MidiClockPll {
    config: PllLoopConfig,
    lock_state: ClockLockState,
    initialized: bool,
    running: bool,
    pulse_index: u64,
    total_pulses: u64,
    accepted_pulses: u64,
    rejected_outliers: u64,
    relock_count: u64,
    last_raw_timestamp: f64,
    filtered_timestamp: f64,
    estimated_period: f64,
    nominal_period: f64,
    consecutive_good_pulses: u32,
    consecutive_bad_pulses: u32,
    consecutive_outliers: u32,
    last_phase_error: f64,
    sum_sq_residual: f64,
    peak_abs_residual: f64,
    residual_window: VecDeque<f64>,
    interval_window: VecDeque<f64>,
    transitions: VecDeque<LockTransitionRecord>,
    state_visit_counts: BTreeMap<ClockLockState, u64>,
    outlier_reason_counts: BTreeMap<OutlierReason, u64>,
    seen_status_bytes: BTreeSet<u8>,
}

impl MidiClockPll {
    pub fn new(config: PllLoopConfig) -> Result<Self, MidiClockPllError> {
        config.validate()?;
        let nominal_period = config.nominal_period_samples();
        let mut state_visit_counts = BTreeMap::new();
        state_visit_counts.insert(ClockLockState::Idle, 1);
        Ok(Self {
            config,
            lock_state: ClockLockState::Idle,
            initialized: false,
            running: false,
            pulse_index: 0,
            total_pulses: 0,
            accepted_pulses: 0,
            rejected_outliers: 0,
            relock_count: 0,
            last_raw_timestamp: 0.0,
            filtered_timestamp: 0.0,
            estimated_period: nominal_period,
            nominal_period,
            consecutive_good_pulses: 0,
            consecutive_bad_pulses: 0,
            consecutive_outliers: 0,
            last_phase_error: 0.0,
            sum_sq_residual: 0.0,
            peak_abs_residual: 0.0,
            residual_window: VecDeque::new(),
            interval_window: VecDeque::new(),
            transitions: VecDeque::new(),
            state_visit_counts,
            outlier_reason_counts: BTreeMap::new(),
            seen_status_bytes: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> &PllLoopConfig {
        &self.config
    }

    pub fn lock_state(&self) -> ClockLockState {
        self.lock_state
    }

    pub fn is_locked(&self) -> bool {
        self.lock_state == ClockLockState::Locked
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn estimated_period_samples(&self) -> f64 {
        self.estimated_period
    }

    pub fn filtered_timestamp_samples(&self) -> f64 {
        self.filtered_timestamp
    }

    pub fn estimated_bpm(&self) -> f64 {
        if self.estimated_period <= 0.0 {
            return self.config.nominal_bpm;
        }
        (60.0 * self.config.sample_rate_hz) / (self.estimated_period * f64::from(self.config.ppqn))
    }

    pub fn frequency_drift_ppm(&self) -> f64 {
        if self.estimated_period <= 0.0 {
            return 0.0;
        }
        ((self.nominal_period / self.estimated_period) - 1.0) * PPM_SCALE
    }

    pub fn period_error_ppm(&self) -> f64 {
        if self.nominal_period <= 0.0 {
            return 0.0;
        }
        ((self.estimated_period / self.nominal_period) - 1.0) * PPM_SCALE
    }

    pub fn pulse_index(&self) -> u64 {
        self.pulse_index
    }

    pub fn reset(&mut self) {
        self.lock_state = ClockLockState::Idle;
        self.initialized = false;
        self.running = false;
        self.pulse_index = 0;
        self.total_pulses = 0;
        self.accepted_pulses = 0;
        self.rejected_outliers = 0;
        self.relock_count = 0;
        self.last_raw_timestamp = 0.0;
        self.filtered_timestamp = 0.0;
        self.estimated_period = self.nominal_period;
        self.consecutive_good_pulses = 0;
        self.consecutive_bad_pulses = 0;
        self.consecutive_outliers = 0;
        self.last_phase_error = 0.0;
        self.sum_sq_residual = 0.0;
        self.peak_abs_residual = 0.0;
        self.residual_window.clear();
        self.interval_window.clear();
        self.transitions.clear();
        self.state_visit_counts.clear();
        self.state_visit_counts.insert(ClockLockState::Idle, 1);
        self.outlier_reason_counts.clear();
        self.seen_status_bytes.clear();
    }

    pub fn update_nominal_bpm(&mut self, bpm: f64) -> Result<(), MidiClockPllError> {
        if !bpm.is_finite() || bpm < MIN_BPM || bpm > MAX_BPM {
            return Err(MidiClockPllError::InvalidBpm(bpm));
        }
        self.config.nominal_bpm = bpm;
        self.nominal_period = self.config.nominal_period_samples();
        if !self.initialized {
            self.estimated_period = self.nominal_period;
        }
        Ok(())
    }

    pub fn process_realtime_byte(
        &mut self,
        status: u8,
        timestamp_samples: f64,
    ) -> Result<Option<PulseUpdateReport>, MidiClockPllError> {
        let msg = MidiClockRealtimeByte::from_status(status)?;
        self.seen_status_bytes.insert(msg.to_status());
        match msg {
            MidiClockRealtimeByte::TimingClock => {
                let report = self.process_clock_pulse(timestamp_samples)?;
                Ok(Some(report))
            }
            MidiClockRealtimeByte::Start => {
                self.validate_timestamp(timestamp_samples)?;
                self.running = true;
                self.pulse_index = 0;
                self.last_raw_timestamp = timestamp_samples;
                self.filtered_timestamp = timestamp_samples;
                self.initialized = true;
                self.consecutive_good_pulses = 0;
                self.consecutive_bad_pulses = 0;
                self.consecutive_outliers = 0;
                self.transition_to(
                    ClockLockState::Acquiring,
                    timestamp_samples,
                    "收到播放启动指令并初始化相位锚点",
                );
                Ok(None)
            }
            MidiClockRealtimeByte::Continue => {
                self.validate_timestamp(timestamp_samples)?;
                self.running = true;
                if self.lock_state == ClockLockState::Idle
                    || self.lock_state == ClockLockState::Unlocked
                {
                    self.transition_to(
                        ClockLockState::Acquiring,
                        timestamp_samples,
                        "收到播放继续指令并重新捕获时钟",
                    );
                }
                Ok(None)
            }
            MidiClockRealtimeByte::Stop => {
                self.validate_timestamp(timestamp_samples)?;
                self.running = false;
                self.transition_to(
                    ClockLockState::Holdover,
                    timestamp_samples,
                    "收到播放停止指令并进入短时保持",
                );
                Ok(None)
            }
            MidiClockRealtimeByte::ActiveSensing => {
                self.validate_timestamp(timestamp_samples)?;
                Ok(None)
            }
        }
    }

    pub fn process_clock_pulse(
        &mut self,
        timestamp_samples: f64,
    ) -> Result<PulseUpdateReport, MidiClockPllError> {
        self.validate_timestamp(timestamp_samples)?;
        self.seen_status_bytes.insert(0xF8);

        if !self.initialized {
            self.initialized = true;
            self.running = true;
            self.total_pulses = 1;
            self.accepted_pulses = 1;
            self.pulse_index = 1;
            self.last_raw_timestamp = timestamp_samples;
            self.filtered_timestamp = timestamp_samples;
            self.estimated_period = self.nominal_period;
            self.consecutive_good_pulses = 0;
            self.consecutive_bad_pulses = 0;
            self.consecutive_outliers = 0;
            let state_changed = self.transition_to(
                ClockLockState::Acquiring,
                timestamp_samples,
                "收到首个外部 MIDI 时钟脉冲并进入捕获状态",
            );
            return Ok(PulseUpdateReport {
                pulse_index: self.pulse_index,
                raw_timestamp_samples: timestamp_samples,
                predicted_timestamp_samples: timestamp_samples,
                phase_error_samples: 0.0,
                applied_error_samples: 0.0,
                smoothed_timestamp_samples: self.filtered_timestamp,
                estimated_period_samples: self.estimated_period,
                estimated_bpm: self.estimated_bpm(),
                frequency_drift_ppm: self.frequency_drift_ppm(),
                outlier_rejected: false,
                outlier_reason: OutlierReason::None,
                lock_state: self.lock_state,
                state_changed,
            });
        }

        if timestamp_samples < self.last_raw_timestamp {
            return Err(MidiClockPllError::NonMonotonicTimestamp {
                previous: self.last_raw_timestamp,
                incoming: timestamp_samples,
            });
        }

        self.running = true;
        self.total_pulses = self.total_pulses.saturating_add(1);
        self.pulse_index = self.pulse_index.saturating_add(1);

        let raw_delta = timestamp_samples - self.last_raw_timestamp;
        self.last_raw_timestamp = timestamp_samples;

        let predicted_timestamp = self.filtered_timestamp + self.estimated_period;
        let phase_error = timestamp_samples - predicted_timestamp;
        let mut state_changed = false;

        let outlier_reason = self.classify_outlier(raw_delta, phase_error);
        let mut outlier_rejected = false;
        let applied_error;

        if outlier_reason != OutlierReason::None {
            self.consecutive_outliers = self.consecutive_outliers.saturating_add(1);
            *self
                .outlier_reason_counts
                .entry(outlier_reason)
                .or_insert(0) += 1;

            let force_relock = self.config.outlier_policy == OutlierPolicy::ForceResyncOnBurst
                && self.consecutive_outliers >= self.config.consecutive_outliers_for_relock;

            if force_relock {
                self.relock_count = self.relock_count.saturating_add(1);
                *self
                    .outlier_reason_counts
                    .entry(OutlierReason::TempoJumpBurst)
                    .or_insert(0) += 1;
                self.filtered_timestamp = timestamp_samples;
                if raw_delta > 0.0 && raw_delta.is_finite() {
                    let clamped_bpm_period = raw_delta.clamp(
                        (60.0 * self.config.sample_rate_hz)
                            / (MAX_BPM * f64::from(self.config.ppqn)),
                        (60.0 * self.config.sample_rate_hz)
                            / (MIN_BPM * f64::from(self.config.ppqn)),
                    );
                    self.estimated_period = clamped_bpm_period;
                    self.nominal_period = clamped_bpm_period;
                }
                self.consecutive_outliers = 0;
                self.consecutive_good_pulses = 0;
                self.consecutive_bad_pulses = 0;
                self.residual_window.clear();
                state_changed = self.transition_to(
                    ClockLockState::Acquiring,
                    timestamp_samples,
                    "连续异常脉冲触发强制重同步并重置相位锚点",
                );
                applied_error = 0.0;
                outlier_rejected = false;
                self.accepted_pulses = self.accepted_pulses.saturating_add(1);
            } else {
                match self.config.outlier_policy {
                    OutlierPolicy::RejectAndHold | OutlierPolicy::ForceResyncOnBurst => {
                        self.rejected_outliers = self.rejected_outliers.saturating_add(1);
                        self.filtered_timestamp = predicted_timestamp;
                        applied_error = 0.0;
                        outlier_rejected = true;
                        self.consecutive_bad_pulses = self.consecutive_bad_pulses.saturating_add(1);
                        self.consecutive_good_pulses = 0;
                    }
                    OutlierPolicy::SoftClamp => {
                        let clamp_bound =
                            (self.estimated_period * self.config.outlier_reject_ratio).max(1.0);
                        applied_error = phase_error.clamp(-clamp_bound, clamp_bound) * 0.25;
                        let (kp, ki) = self
                            .config
                            .loop_gains(self.estimated_period, self.lock_state);
                        self.filtered_timestamp = predicted_timestamp + kp * applied_error;
                        let next_period = self.estimated_period + ki * applied_error;
                        self.estimated_period = self.clamp_period_to_ppm(next_period);
                        outlier_rejected = true;
                        self.rejected_outliers = self.rejected_outliers.saturating_add(1);
                        self.consecutive_bad_pulses = self.consecutive_bad_pulses.saturating_add(1);
                        self.consecutive_good_pulses = 0;
                    }
                }
                if self.lock_state == ClockLockState::Locked
                    && self.consecutive_bad_pulses >= self.config.unlock_consecutive_pulses
                {
                    state_changed = self.transition_to(
                        ClockLockState::Unlocked,
                        timestamp_samples,
                        "连续异常抖动超过失锁阈值",
                    );
                }
            }
        } else {
            self.consecutive_outliers = 0;
            self.accepted_pulses = self.accepted_pulses.saturating_add(1);
            let (kp, ki) = self
                .config
                .loop_gains(self.estimated_period, self.lock_state);
            applied_error = phase_error;
            self.filtered_timestamp = predicted_timestamp + kp * applied_error;
            let next_period = self.estimated_period + ki * applied_error;
            self.estimated_period = self.clamp_period_to_ppm(next_period);
            self.push_residual(phase_error);
            self.push_interval(raw_delta);

            let abs_err = phase_error.abs();
            if abs_err <= self.config.lock_phase_tolerance_samples {
                self.consecutive_good_pulses = self.consecutive_good_pulses.saturating_add(1);
                self.consecutive_bad_pulses = 0;
                if matches!(
                    self.lock_state,
                    ClockLockState::Acquiring | ClockLockState::Holdover | ClockLockState::Unlocked
                ) && self.consecutive_good_pulses >= self.config.lock_consecutive_pulses
                {
                    if self.lock_state == ClockLockState::Unlocked {
                        self.relock_count = self.relock_count.saturating_add(1);
                    }
                    state_changed = self.transition_to(
                        ClockLockState::Locked,
                        timestamp_samples,
                        "连续相位误差低于锁定容差并进入稳定锁定",
                    );
                }
            } else if abs_err >= self.config.unlock_phase_tolerance_samples {
                self.consecutive_bad_pulses = self.consecutive_bad_pulses.saturating_add(1);
                self.consecutive_good_pulses = 0;
                if self.lock_state == ClockLockState::Locked
                    && self.consecutive_bad_pulses >= self.config.unlock_consecutive_pulses
                {
                    state_changed = self.transition_to(
                        ClockLockState::Unlocked,
                        timestamp_samples,
                        "连续相位误差超出失锁容差",
                    );
                }
            } else {
                self.consecutive_good_pulses = 0;
                self.consecutive_bad_pulses = 0;
                if matches!(
                    self.lock_state,
                    ClockLockState::Holdover | ClockLockState::Unlocked
                ) {
                    state_changed = self.transition_to(
                        ClockLockState::Acquiring,
                        timestamp_samples,
                        "重新收到合理脉冲并转入捕获状态",
                    );
                }
            }
        }

        self.last_phase_error = phase_error;

        Ok(PulseUpdateReport {
            pulse_index: self.pulse_index,
            raw_timestamp_samples: timestamp_samples,
            predicted_timestamp_samples: predicted_timestamp,
            phase_error_samples: phase_error,
            applied_error_samples: applied_error,
            smoothed_timestamp_samples: self.filtered_timestamp,
            estimated_period_samples: self.estimated_period,
            estimated_bpm: self.estimated_bpm(),
            frequency_drift_ppm: self.frequency_drift_ppm(),
            outlier_rejected,
            outlier_reason,
            lock_state: self.lock_state,
            state_changed,
        })
    }

    pub fn poll_timeout(
        &mut self,
        current_timestamp_samples: f64,
    ) -> Result<bool, MidiClockPllError> {
        self.validate_timestamp(current_timestamp_samples)?;
        if !self.initialized {
            return Ok(false);
        }
        let elapsed = (current_timestamp_samples - self.last_raw_timestamp).max(0.0);
        let holdover_threshold = self.estimated_period * self.config.holdover_timeout_periods;
        let unlock_threshold = self.estimated_period * self.config.unlock_timeout_periods;

        if elapsed >= unlock_threshold && self.lock_state != ClockLockState::Unlocked {
            self.running = false;
            self.consecutive_good_pulses = 0;
            return Ok(self.transition_to(
                ClockLockState::Unlocked,
                current_timestamp_samples,
                "外部 MIDI 时钟长时间超时并判定失锁",
            ));
        }
        if elapsed >= holdover_threshold
            && matches!(
                self.lock_state,
                ClockLockState::Locked | ClockLockState::Acquiring
            )
        {
            return Ok(self.transition_to(
                ClockLockState::Holdover,
                current_timestamp_samples,
                "外部 MIDI 时钟短时中断并进入保持模式",
            ));
        }
        Ok(false)
    }

    pub fn predict_next_pulse(&self) -> Result<SubSampleTime, MidiClockPllError> {
        self.predict_pulse_at(1)
    }

    pub fn predict_pulse_at(&self, ahead_pulses: u32) -> Result<SubSampleTime, MidiClockPllError> {
        self.ensure_predictable()?;
        let target = self.filtered_timestamp + f64::from(ahead_pulses) * self.estimated_period;
        SubSampleTime::from_f64(target)
    }

    pub fn predict_pulses(
        &self,
        count: usize,
    ) -> Result<Vec<PredictedClockEvent>, MidiClockPllError> {
        if count == 0 || count > MAX_PREDICTION_BATCH {
            return Err(MidiClockPllError::InvalidPredictionCount(count));
        }
        self.ensure_predictable()?;
        let ppqn_u64 = u64::from(self.config.ppqn);
        let bpm = self.estimated_bpm();
        let drift_ppm = self.frequency_drift_ppm();
        let mut out = Vec::with_capacity(count);
        for i in 1..=count {
            let pulse_idx = self.pulse_index.saturating_add(i as u64);
            let target = self.filtered_timestamp + (i as f64) * self.estimated_period;
            let timestamp = SubSampleTime::from_f64(target)?;
            out.push(PredictedClockEvent {
                pulse_index: pulse_idx,
                beat_index: pulse_idx / ppqn_u64,
                pulse_in_beat: (pulse_idx % ppqn_u64) as u32,
                timestamp,
                offset_in_block: None,
                estimated_bpm: bpm,
                drift_ppm,
                lock_state: self.lock_state,
            });
        }
        Ok(out)
    }

    pub fn schedule_block_events(
        &self,
        block_start_frame: u64,
        block_frames: u32,
    ) -> Result<BlockClockSchedule, MidiClockPllError> {
        if block_frames == 0 {
            return Err(MidiClockPllError::InvalidBufferFrames(block_frames));
        }
        self.ensure_predictable()?;
        let block_start = block_start_frame as f64;
        let block_end = block_start_frame.saturating_add(u64::from(block_frames)) as f64;
        let ppqn_u64 = u64::from(self.config.ppqn);
        let bpm = self.estimated_bpm();
        let drift_ppm = self.frequency_drift_ppm();

        let first_step =
            ((block_start - self.filtered_timestamp) / self.estimated_period).floor() as i64;
        let last_step =
            ((block_end - self.filtered_timestamp) / self.estimated_period).ceil() as i64;

        let mut events = Vec::new();
        for step in first_step..=last_step {
            let target = self.filtered_timestamp + (step as f64) * self.estimated_period;
            if target < block_start || target >= block_end {
                continue;
            }
            let timestamp = SubSampleTime::from_f64(target)?;
            let offset_in_block = timestamp.offset_within_block(block_start_frame, block_frames);
            if offset_in_block.is_none() {
                continue;
            }
            let pulse_idx = if step >= 0 {
                self.pulse_index.saturating_add(step as u64)
            } else {
                self.pulse_index.saturating_sub((-step) as u64)
            };
            events.push(PredictedClockEvent {
                pulse_index: pulse_idx,
                beat_index: pulse_idx / ppqn_u64,
                pulse_in_beat: (pulse_idx % ppqn_u64) as u32,
                timestamp,
                offset_in_block,
                estimated_bpm: bpm,
                drift_ppm,
                lock_state: self.lock_state,
            });
            if events.len() >= MAX_PREDICTION_BATCH {
                break;
            }
        }

        Ok(BlockClockSchedule {
            block_start_frame,
            block_frames,
            events,
            estimated_period_samples: self.estimated_period,
            estimated_bpm: bpm,
            lock_state: self.lock_state,
        })
    }

    pub fn map_pulse_phase_to_sample(
        &self,
        fractional_pulse: f64,
    ) -> Result<SubSampleTime, MidiClockPllError> {
        if !fractional_pulse.is_finite() {
            return Err(MidiClockPllError::InvalidPhasePosition(fractional_pulse));
        }
        self.ensure_predictable()?;
        let delta = fractional_pulse - (self.pulse_index as f64);
        let target = self.filtered_timestamp + delta * self.estimated_period;
        SubSampleTime::from_f64(target)
    }

    pub fn drift_metrics(&self) -> DriftMetrics {
        let rms_jitter = if self.accepted_pulses > 1 {
            (self.sum_sq_residual / ((self.accepted_pulses - 1) as f64)).sqrt()
        } else {
            0.0
        };
        let (median, mad) = compute_median_and_mad(&self.residual_window);
        let outlier_rate = if self.total_pulses > 0 {
            (self.rejected_outliers as f64) / (self.total_pulses as f64)
        } else {
            0.0
        };
        DriftMetrics {
            nominal_period_samples: self.nominal_period,
            smoothed_period_samples: self.estimated_period,
            period_error_samples: self.estimated_period - self.nominal_period,
            period_error_ppm: self.period_error_ppm(),
            frequency_drift_ppm: self.frequency_drift_ppm(),
            estimated_bpm: self.estimated_bpm(),
            rms_jitter_samples: rms_jitter,
            peak_jitter_samples: self.peak_abs_residual,
            median_residual_samples: median,
            mad_residual_samples: mad,
            outlier_rate,
        }
    }

    pub fn snapshot(&self) -> PllSnapshot {
        let bpm = self.estimated_bpm();
        let drift_ppm = self.frequency_drift_ppm();
        let mut h = FNV1A_OFFSET_BASIS;
        h = fnv1a_u64(h, self.lock_state as u64);
        h = fnv1a_u64(h, self.total_pulses);
        h = fnv1a_u64(h, self.accepted_pulses);
        h = fnv1a_u64(h, self.rejected_outliers);
        h = fnv1a_u64(h, self.relock_count);
        h = fnv1a_f64(h, self.filtered_timestamp);
        h = fnv1a_f64(h, self.estimated_period);
        h = fnv1a_f64(h, drift_ppm);
        h = fnv1a_f64(h, bpm);
        h = fnv1a_u64(h, u64::from(self.config.ppqn));
        h = fnv1a_f64(h, self.config.sample_rate_hz);
        PllSnapshot {
            lock_state: self.lock_state,
            total_pulses: self.total_pulses,
            accepted_pulses: self.accepted_pulses,
            rejected_outliers: self.rejected_outliers,
            relock_count: self.relock_count,
            smoothed_timestamp_samples: self.filtered_timestamp,
            estimated_period_samples: self.estimated_period,
            frequency_drift_ppm: drift_ppm,
            estimated_bpm: bpm,
            checksum_fnv1a64: h,
        }
    }

    pub fn diagnostic_report(&self) -> PllDiagnosticReport {
        let metrics = self.drift_metrics();
        let mut warnings_zh = Vec::new();
        if self.lock_state == ClockLockState::Unlocked {
            warnings_zh
                .push("时钟当前处于失锁状态，建议检查外部 MIDI 线缆或宿主同步源".to_string());
        } else if self.lock_state == ClockLockState::Holdover {
            warnings_zh.push("时钟处于短时保持模式，预测误差可能随时间累积".to_string());
        }
        if metrics.outlier_rate > 0.15 {
            warnings_zh.push(format!(
                "异常抖动丢弃率偏高：{:.1}%",
                metrics.outlier_rate * 100.0
            ));
        }
        if metrics.frequency_drift_ppm.abs() > self.config.max_drift_ppm * 0.8 {
            warnings_zh.push(format!(
                "时钟频偏接近上限：{:.1} PPM",
                metrics.frequency_drift_ppm
            ));
        }
        let summary_zh = format!(
            "状态={}，估算速度={:.3} BPM，频偏={:.2} PPM，RMS抖动={:.3} 采样，总脉冲={}，拒绝异常={}",
            self.lock_state.label_zh(),
            metrics.estimated_bpm,
            metrics.frequency_drift_ppm,
            metrics.rms_jitter_samples,
            self.total_pulses,
            self.rejected_outliers
        );
        PllDiagnosticReport {
            summary_zh,
            lock_state: self.lock_state,
            metrics,
            state_visit_counts: self.state_visit_counts.clone(),
            outlier_reason_counts: self.outlier_reason_counts.clone(),
            recent_transitions: self.transitions.iter().cloned().collect(),
            warnings_zh,
        }
    }

    pub fn seen_status_bytes(&self) -> &BTreeSet<u8> {
        &self.seen_status_bytes
    }

    pub fn last_phase_error_samples(&self) -> f64 {
        self.last_phase_error
    }

    fn validate_timestamp(&self, ts: f64) -> Result<(), MidiClockPllError> {
        if !ts.is_finite() || ts < 0.0 {
            return Err(MidiClockPllError::InvalidTimestamp(ts));
        }
        Ok(())
    }

    fn ensure_predictable(&self) -> Result<(), MidiClockPllError> {
        if !self.initialized {
            return Err(MidiClockPllError::UninitializedClock);
        }
        if !self.lock_state.is_predictable() {
            return Err(MidiClockPllError::ClockUnlocked);
        }
        Ok(())
    }

    fn clamp_period_to_ppm(&self, period: f64) -> f64 {
        let ratio = self.config.max_drift_ppm / PPM_SCALE;
        let min_p = self.nominal_period * (1.0 - ratio).max(0.01);
        let max_p = self.nominal_period * (1.0 + ratio);
        period.clamp(min_p, max_p)
    }

    fn classify_outlier(&self, raw_delta: f64, phase_error: f64) -> OutlierReason {
        if raw_delta <= 0.0 || !raw_delta.is_finite() {
            return OutlierReason::NegativeOrZeroDelta;
        }
        let max_rel_dev = self.estimated_period * self.config.outlier_reject_ratio;
        if phase_error.abs() > max_rel_dev {
            return OutlierReason::RelativeRatioExceeded;
        }
        if self.residual_window.len() >= MIN_STATS_WINDOW {
            let (median, mad) = compute_median_and_mad(&self.residual_window);
            let robust_sigma = (mad * MAD_NORMAL_SCALE).max(1.0);
            if (phase_error - median).abs() > robust_sigma * self.config.outlier_sigma_threshold {
                return OutlierReason::RobustSigmaExceeded;
            }
        }
        OutlierReason::None
    }

    fn push_residual(&mut self, residual: f64) {
        let abs_r = residual.abs();
        self.sum_sq_residual += residual * residual;
        if abs_r > self.peak_abs_residual {
            self.peak_abs_residual = abs_r;
        }
        if self.residual_window.len() >= self.config.stats_window_size {
            self.residual_window.pop_front();
        }
        self.residual_window.push_back(residual);
    }

    fn push_interval(&mut self, interval: f64) {
        if self.interval_window.len() >= self.config.stats_window_size {
            self.interval_window.pop_front();
        }
        self.interval_window.push_back(interval);
    }

    fn transition_to(
        &mut self,
        next: ClockLockState,
        timestamp_samples: f64,
        reason: &str,
    ) -> bool {
        if self.lock_state == next {
            return false;
        }
        let prev = self.lock_state;
        self.lock_state = next;
        *self.state_visit_counts.entry(next).or_insert(0) += 1;
        if self.transitions.len() >= MAX_HISTORY_RECORDS {
            self.transitions.pop_front();
        }
        self.transitions.push_back(LockTransitionRecord {
            pulse_index: self.pulse_index,
            timestamp_samples,
            from: prev,
            to: next,
            reason: reason.to_string(),
        });
        true
    }
}

fn compute_median_and_mad(samples: &VecDeque<f64>) -> (f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0);
    }
    let mut sorted: Vec<f64> = samples.iter().copied().collect();
    sorted.sort_by(f64::total_cmp);
    let median = median_of_sorted(&sorted);
    let mut deviations: Vec<f64> = sorted.iter().map(|v| (v - median).abs()).collect();
    deviations.sort_by(f64::total_cmp);
    let mad = median_of_sorted(&deviations);
    (median, mad)
}

fn median_of_sorted(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        sorted[n / 2]
    } else {
        0.5 * (sorted[n / 2 - 1] + sorted[n / 2])
    }
}

fn fnv1a_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV1A_PRIME)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_byte(hash, b);
    }
    hash
}

fn fnv1a_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_u64(hash, normalized.to_bits())
}

#[cfg(test)]
mod tests;
