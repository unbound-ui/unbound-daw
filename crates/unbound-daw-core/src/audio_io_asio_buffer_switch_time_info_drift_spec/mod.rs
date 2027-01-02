use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::f64::consts::TAU;
use std::fmt;

const FLAG_SYSTEM_TIME_VALID: u32 = 1 << 0;
const FLAG_SAMPLE_POSITION_VALID: u32 = 1 << 1;
const FLAG_SAMPLE_RATE_VALID: u32 = 1 << 2;
const FLAG_SPEED_VALID: u32 = 1 << 3;
const FLAG_SAMPLE_RATE_CHANGED: u32 = 1 << 4;
const FLAG_CLOCK_SOURCE_CHANGED: u32 = 1 << 5;
const KNOWN_FLAGS_MASK: u32 = FLAG_SYSTEM_TIME_VALID
    | FLAG_SAMPLE_POSITION_VALID
    | FLAG_SAMPLE_RATE_VALID
    | FLAG_SPEED_VALID
    | FLAG_SAMPLE_RATE_CHANGED
    | FLAG_CLOCK_SOURCE_CHANGED;

const NS_PER_SEC: f64 = 1_000_000_000.0;
const PPM_SCALE: f64 = 1_000_000.0;
const MIN_NOMINAL_SAMPLE_RATE: f64 = 8_000.0;
const MAX_NOMINAL_SAMPLE_RATE: f64 = 768_000.0;
const MIN_WINDOW_CAPACITY: usize = 2;
const MAX_WINDOW_CAPACITY: usize = 4_096;
const MIN_DLL_BANDWIDTH_HZ: f64 = 0.01;
const MAX_DLL_BANDWIDTH_HZ: f64 = 20.0;
const MIN_DAMPING_FACTOR: f64 = 0.2;
const MAX_DAMPING_FACTOR: f64 = 4.0;
const MAX_OMEGA_RAD: f64 = 0.45;
const MIN_PERIOD_NS: f64 = 1_000.0;
const LOCK_CONFIDENCE_THRESHOLD: f64 = 0.72;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum DriftSpecError {
    InvalidNominalSampleRate { value: f64 },
    InvalidWindowCapacity { value: usize },
    InvalidDllBandwidth { value: f64 },
    InvalidDampingFactor { value: f64 },
    InvalidMaxDriftPpm { value: f64 },
    InvalidSampleRateJumpThreshold { value: f64 },
    InvalidLateCallbackRatio { value: f64 },
    InvalidSmoothResetCallbacks { value: u32 },
    InvalidHardResetThreshold { value: u32 },
    InvalidSpeedDeviation { value: f64 },
    InvalidBufferSize { value: u32 },
    NegativeAsioTimePair { hi: i32, lo: u32 },
    NegativeAsioSamplePair { hi: i32, lo: u32 },
    NonFiniteInput { field: String },
}

impl fmt::Display for DriftSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNominalSampleRate { value } => {
                write!(
                    f,
                    "标称采样率无效（{} Hz），必须在 8000 至 768000 Hz 之间且为有限数值",
                    value
                )
            }
            Self::InvalidWindowCapacity { value } => {
                write!(f, "滑窗容量无效（{}），必须在 2 至 4096 之间", value)
            }
            Self::InvalidDllBandwidth { value } => {
                write!(
                    f,
                    "DLL 环路带宽无效（{} Hz），必须在 0.01 至 20.0 Hz 之间",
                    value
                )
            }
            Self::InvalidDampingFactor { value } => {
                write!(f, "DLL 阻尼系数无效（{}），必须在 0.2 至 4.0 之间", value)
            }
            Self::InvalidMaxDriftPpm { value } => {
                write!(f, "最大漂移限幅无效（{} ppm），必须为正有限数值", value)
            }
            Self::InvalidSampleRateJumpThreshold { value } => {
                write!(f, "采样率突跳阈值无效（{}），必须为正有限数值", value)
            }
            Self::InvalidLateCallbackRatio { value } => {
                write!(f, "回调迟到倍率阈值无效（{}），必须大于 1.0", value)
            }
            Self::InvalidSmoothResetCallbacks { value } => {
                write!(f, "平滑重置回调数无效（{}），必须大于 0", value)
            }
            Self::InvalidHardResetThreshold { value } => {
                write!(f, "硬重置连续异常阈值无效（{}），必须大于 0", value)
            }
            Self::InvalidSpeedDeviation { value } => {
                write!(f, "倍速允许偏差无效（{}），必须位于 (0.0, 1.0) 内", value)
            }
            Self::InvalidBufferSize { value } => {
                write!(f, "缓冲帧数无效（{}），必须大于 0", value)
            }
            Self::NegativeAsioTimePair { hi, lo } => {
                write!(f, "ASIO 64 位系统时间戳为负值（hi={}, lo={}）", hi, lo)
            }
            Self::NegativeAsioSamplePair { hi, lo } => {
                write!(f, "ASIO 64 位采样位置为负值（hi={}, lo={}）", hi, lo)
            }
            Self::NonFiniteInput { field } => {
                write!(f, "输入字段包含非有限数值（NaN 或无穷大）：{}", field)
            }
        }
    }
}

impl Error for DriftSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MissingFlagKind {
    SystemTimeValid,
    SamplePositionValid,
    SampleRateValid,
    SpeedValid,
}

impl fmt::Display for MissingFlagKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SystemTimeValid => write!(f, "缺少 kSystemTimeValid"),
            Self::SamplePositionValid => write!(f, "缺少 kSamplePositionValid"),
            Self::SampleRateValid => write!(f, "缺少 kSampleRateValid"),
            Self::SpeedValid => write!(f, "缺少 kSpeedValid"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AsioTimeInfoFlags {
    raw: u32,
}

impl AsioTimeInfoFlags {
    pub fn empty() -> Self {
        Self { raw: 0 }
    }

    pub fn standard_valid() -> Self {
        Self {
            raw: FLAG_SYSTEM_TIME_VALID
                | FLAG_SAMPLE_POSITION_VALID
                | FLAG_SAMPLE_RATE_VALID
                | FLAG_SPEED_VALID,
        }
    }

    pub fn from_raw(raw: u32) -> Self {
        Self { raw }
    }

    pub fn raw(self) -> u32 {
        self.raw
    }

    pub fn with_system_time_valid(self, enabled: bool) -> Self {
        self.with_bit(FLAG_SYSTEM_TIME_VALID, enabled)
    }

    pub fn with_sample_position_valid(self, enabled: bool) -> Self {
        self.with_bit(FLAG_SAMPLE_POSITION_VALID, enabled)
    }

    pub fn with_sample_rate_valid(self, enabled: bool) -> Self {
        self.with_bit(FLAG_SAMPLE_RATE_VALID, enabled)
    }

    pub fn with_speed_valid(self, enabled: bool) -> Self {
        self.with_bit(FLAG_SPEED_VALID, enabled)
    }

    pub fn with_sample_rate_changed(self, enabled: bool) -> Self {
        self.with_bit(FLAG_SAMPLE_RATE_CHANGED, enabled)
    }

    pub fn with_clock_source_changed(self, enabled: bool) -> Self {
        self.with_bit(FLAG_CLOCK_SOURCE_CHANGED, enabled)
    }

    pub fn system_time_valid(self) -> bool {
        (self.raw & FLAG_SYSTEM_TIME_VALID) != 0
    }

    pub fn sample_position_valid(self) -> bool {
        (self.raw & FLAG_SAMPLE_POSITION_VALID) != 0
    }

    pub fn sample_rate_valid(self) -> bool {
        (self.raw & FLAG_SAMPLE_RATE_VALID) != 0
    }

    pub fn speed_valid(self) -> bool {
        (self.raw & FLAG_SPEED_VALID) != 0
    }

    pub fn sample_rate_changed(self) -> bool {
        (self.raw & FLAG_SAMPLE_RATE_CHANGED) != 0
    }

    pub fn clock_source_changed(self) -> bool {
        (self.raw & FLAG_CLOCK_SOURCE_CHANGED) != 0
    }

    pub fn unknown_bits(self) -> u32 {
        self.raw & !KNOWN_FLAGS_MASK
    }

    pub fn diagnose(self) -> AsioFlagDiagnostics {
        let mut missing_required = BTreeSet::new();
        if !self.system_time_valid() {
            missing_required.insert(MissingFlagKind::SystemTimeValid);
        }
        if !self.sample_position_valid() {
            missing_required.insert(MissingFlagKind::SamplePositionValid);
        }
        if !self.sample_rate_valid() {
            missing_required.insert(MissingFlagKind::SampleRateValid);
        }
        if !self.speed_valid() {
            missing_required.insert(MissingFlagKind::SpeedValid);
        }
        let usable_for_dll = self.system_time_valid() && self.sample_position_valid();
        AsioFlagDiagnostics {
            raw: self.raw,
            system_time_valid: self.system_time_valid(),
            sample_position_valid: self.sample_position_valid(),
            sample_rate_valid: self.sample_rate_valid(),
            speed_valid: self.speed_valid(),
            sample_rate_changed: self.sample_rate_changed(),
            clock_source_changed: self.clock_source_changed(),
            unknown_bits: self.unknown_bits(),
            usable_for_dll,
            missing_required,
        }
    }

    fn with_bit(self, mask: u32, enabled: bool) -> Self {
        if enabled {
            Self {
                raw: self.raw | mask,
            }
        } else {
            Self {
                raw: self.raw & !mask,
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsioFlagDiagnostics {
    pub raw: u32,
    pub system_time_valid: bool,
    pub sample_position_valid: bool,
    pub sample_rate_valid: bool,
    pub speed_valid: bool,
    pub sample_rate_changed: bool,
    pub clock_source_changed: bool,
    pub unknown_bits: u32,
    pub usable_for_dll: bool,
    pub missing_required: BTreeSet<MissingFlagKind>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AsioTimeInfo {
    pub speed: f64,
    pub system_time_ns: u64,
    pub sample_position: u64,
    pub sample_rate: f64,
    pub flags: AsioTimeInfoFlags,
    pub callback_arrival_ns: u64,
    pub buffer_size_frames: u32,
}

impl AsioTimeInfo {
    pub fn from_asio_time_pair(hi: i32, lo: u32) -> Result<u64, DriftSpecError> {
        if hi < 0 {
            return Err(DriftSpecError::NegativeAsioTimePair { hi, lo });
        }
        Ok(((hi as u64) << 32) | (lo as u64))
    }

    pub fn from_asio_sample_pair(hi: i32, lo: u32) -> Result<u64, DriftSpecError> {
        if hi < 0 {
            return Err(DriftSpecError::NegativeAsioSamplePair { hi, lo });
        }
        Ok(((hi as u64) << 32) | (lo as u64))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftSpecConfig {
    pub nominal_sample_rate: f64,
    pub window_capacity: usize,
    pub dll_bandwidth_hz: f64,
    pub dll_damping_factor: f64,
    pub max_abs_drift_ppm: f64,
    pub sample_rate_jump_hz_threshold: f64,
    pub sample_rate_jump_ppm_threshold: f64,
    pub late_callback_ratio_threshold: f64,
    pub late_callback_jitter_ns: u64,
    pub max_forward_time_jump_ns: u64,
    pub smooth_reset_callbacks: u32,
    pub hard_reset_consecutive_anomalies: u32,
    pub max_speed_deviation: f64,
}

impl Default for DriftSpecConfig {
    fn default() -> Self {
        Self {
            nominal_sample_rate: 48_000.0,
            window_capacity: 64,
            dll_bandwidth_hz: 0.5,
            dll_damping_factor: 0.707_106_781_186_547_6,
            max_abs_drift_ppm: 1_000.0,
            sample_rate_jump_hz_threshold: 1.0,
            sample_rate_jump_ppm_threshold: 250.0,
            late_callback_ratio_threshold: 1.5,
            late_callback_jitter_ns: 2_000_000,
            max_forward_time_jump_ns: 2_000_000_000,
            smooth_reset_callbacks: 16,
            hard_reset_consecutive_anomalies: 4,
            max_speed_deviation: 0.05,
        }
    }
}

impl DriftSpecConfig {
    pub fn validate(&self) -> Result<(), DriftSpecError> {
        if !self.nominal_sample_rate.is_finite()
            || self.nominal_sample_rate < MIN_NOMINAL_SAMPLE_RATE
            || self.nominal_sample_rate > MAX_NOMINAL_SAMPLE_RATE
        {
            return Err(DriftSpecError::InvalidNominalSampleRate {
                value: self.nominal_sample_rate,
            });
        }
        if self.window_capacity < MIN_WINDOW_CAPACITY || self.window_capacity > MAX_WINDOW_CAPACITY
        {
            return Err(DriftSpecError::InvalidWindowCapacity {
                value: self.window_capacity,
            });
        }
        if !self.dll_bandwidth_hz.is_finite()
            || self.dll_bandwidth_hz < MIN_DLL_BANDWIDTH_HZ
            || self.dll_bandwidth_hz > MAX_DLL_BANDWIDTH_HZ
        {
            return Err(DriftSpecError::InvalidDllBandwidth {
                value: self.dll_bandwidth_hz,
            });
        }
        if !self.dll_damping_factor.is_finite()
            || self.dll_damping_factor < MIN_DAMPING_FACTOR
            || self.dll_damping_factor > MAX_DAMPING_FACTOR
        {
            return Err(DriftSpecError::InvalidDampingFactor {
                value: self.dll_damping_factor,
            });
        }
        if !self.max_abs_drift_ppm.is_finite() || self.max_abs_drift_ppm <= 0.0 {
            return Err(DriftSpecError::InvalidMaxDriftPpm {
                value: self.max_abs_drift_ppm,
            });
        }
        if !self.sample_rate_jump_hz_threshold.is_finite()
            || self.sample_rate_jump_hz_threshold <= 0.0
        {
            return Err(DriftSpecError::InvalidSampleRateJumpThreshold {
                value: self.sample_rate_jump_hz_threshold,
            });
        }
        if !self.sample_rate_jump_ppm_threshold.is_finite()
            || self.sample_rate_jump_ppm_threshold <= 0.0
        {
            return Err(DriftSpecError::InvalidSampleRateJumpThreshold {
                value: self.sample_rate_jump_ppm_threshold,
            });
        }
        if !self.late_callback_ratio_threshold.is_finite()
            || self.late_callback_ratio_threshold <= 1.0
        {
            return Err(DriftSpecError::InvalidLateCallbackRatio {
                value: self.late_callback_ratio_threshold,
            });
        }
        if self.smooth_reset_callbacks == 0 {
            return Err(DriftSpecError::InvalidSmoothResetCallbacks { value: 0 });
        }
        if self.hard_reset_consecutive_anomalies == 0 {
            return Err(DriftSpecError::InvalidHardResetThreshold { value: 0 });
        }
        if !self.max_speed_deviation.is_finite()
            || self.max_speed_deviation <= 0.0
            || self.max_speed_deviation >= 1.0
        {
            return Err(DriftSpecError::InvalidSpeedDeviation {
                value: self.max_speed_deviation,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DriftAnomalyKind {
    InvalidFlags,
    InvalidSpeed,
    ClockSourceChanged,
    SampleRateJump,
    SystemTimeRegression,
    SamplePositionRegression,
    LateCallback,
    ForwardTimeDiscontinuity,
    NonFiniteMetric,
}

impl fmt::Display for DriftAnomalyKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFlags => write!(f, "关键标志位缺失"),
            Self::InvalidSpeed => write!(f, "倍速字段异常"),
            Self::ClockSourceChanged => write!(f, "时钟源已切换"),
            Self::SampleRateJump => write!(f, "采样率突跳"),
            Self::SystemTimeRegression => write!(f, "系统时间倒流"),
            Self::SamplePositionRegression => write!(f, "采样位置倒流"),
            Self::LateCallback => write!(f, "回调迟到"),
            Self::ForwardTimeDiscontinuity => write!(f, "系统时间大幅前跳"),
            Self::NonFiniteMetric => write!(f, "非有限数值异常"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetAction {
    None,
    HoldState,
    SoftReset,
    HardReset,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftWindowSample {
    pub sequence: u64,
    pub system_time_ns: u64,
    pub sample_position: u64,
    pub sample_rate: f64,
    pub delta_time_ns: u64,
    pub delta_samples: u64,
    pub instant_ppm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmoothResetState {
    pub active: bool,
    pub remaining_callbacks: u32,
    pub total_callbacks: u32,
    pub origin_ppm: f64,
    pub target_ppm: f64,
    pub blended_ppm: f64,
}

impl Default for SmoothResetState {
    fn default() -> Self {
        Self {
            active: false,
            remaining_callbacks: 0,
            total_callbacks: 0,
            origin_ppm: 0.0,
            target_ppm: 0.0,
            blended_ppm: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriftCorrectionSnapshot {
    pub sequence: u64,
    pub flags: AsioFlagDiagnostics,
    pub anomalies: Vec<DriftAnomalyKind>,
    pub reset_action: ResetAction,
    pub phase_error_ns: f64,
    pub dll_ppm: f64,
    pub window_ppm: f64,
    pub output_ppm: f64,
    pub resampling_ratio: f64,
    pub estimated_sample_rate: f64,
    pub predicted_next_system_time_ns: u64,
    pub smooth_reset: SmoothResetState,
    pub lock_confidence: f64,
    pub is_locked: bool,
    pub window_len: usize,
    pub anomaly_counts: BTreeMap<DriftAnomalyKind, u64>,
}

#[derive(Debug, Clone)]
struct DllLoopState {
    initialized: bool,
    t0_ns: f64,
    t1_period_ns: f64,
    phase_error_ns: f64,
    dll_ppm: f64,
    window_ppm: f64,
    output_ppm: f64,
    b_coeff: f64,
    c_coeff: f64,
    lock_confidence: f64,
    last_system_time_ns: u64,
    last_sample_position: u64,
    last_sample_rate: f64,
    last_arrival_ns: u64,
}

impl DllLoopState {
    fn new(nominal_sample_rate: f64) -> Self {
        Self {
            initialized: false,
            t0_ns: 0.0,
            t1_period_ns: 0.0,
            phase_error_ns: 0.0,
            dll_ppm: 0.0,
            window_ppm: 0.0,
            output_ppm: 0.0,
            b_coeff: 0.0,
            c_coeff: 0.0,
            lock_confidence: 0.0,
            last_system_time_ns: 0,
            last_sample_position: 0,
            last_sample_rate: nominal_sample_rate,
            last_arrival_ns: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AsioTimeInfoDriftCorrector {
    config: DriftSpecConfig,
    loop_state: DllLoopState,
    window: VecDeque<DriftWindowSample>,
    smooth_reset: SmoothResetState,
    sequence: u64,
    consecutive_anomalies: u32,
    anomaly_counts: BTreeMap<DriftAnomalyKind, u64>,
    last_snapshot: Option<DriftCorrectionSnapshot>,
}

impl AsioTimeInfoDriftCorrector {
    pub fn new(config: DriftSpecConfig) -> Result<Self, DriftSpecError> {
        config.validate()?;
        let nominal_sr = config.nominal_sample_rate;
        Ok(Self {
            config,
            loop_state: DllLoopState::new(nominal_sr),
            window: VecDeque::with_capacity(config.window_capacity),
            smooth_reset: SmoothResetState::default(),
            sequence: 0,
            consecutive_anomalies: 0,
            anomaly_counts: BTreeMap::new(),
            last_snapshot: None,
        })
    }

    pub fn config(&self) -> &DriftSpecConfig {
        &self.config
    }

    pub fn anomaly_counts(&self) -> &BTreeMap<DriftAnomalyKind, u64> {
        &self.anomaly_counts
    }

    pub fn window(&self) -> &VecDeque<DriftWindowSample> {
        &self.window
    }

    pub fn last_snapshot(&self) -> Option<&DriftCorrectionSnapshot> {
        self.last_snapshot.as_ref()
    }

    pub fn reset(&mut self) {
        self.loop_state = DllLoopState::new(self.config.nominal_sample_rate);
        self.window.clear();
        self.smooth_reset = SmoothResetState::default();
        self.consecutive_anomalies = 0;
    }

    pub fn process(
        &mut self,
        info: &AsioTimeInfo,
    ) -> Result<DriftCorrectionSnapshot, DriftSpecError> {
        if info.buffer_size_frames == 0 {
            return Err(DriftSpecError::InvalidBufferSize { value: 0 });
        }
        if !info.speed.is_finite() {
            return Err(DriftSpecError::NonFiniteInput {
                field: String::from("speed"),
            });
        }
        if !info.sample_rate.is_finite() {
            return Err(DriftSpecError::NonFiniteInput {
                field: String::from("sample_rate"),
            });
        }

        self.sequence = self.sequence.saturating_add(1);
        let flags = info.flags.diagnose();
        let mut anomalies = Vec::new();
        let active_nominal_sr = self.resolve_effective_nominal_rate(info, &flags);

        if !flags.usable_for_dll {
            self.record_anomaly(&mut anomalies, DriftAnomalyKind::InvalidFlags);
            self.consecutive_anomalies = self.consecutive_anomalies.saturating_add(1);
            let snapshot = self.build_snapshot(flags, anomalies, ResetAction::HoldState);
            self.last_snapshot = Some(snapshot.clone());
            return Ok(snapshot);
        }

        if flags.speed_valid && (info.speed - 1.0).abs() > self.config.max_speed_deviation {
            self.record_anomaly(&mut anomalies, DriftAnomalyKind::InvalidSpeed);
        }

        let mut requested_action = ResetAction::None;

        if flags.clock_source_changed {
            self.record_anomaly(&mut anomalies, DriftAnomalyKind::ClockSourceChanged);
            requested_action = elevate_action(requested_action, ResetAction::SoftReset);
        }

        if flags.sample_rate_changed {
            self.record_anomaly(&mut anomalies, DriftAnomalyKind::SampleRateJump);
            requested_action = elevate_action(requested_action, ResetAction::HardReset);
        }

        if !self.loop_state.initialized {
            let initial_sr = if flags.sample_rate_valid && info.sample_rate > 0.0 {
                info.sample_rate
            } else {
                self.config.nominal_sample_rate
            };
            self.anchor_loop(info, initial_sr);
            let action = if anomalies.is_empty() {
                ResetAction::None
            } else {
                ResetAction::HardReset
            };
            let snapshot = self.build_snapshot(flags, anomalies, action);
            self.last_snapshot = Some(snapshot.clone());
            return Ok(snapshot);
        }

        if flags.sample_rate_valid {
            let sr_diff = (info.sample_rate - self.loop_state.last_sample_rate).abs();
            let base = self
                .loop_state
                .last_sample_rate
                .max(MIN_NOMINAL_SAMPLE_RATE);
            let sr_jump_ppm = (sr_diff / base) * PPM_SCALE;
            if sr_diff > self.config.sample_rate_jump_hz_threshold
                && sr_jump_ppm > self.config.sample_rate_jump_ppm_threshold
            {
                self.record_anomaly(&mut anomalies, DriftAnomalyKind::SampleRateJump);
                requested_action = elevate_action(requested_action, ResetAction::HardReset);
            }
        }

        if info.system_time_ns <= self.loop_state.last_system_time_ns {
            self.record_anomaly(&mut anomalies, DriftAnomalyKind::SystemTimeRegression);
            requested_action = elevate_action(requested_action, ResetAction::SoftReset);
        }

        if info.sample_position <= self.loop_state.last_sample_position {
            self.record_anomaly(&mut anomalies, DriftAnomalyKind::SamplePositionRegression);
            requested_action = elevate_action(requested_action, ResetAction::SoftReset);
        }

        let nominal_block_period_ns =
            ((info.buffer_size_frames as f64) * NS_PER_SEC) / active_nominal_sr;
        let late_threshold_ns = nominal_block_period_ns * self.config.late_callback_ratio_threshold
            + (self.config.late_callback_jitter_ns as f64);

        if info.callback_arrival_ns > 0 && self.loop_state.last_arrival_ns > 0 {
            if info.callback_arrival_ns < self.loop_state.last_arrival_ns {
                self.record_anomaly(&mut anomalies, DriftAnomalyKind::SystemTimeRegression);
                requested_action = elevate_action(requested_action, ResetAction::SoftReset);
            } else {
                let arrival_delta =
                    (info.callback_arrival_ns - self.loop_state.last_arrival_ns) as f64;
                if arrival_delta > late_threshold_ns {
                    self.record_anomaly(&mut anomalies, DriftAnomalyKind::LateCallback);
                    requested_action = elevate_action(requested_action, ResetAction::HoldState);
                }
            }
        }

        if info.system_time_ns > self.loop_state.last_system_time_ns {
            let dt_ns = info.system_time_ns - self.loop_state.last_system_time_ns;
            if self.config.max_forward_time_jump_ns > 0
                && dt_ns > self.config.max_forward_time_jump_ns
            {
                self.record_anomaly(&mut anomalies, DriftAnomalyKind::ForwardTimeDiscontinuity);
                requested_action = elevate_action(requested_action, ResetAction::SoftReset);
            } else if info.sample_position > self.loop_state.last_sample_position {
                let ds = info.sample_position - self.loop_state.last_sample_position;
                let nominal_dt_ns = ((ds as f64) * NS_PER_SEC) / active_nominal_sr;
                let callback_late_ns = nominal_dt_ns * self.config.late_callback_ratio_threshold
                    + (self.config.late_callback_jitter_ns as f64);
                if (dt_ns as f64) > callback_late_ns
                    && !anomalies.contains(&DriftAnomalyKind::LateCallback)
                {
                    self.record_anomaly(&mut anomalies, DriftAnomalyKind::LateCallback);
                    requested_action = elevate_action(requested_action, ResetAction::HoldState);
                }
            }
        }

        let final_action = if anomalies.is_empty() {
            self.consecutive_anomalies = 0;
            ResetAction::None
        } else {
            self.consecutive_anomalies = self.consecutive_anomalies.saturating_add(1);
            if self.consecutive_anomalies >= self.config.hard_reset_consecutive_anomalies {
                ResetAction::HardReset
            } else {
                requested_action
            }
        };

        match final_action {
            ResetAction::HardReset => {
                let origin_ppm = self.loop_state.output_ppm;
                self.window.clear();
                self.anchor_loop(info, active_nominal_sr);
                self.smooth_reset = SmoothResetState {
                    active: true,
                    remaining_callbacks: self.config.smooth_reset_callbacks,
                    total_callbacks: self.config.smooth_reset_callbacks,
                    origin_ppm,
                    target_ppm: 0.0,
                    blended_ppm: origin_ppm,
                };
                self.loop_state.output_ppm = origin_ppm;
                self.consecutive_anomalies = 0;
            }
            ResetAction::SoftReset => {
                let origin_ppm = self.loop_state.output_ppm;
                self.window.clear();
                self.anchor_loop(info, active_nominal_sr);
                self.loop_state.dll_ppm = origin_ppm;
                self.loop_state.output_ppm = origin_ppm;
                self.smooth_reset = SmoothResetState {
                    active: true,
                    remaining_callbacks: self.config.smooth_reset_callbacks,
                    total_callbacks: self.config.smooth_reset_callbacks,
                    origin_ppm,
                    target_ppm: origin_ppm,
                    blended_ppm: origin_ppm,
                };
            }
            ResetAction::HoldState => {
                self.loop_state.last_system_time_ns = info.system_time_ns;
                self.loop_state.last_sample_position = info.sample_position;
                self.loop_state.last_sample_rate = active_nominal_sr;
                self.loop_state.last_arrival_ns = info.callback_arrival_ns;
                self.loop_state.lock_confidence = (self.loop_state.lock_confidence * 0.85).max(0.0);
            }
            ResetAction::None => {
                self.update_dll_and_window(info, active_nominal_sr, &mut anomalies);
            }
        }

        let snapshot = self.build_snapshot(flags, anomalies, final_action);
        self.last_snapshot = Some(snapshot.clone());
        Ok(snapshot)
    }

    pub fn deterministic_fingerprint(&self) -> String {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_mix_u64(hash, self.sequence);
        hash = fnv_mix_u64(hash, self.window.len() as u64);
        hash = fnv_mix_u64(hash, self.loop_state.last_system_time_ns);
        hash = fnv_mix_u64(hash, self.loop_state.last_sample_position);
        let ppm_quantized = (self.loop_state.output_ppm * 1_000.0).round() as i64;
        hash = fnv_mix_u64(hash, ppm_quantized as u64);
        for (kind, count) in &self.anomaly_counts {
            hash = fnv_mix_u64(hash, (*kind as u64).saturating_add(1));
            hash = fnv_mix_u64(hash, *count);
        }
        format!("asio-drift-v1:{:016x}", hash)
    }

    fn resolve_effective_nominal_rate(
        &self,
        info: &AsioTimeInfo,
        flags: &AsioFlagDiagnostics,
    ) -> f64 {
        if flags.sample_rate_valid
            && info.sample_rate.is_finite()
            && info.sample_rate >= MIN_NOMINAL_SAMPLE_RATE
            && info.sample_rate <= MAX_NOMINAL_SAMPLE_RATE
        {
            info.sample_rate
        } else {
            self.config.nominal_sample_rate
        }
    }

    fn anchor_loop(&mut self, info: &AsioTimeInfo, nominal_sr: f64) {
        let dt_nom_sec = (info.buffer_size_frames as f64) / nominal_sr;
        let omega = (TAU * self.config.dll_bandwidth_hz * dt_nom_sec).clamp(0.0001, MAX_OMEGA_RAD);
        let b_coeff = (2.0 * self.config.dll_damping_factor * omega).clamp(0.0001, 0.95);
        let c_coeff = (omega * omega).clamp(0.000_000_1, 0.25);
        let period_ns = (dt_nom_sec * NS_PER_SEC).max(MIN_PERIOD_NS);

        self.loop_state = DllLoopState {
            initialized: true,
            t0_ns: info.system_time_ns as f64,
            t1_period_ns: period_ns,
            phase_error_ns: 0.0,
            dll_ppm: 0.0,
            window_ppm: 0.0,
            output_ppm: 0.0,
            b_coeff,
            c_coeff,
            lock_confidence: 0.1,
            last_system_time_ns: info.system_time_ns,
            last_sample_position: info.sample_position,
            last_sample_rate: nominal_sr,
            last_arrival_ns: info.callback_arrival_ns,
        };
    }

    fn update_dll_and_window(
        &mut self,
        info: &AsioTimeInfo,
        nominal_sr: f64,
        anomalies: &mut Vec<DriftAnomalyKind>,
    ) {
        let delta_time_ns = info
            .system_time_ns
            .saturating_sub(self.loop_state.last_system_time_ns);
        let delta_samples = info
            .sample_position
            .saturating_sub(self.loop_state.last_sample_position);

        if delta_time_ns == 0 || delta_samples == 0 {
            self.record_anomaly(anomalies, DriftAnomalyKind::NonFiniteMetric);
            return;
        }

        let actual_sr_instant = ((delta_samples as f64) * NS_PER_SEC) / (delta_time_ns as f64);
        let instant_ppm_raw = ((actual_sr_instant - nominal_sr) / nominal_sr) * PPM_SCALE;
        if !actual_sr_instant.is_finite() || !instant_ppm_raw.is_finite() {
            self.record_anomaly(anomalies, DriftAnomalyKind::NonFiniteMetric);
            return;
        }
        let instant_ppm = instant_ppm_raw.clamp(
            -self.config.max_abs_drift_ppm,
            self.config.max_abs_drift_ppm,
        );

        let dt_nom_sec = (delta_samples as f64) / nominal_sr;
        let omega = (TAU * self.config.dll_bandwidth_hz * dt_nom_sec).clamp(0.0001, MAX_OMEGA_RAD);
        let b_coeff = (2.0 * self.config.dll_damping_factor * omega).clamp(0.0001, 0.95);
        let c_coeff = (omega * omega).clamp(0.000_000_1, 0.25);

        let predicted_time_ns = self.loop_state.t0_ns + self.loop_state.t1_period_ns;
        let observed_time_ns = info.system_time_ns as f64;
        let phase_error_ns = observed_time_ns - predicted_time_ns;

        let new_t0 = predicted_time_ns + b_coeff * phase_error_ns;
        let new_t1 = (self.loop_state.t1_period_ns + c_coeff * phase_error_ns).max(MIN_PERIOD_NS);

        if !new_t0.is_finite() || !new_t1.is_finite() {
            self.record_anomaly(anomalies, DriftAnomalyKind::NonFiniteMetric);
            return;
        }

        let dll_sr = ((delta_samples as f64) * NS_PER_SEC) / new_t1;
        let dll_ppm_raw = ((dll_sr - nominal_sr) / nominal_sr) * PPM_SCALE;
        let dll_ppm = dll_ppm_raw.clamp(
            -self.config.max_abs_drift_ppm,
            self.config.max_abs_drift_ppm,
        );

        if self.window.len() == self.config.window_capacity {
            self.window.pop_front();
        }
        self.window.push_back(DriftWindowSample {
            sequence: self.sequence,
            system_time_ns: info.system_time_ns,
            sample_position: info.sample_position,
            sample_rate: nominal_sr,
            delta_time_ns,
            delta_samples,
            instant_ppm,
        });

        let window_ppm = self.compute_window_ppm(nominal_sr).clamp(
            -self.config.max_abs_drift_ppm,
            self.config.max_abs_drift_ppm,
        );

        let target_ppm = (dll_ppm * 0.65 + window_ppm * 0.35).clamp(
            -self.config.max_abs_drift_ppm,
            self.config.max_abs_drift_ppm,
        );

        let output_ppm = if self.smooth_reset.active {
            let total = self.smooth_reset.total_callbacks.max(1) as f64;
            let done = self
                .smooth_reset
                .total_callbacks
                .saturating_sub(self.smooth_reset.remaining_callbacks)
                .saturating_add(1) as f64;
            let alpha = (done / total).clamp(0.0, 1.0);
            let blended = self.smooth_reset.origin_ppm * (1.0 - alpha) + target_ppm * alpha;
            self.smooth_reset.target_ppm = target_ppm;
            self.smooth_reset.blended_ppm = blended;
            self.smooth_reset.remaining_callbacks =
                self.smooth_reset.remaining_callbacks.saturating_sub(1);
            if self.smooth_reset.remaining_callbacks == 0 {
                self.smooth_reset.active = false;
            }
            blended
        } else {
            target_ppm
        };

        let fill_ratio = (self.window.len() as f64) / (self.config.window_capacity as f64);
        let nominal_period_ns = (dt_nom_sec * NS_PER_SEC).max(MIN_PERIOD_NS);
        let norm_err = (phase_error_ns.abs() / nominal_period_ns).min(1.0);
        let stability_score = (1.0 - norm_err * 4.0).clamp(0.0, 1.0);
        let lock_confidence = (fill_ratio.min(1.0) * 0.55 + stability_score * 0.45).clamp(0.0, 1.0);

        self.loop_state.t0_ns = new_t0;
        self.loop_state.t1_period_ns = new_t1;
        self.loop_state.phase_error_ns = phase_error_ns;
        self.loop_state.dll_ppm = dll_ppm;
        self.loop_state.window_ppm = window_ppm;
        self.loop_state.output_ppm = output_ppm;
        self.loop_state.b_coeff = b_coeff;
        self.loop_state.c_coeff = c_coeff;
        self.loop_state.lock_confidence = lock_confidence;
        self.loop_state.last_system_time_ns = info.system_time_ns;
        self.loop_state.last_sample_position = info.sample_position;
        self.loop_state.last_sample_rate = nominal_sr;
        self.loop_state.last_arrival_ns = info.callback_arrival_ns;
    }

    fn compute_window_ppm(&self, nominal_sr: f64) -> f64 {
        let mut sum_dt: u128 = 0;
        let mut sum_ds: u128 = 0;
        for sample in &self.window {
            sum_dt = sum_dt.saturating_add(sample.delta_time_ns as u128);
            sum_ds = sum_ds.saturating_add(sample.delta_samples as u128);
        }
        if sum_dt == 0 || sum_ds == 0 {
            return 0.0;
        }
        let avg_sr = ((sum_ds as f64) * NS_PER_SEC) / (sum_dt as f64);
        if !avg_sr.is_finite() {
            return 0.0;
        }
        ((avg_sr - nominal_sr) / nominal_sr) * PPM_SCALE
    }

    fn record_anomaly(&mut self, list: &mut Vec<DriftAnomalyKind>, kind: DriftAnomalyKind) {
        if !list.contains(&kind) {
            list.push(kind);
        }
        let entry = self.anomaly_counts.entry(kind).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    fn build_snapshot(
        &self,
        flags: AsioFlagDiagnostics,
        anomalies: Vec<DriftAnomalyKind>,
        reset_action: ResetAction,
    ) -> DriftCorrectionSnapshot {
        let nominal_sr = self.loop_state.last_sample_rate;
        let ratio = 1.0 + self.loop_state.output_ppm / PPM_SCALE;
        let estimated_sample_rate = nominal_sr * ratio;
        let next_ns = (self.loop_state.t0_ns + self.loop_state.t1_period_ns)
            .max(0.0)
            .round() as u64;
        let is_locked = self.loop_state.lock_confidence >= LOCK_CONFIDENCE_THRESHOLD
            && !self.smooth_reset.active
            && anomalies.is_empty();

        DriftCorrectionSnapshot {
            sequence: self.sequence,
            flags,
            anomalies,
            reset_action,
            phase_error_ns: self.loop_state.phase_error_ns,
            dll_ppm: self.loop_state.dll_ppm,
            window_ppm: self.loop_state.window_ppm,
            output_ppm: self.loop_state.output_ppm,
            resampling_ratio: ratio,
            estimated_sample_rate,
            predicted_next_system_time_ns: next_ns,
            smooth_reset: self.smooth_reset,
            lock_confidence: self.loop_state.lock_confidence,
            is_locked,
            window_len: self.window.len(),
            anomaly_counts: self.anomaly_counts.clone(),
        }
    }
}

fn elevate_action(current: ResetAction, candidate: ResetAction) -> ResetAction {
    if action_rank(candidate) > action_rank(current) {
        candidate
    } else {
        current
    }
}

fn action_rank(action: ResetAction) -> u8 {
    match action {
        ResetAction::None => 0,
        ResetAction::HoldState => 1,
        ResetAction::SoftReset => 2,
        ResetAction::HardReset => 3,
    }
}

fn fnv_mix_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
