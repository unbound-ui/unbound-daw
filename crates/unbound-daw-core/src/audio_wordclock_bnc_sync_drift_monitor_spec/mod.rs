use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MAX_EVENT_LOG_LIMIT: usize = 256;
const STANDARD_BNC_IMPEDANCE_OHMS: f64 = 75.0;
const SHORT_CIRCUIT_MAX_OHMS: f64 = 20.0;
const DOUBLE_TERMINATED_MIN_OHMS: f64 = 28.0;
const DOUBLE_TERMINATED_MAX_OHMS: f64 = 48.0;
const NOMINAL_TERMINATION_MIN_OHMS: f64 = 65.0;
const NOMINAL_TERMINATION_MAX_OHMS: f64 = 85.0;
const UNTERMINATED_MIN_OHMS: f64 = 110.0;
const MIN_VALID_VPP_VOLTS: f64 = 1.0;
const MAX_VALID_VPP_VOLTS: f64 = 5.5;
const RATE_MATCH_MAX_PPM: f64 = 5000.0;

#[derive(Debug, Clone, PartialEq)]
pub enum WordClockSpecError {
    InvalidWindowSize { field: &'static str, value: usize },
    InvalidThresholdOrder { lower: f64, upper: f64 },
    NonPositiveValue { field: &'static str, value: f64 },
    NegativeJitterSample { value_ps: f64 },
    UnrecognizedExternalFrequency { measured_hz: f64 },
    InvalidRelockFrameCount { value: usize },
}

impl fmt::Display for WordClockSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWindowSize { field, value } => {
                write!(f, "窗口配置参数无效（{}={}），必须大于 0", field, value)
            }
            Self::InvalidThresholdOrder { lower, upper } => {
                write!(
                    f,
                    "阈值配置顺序无效：下限阈值 {:.2} 必须小于上限阈值 {:.2}",
                    lower, upper
                )
            }
            Self::NonPositiveValue { field, value } => {
                write!(
                    f,
                    "数值配置参数无效（{}={:.3}），必须为有限正数",
                    field, value
                )
            }
            Self::NegativeJitterSample { value_ps } => {
                write!(
                    f,
                    "抖动采样值非法（{:.3} ps），必须为非负有限数值",
                    value_ps
                )
            }
            Self::UnrecognizedExternalFrequency { measured_hz } => {
                write!(
                    f,
                    "无法识别外置字时钟频率：{:.3} Hz 未命中 44.1k 至 384kHz 及其倍频范围",
                    measured_hz
                )
            }
            Self::InvalidRelockFrameCount { value } => {
                write!(f, "恢复重锁稳定帧数配置无效（{}），必须大于 0", value)
            }
        }
    }
}

impl std::error::Error for WordClockSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockSourceTopology {
    Internal,
    WordClockBnc,
    LoopSync,
}

impl ClockSourceTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Internal => "内部主时钟",
            Self::WordClockBnc => "外置 BNC 字时钟",
            Self::LoopSync => "LoopSync 闭环同步时钟",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BncTerminationStatus {
    Terminated75Ohm,
    HighImpedanceUnterminated,
    DoubleTerminated37Point5Ohm,
    ShortCircuitFault,
    OpenCableDisconnected,
    VoltageOutOfRange,
}

impl BncTerminationStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Terminated75Ohm => "75欧姆标准端接正常",
            Self::HighImpedanceUnterminated => "高阻未端接异常",
            Self::DoubleTerminated37Point5Ohm => "双重端接阻抗过低异常",
            Self::ShortCircuitFault => "BNC 线路短路故障",
            Self::OpenCableDisconnected => "BNC 线缆断线或无载波",
            Self::VoltageOutOfRange => "BNC 信号峰峰值电压越界",
        }
    }

    pub fn is_healthy(self) -> bool {
        matches!(self, Self::Terminated75Ohm)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BncElectricalReading {
    pub impedance_ohms: f64,
    pub vpp_volts: f64,
    pub carrier_detected: bool,
}

impl BncElectricalReading {
    pub fn nominal_75ohm() -> Self {
        Self {
            impedance_ohms: STANDARD_BNC_IMPEDANCE_OHMS,
            vpp_volts: 3.3,
            carrier_detected: true,
        }
    }

    pub fn evaluate_termination(self) -> BncTerminationStatus {
        if !self.carrier_detected || !self.impedance_ohms.is_finite() {
            return BncTerminationStatus::OpenCableDisconnected;
        }
        if self.impedance_ohms < SHORT_CIRCUIT_MAX_OHMS {
            return BncTerminationStatus::ShortCircuitFault;
        }
        if (DOUBLE_TERMINATED_MIN_OHMS..=DOUBLE_TERMINATED_MAX_OHMS).contains(&self.impedance_ohms)
        {
            return BncTerminationStatus::DoubleTerminated37Point5Ohm;
        }
        if self.impedance_ohms >= UNTERMINATED_MIN_OHMS {
            return BncTerminationStatus::HighImpedanceUnterminated;
        }
        if !(NOMINAL_TERMINATION_MIN_OHMS..=NOMINAL_TERMINATION_MAX_OHMS)
            .contains(&self.impedance_ohms)
        {
            return BncTerminationStatus::OpenCableDisconnected;
        }
        if !self.vpp_volts.is_finite()
            || self.vpp_volts < MIN_VALID_VPP_VOLTS
            || self.vpp_volts > MAX_VALID_VPP_VOLTS
        {
            return BncTerminationStatus::VoltageOutOfRange;
        }
        BncTerminationStatus::Terminated75Ohm
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NominalSampleRate {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
    Hz352800,
    Hz384000,
}

impl NominalSampleRate {
    pub fn all() -> [Self; 8] {
        [
            Self::Hz44100,
            Self::Hz48000,
            Self::Hz88200,
            Self::Hz96000,
            Self::Hz176400,
            Self::Hz192000,
            Self::Hz352800,
            Self::Hz384000,
        ]
    }

    pub fn hz(self) -> f64 {
        match self {
            Self::Hz44100 => 44_100.0,
            Self::Hz48000 => 48_000.0,
            Self::Hz88200 => 88_200.0,
            Self::Hz96000 => 96_000.0,
            Self::Hz176400 => 176_400.0,
            Self::Hz192000 => 192_000.0,
            Self::Hz352800 => 352_800.0,
            Self::Hz384000 => 384_000.0,
        }
    }

    pub fn base_family_hz(self) -> f64 {
        match self {
            Self::Hz44100 | Self::Hz88200 | Self::Hz176400 | Self::Hz352800 => 44_100.0,
            Self::Hz48000 | Self::Hz96000 | Self::Hz192000 | Self::Hz384000 => 48_000.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockMultiplier {
    Single1x,
    Double2x,
    Quad4x,
    SuperClock256x,
}

impl ClockMultiplier {
    pub fn all() -> [Self; 4] {
        [
            Self::Single1x,
            Self::Double2x,
            Self::Quad4x,
            Self::SuperClock256x,
        ]
    }

    pub fn factor(self) -> u32 {
        match self {
            Self::Single1x => 1,
            Self::Double2x => 2,
            Self::Quad4x => 4,
            Self::SuperClock256x => 256,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Single1x => "1倍标准字时钟",
            Self::Double2x => "2倍频字时钟",
            Self::Quad4x => "4倍频字时钟",
            Self::SuperClock256x => "256倍超级时钟",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectedClockRate {
    pub nominal_rate: NominalSampleRate,
    pub multiplier: ClockMultiplier,
    pub expected_pulse_hz: f64,
    pub measured_pulse_hz: f64,
    pub instant_ppm: f64,
}

pub fn detect_clock_rate_and_multiplier(
    measured_pulse_hz: f64,
    target_rate: NominalSampleRate,
) -> Result<DetectedClockRate, WordClockSpecError> {
    if !measured_pulse_hz.is_finite() || measured_pulse_hz <= 0.0 {
        return Err(WordClockSpecError::UnrecognizedExternalFrequency {
            measured_hz: measured_pulse_hz,
        });
    }

    let mut best: Option<(f64, DetectedClockRate)> = None;
    let base_hz = target_rate.base_family_hz();

    for multiplier in ClockMultiplier::all() {
        let expected_hz = match multiplier {
            ClockMultiplier::SuperClock256x => base_hz * f64::from(multiplier.factor()),
            ClockMultiplier::Single1x => target_rate.hz(),
            ClockMultiplier::Double2x | ClockMultiplier::Quad4x => {
                base_hz * f64::from(multiplier.factor())
            }
        };
        let instant_ppm = ((measured_pulse_hz - expected_hz) / expected_hz) * 1_000_000.0;
        let abs_ppm = instant_ppm.abs();
        if abs_ppm <= RATE_MATCH_MAX_PPM {
            let candidate = DetectedClockRate {
                nominal_rate: target_rate,
                multiplier,
                expected_pulse_hz: expected_hz,
                measured_pulse_hz,
                instant_ppm,
            };
            let should_replace = match best {
                None => true,
                Some((best_abs, _)) => abs_ppm < best_abs,
            };
            if should_replace {
                best = Some((abs_ppm, candidate));
            }
        }
    }

    if let Some((_, detected)) = best {
        return Ok(detected);
    }

    for rate in NominalSampleRate::all() {
        for multiplier in ClockMultiplier::all() {
            let expected_hz = match multiplier {
                ClockMultiplier::SuperClock256x => {
                    rate.base_family_hz() * f64::from(multiplier.factor())
                }
                ClockMultiplier::Single1x => rate.hz(),
                ClockMultiplier::Double2x | ClockMultiplier::Quad4x => {
                    rate.base_family_hz() * f64::from(multiplier.factor())
                }
            };
            let instant_ppm = ((measured_pulse_hz - expected_hz) / expected_hz) * 1_000_000.0;
            let abs_ppm = instant_ppm.abs();
            if abs_ppm <= RATE_MATCH_MAX_PPM {
                let candidate = DetectedClockRate {
                    nominal_rate: rate,
                    multiplier,
                    expected_pulse_hz: expected_hz,
                    measured_pulse_hz,
                    instant_ppm,
                };
                let should_replace = match best {
                    None => true,
                    Some((best_abs, _)) => abs_ppm < best_abs,
                };
                if should_replace {
                    best = Some((abs_ppm, candidate));
                }
            }
        }
    }

    best.map(|(_, detected)| detected)
        .ok_or(WordClockSpecError::UnrecognizedExternalFrequency {
            measured_hz: measured_pulse_hz,
        })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PpmDriftSnapshot {
    pub sample_count: usize,
    pub mean_ppm: f64,
    pub max_abs_ppm: f64,
    pub drift_slope_ppm_per_sec: f64,
}

#[derive(Debug, Clone)]
pub struct PpmDriftEstimator {
    window_capacity: usize,
    samples: VecDeque<(u64, f64)>,
}

impl PpmDriftEstimator {
    pub fn new(window_capacity: usize) -> Result<Self, WordClockSpecError> {
        if window_capacity == 0 {
            return Err(WordClockSpecError::InvalidWindowSize {
                field: "ppm_window_capacity",
                value: window_capacity,
            });
        }
        Ok(Self {
            window_capacity,
            samples: VecDeque::with_capacity(window_capacity),
        })
    }

    pub fn push(&mut self, timestamp_ms: u64, ppm: f64) -> PpmDriftSnapshot {
        if self.samples.len() == self.window_capacity {
            let _ = self.samples.pop_front();
        }
        self.samples.push_back((timestamp_ms, ppm));
        self.snapshot()
    }

    pub fn clear(&mut self) {
        self.samples.clear();
    }

    pub fn snapshot(&self) -> PpmDriftSnapshot {
        let count = self.samples.len();
        if count == 0 {
            return PpmDriftSnapshot {
                sample_count: 0,
                mean_ppm: 0.0,
                max_abs_ppm: 0.0,
                drift_slope_ppm_per_sec: 0.0,
            };
        }
        let mut sum = 0.0;
        let mut max_abs = 0.0_f64;
        for &(_, ppm) in &self.samples {
            sum += ppm;
            let abs_val = ppm.abs();
            if abs_val > max_abs {
                max_abs = abs_val;
            }
        }
        let mean_ppm = sum / (count as f64);
        let slope = match (self.samples.front(), self.samples.back()) {
            (Some(&(t0, p0)), Some(&(t1, p1))) if t1 > t0 => {
                let dt_sec = ((t1 - t0) as f64) / 1000.0;
                (p1 - p0) / dt_sec
            }
            _ => 0.0,
        };
        PpmDriftSnapshot {
            sample_count: count,
            mean_ppm,
            max_abs_ppm: max_abs,
            drift_slope_ppm_per_sec: slope,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JitterGrade {
    ReferenceLow,
    Acceptable,
    Elevated,
    CriticalExcess,
}

impl JitterGrade {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ReferenceLow => "参考级超低抖动",
            Self::Acceptable => "正常可用抖动",
            Self::Elevated => "抖动偏高预警",
            Self::CriticalExcess => "抖动严重超限",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JitterStats {
    pub sample_count: usize,
    pub rms_ps: f64,
    pub peak_to_peak_ps: f64,
    pub mean_ps: f64,
    pub grade: JitterGrade,
}

#[derive(Debug, Clone)]
pub struct JitterAnalyzer {
    window_capacity: usize,
    warning_rms_ps: f64,
    critical_rms_ps: f64,
    samples_ps: VecDeque<f64>,
}

impl JitterAnalyzer {
    pub fn new(
        window_capacity: usize,
        warning_rms_ps: f64,
        critical_rms_ps: f64,
    ) -> Result<Self, WordClockSpecError> {
        if window_capacity == 0 {
            return Err(WordClockSpecError::InvalidWindowSize {
                field: "jitter_window_capacity",
                value: window_capacity,
            });
        }
        if !warning_rms_ps.is_finite() || warning_rms_ps <= 0.0 {
            return Err(WordClockSpecError::NonPositiveValue {
                field: "warning_rms_ps",
                value: warning_rms_ps,
            });
        }
        if !critical_rms_ps.is_finite() || critical_rms_ps <= 0.0 {
            return Err(WordClockSpecError::NonPositiveValue {
                field: "critical_rms_ps",
                value: critical_rms_ps,
            });
        }
        if warning_rms_ps >= critical_rms_ps {
            return Err(WordClockSpecError::InvalidThresholdOrder {
                lower: warning_rms_ps,
                upper: critical_rms_ps,
            });
        }
        Ok(Self {
            window_capacity,
            warning_rms_ps,
            critical_rms_ps,
            samples_ps: VecDeque::with_capacity(window_capacity),
        })
    }

    pub fn push(&mut self, jitter_ps: f64) -> Result<JitterStats, WordClockSpecError> {
        if !jitter_ps.is_finite() || jitter_ps < 0.0 {
            return Err(WordClockSpecError::NegativeJitterSample {
                value_ps: jitter_ps,
            });
        }
        if self.samples_ps.len() == self.window_capacity {
            let _ = self.samples_ps.pop_front();
        }
        self.samples_ps.push_back(jitter_ps);
        Ok(self.stats())
    }

    pub fn clear(&mut self) {
        self.samples_ps.clear();
    }

    pub fn stats(&self) -> JitterStats {
        let count = self.samples_ps.len();
        if count == 0 {
            return JitterStats {
                sample_count: 0,
                rms_ps: 0.0,
                peak_to_peak_ps: 0.0,
                mean_ps: 0.0,
                grade: JitterGrade::ReferenceLow,
            };
        }
        let mut sum = 0.0;
        let mut sum_sq = 0.0;
        let mut min_val = f64::INFINITY;
        let mut max_val = 0.0_f64;
        for &val in &self.samples_ps {
            sum += val;
            sum_sq += val * val;
            if val < min_val {
                min_val = val;
            }
            if val > max_val {
                max_val = val;
            }
        }
        let mean_ps = sum / (count as f64);
        let rms_ps = (sum_sq / (count as f64)).sqrt();
        let peak_to_peak_ps = (max_val - min_val).max(0.0);
        let grade = if rms_ps >= self.critical_rms_ps {
            JitterGrade::CriticalExcess
        } else if rms_ps >= self.warning_rms_ps {
            JitterGrade::Elevated
        } else if rms_ps <= 50.0 {
            JitterGrade::ReferenceLow
        } else {
            JitterGrade::Acceptable
        };
        JitterStats {
            sample_count: count,
            rms_ps,
            peak_to_peak_ps,
            mean_ps,
            grade,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncLockState {
    Acquiring,
    Locked,
    DriftWarning,
    HoldoverFallbackInternal,
    ReacquiringRelock,
}

impl SyncLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Acquiring => "外置时钟捕获中",
            Self::Locked => "外置字时钟稳定锁定",
            Self::DriftWarning => "频偏或抖动超限告警",
            Self::HoldoverFallbackInternal => "失锁已回退至内部时钟",
            Self::ReacquiringRelock => "外置时钟恢复重锁过渡中",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SrcInterventionMode {
    Bypassed,
    MicroPitchTracking,
    SmoothCrossfadeEngaged,
    FullAsynchronousSrc,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SrcDecision {
    pub mode: SrcInterventionMode,
    pub crossfade_ms: f64,
    pub target_resample_ratio: f64,
    pub reason_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertSeverity {
    Info,
    Warning,
    Critical,
    Emergency,
}

impl AlertSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "告警",
            Self::Critical => "严重",
            Self::Emergency => "紧急失锁",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncEventKind {
    LockAcquired,
    TerminationAnomaly,
    MultiplierChanged,
    DriftThresholdExceeded,
    JitterThresholdExceeded,
    CarrierLostFallback,
    RelockStarted,
    RelockCompleted,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncEventLogEntry {
    pub timestamp_ms: u64,
    pub severity: AlertSeverity,
    pub kind: SyncEventKind,
    pub active_topology: ClockSourceTopology,
    pub mean_ppm: f64,
    pub jitter_rms_ps: f64,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WordClockMonitorConfig {
    pub preferred_topology: ClockSourceTopology,
    pub target_sample_rate: NominalSampleRate,
    pub ppm_window_capacity: usize,
    pub jitter_window_capacity: usize,
    pub ppm_warning_threshold: f64,
    pub ppm_unlock_threshold: f64,
    pub jitter_warning_rms_ps: f64,
    pub jitter_critical_rms_ps: f64,
    pub relock_stable_frames: usize,
    pub smooth_crossfade_ms: f64,
}

impl WordClockMonitorConfig {
    pub fn studio_default(
        preferred_topology: ClockSourceTopology,
        target_sample_rate: NominalSampleRate,
    ) -> Self {
        Self {
            preferred_topology,
            target_sample_rate,
            ppm_window_capacity: 8,
            jitter_window_capacity: 8,
            ppm_warning_threshold: 20.0,
            ppm_unlock_threshold: 100.0,
            jitter_warning_rms_ps: 200.0,
            jitter_critical_rms_ps: 500.0,
            relock_stable_frames: 3,
            smooth_crossfade_ms: 15.0,
        }
    }

    pub fn validate(&self) -> Result<(), WordClockSpecError> {
        if self.ppm_window_capacity == 0 {
            return Err(WordClockSpecError::InvalidWindowSize {
                field: "ppm_window_capacity",
                value: self.ppm_window_capacity,
            });
        }
        if self.jitter_window_capacity == 0 {
            return Err(WordClockSpecError::InvalidWindowSize {
                field: "jitter_window_capacity",
                value: self.jitter_window_capacity,
            });
        }
        if !self.ppm_warning_threshold.is_finite() || self.ppm_warning_threshold <= 0.0 {
            return Err(WordClockSpecError::NonPositiveValue {
                field: "ppm_warning_threshold",
                value: self.ppm_warning_threshold,
            });
        }
        if !self.ppm_unlock_threshold.is_finite() || self.ppm_unlock_threshold <= 0.0 {
            return Err(WordClockSpecError::NonPositiveValue {
                field: "ppm_unlock_threshold",
                value: self.ppm_unlock_threshold,
            });
        }
        if self.ppm_warning_threshold >= self.ppm_unlock_threshold {
            return Err(WordClockSpecError::InvalidThresholdOrder {
                lower: self.ppm_warning_threshold,
                upper: self.ppm_unlock_threshold,
            });
        }
        if !self.jitter_warning_rms_ps.is_finite() || self.jitter_warning_rms_ps <= 0.0 {
            return Err(WordClockSpecError::NonPositiveValue {
                field: "jitter_warning_rms_ps",
                value: self.jitter_warning_rms_ps,
            });
        }
        if !self.jitter_critical_rms_ps.is_finite() || self.jitter_critical_rms_ps <= 0.0 {
            return Err(WordClockSpecError::NonPositiveValue {
                field: "jitter_critical_rms_ps",
                value: self.jitter_critical_rms_ps,
            });
        }
        if self.jitter_warning_rms_ps >= self.jitter_critical_rms_ps {
            return Err(WordClockSpecError::InvalidThresholdOrder {
                lower: self.jitter_warning_rms_ps,
                upper: self.jitter_critical_rms_ps,
            });
        }
        if self.relock_stable_frames == 0 {
            return Err(WordClockSpecError::InvalidRelockFrameCount {
                value: self.relock_stable_frames,
            });
        }
        if !self.smooth_crossfade_ms.is_finite() || self.smooth_crossfade_ms <= 0.0 {
            return Err(WordClockSpecError::NonPositiveValue {
                field: "smooth_crossfade_ms",
                value: self.smooth_crossfade_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WordClockObservation {
    pub timestamp_ms: u64,
    pub bnc_reading: BncElectricalReading,
    pub measured_pulse_hz: f64,
    pub jitter_sample_ps: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WordClockTelemetryFrame {
    pub lock_state: SyncLockState,
    pub active_topology: ClockSourceTopology,
    pub termination_status: BncTerminationStatus,
    pub detected_rate: Option<DetectedClockRate>,
    pub ppm_snapshot: PpmDriftSnapshot,
    pub jitter_stats: JitterStats,
    pub src_decision: SrcDecision,
    pub stable_relock_counter: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WordClockDiagnosticsSummary {
    pub current_state: SyncLockState,
    pub active_topology: ClockSourceTopology,
    pub severity_counts: BTreeMap<AlertSeverity, usize>,
    pub active_alerts_zh: BTreeSet<String>,
    pub total_events: usize,
}

#[derive(Debug, Clone)]
pub struct WordClockSyncMonitor {
    config: WordClockMonitorConfig,
    lock_state: SyncLockState,
    active_topology: ClockSourceTopology,
    last_multiplier: Option<ClockMultiplier>,
    ppm_estimator: PpmDriftEstimator,
    jitter_analyzer: JitterAnalyzer,
    stable_relock_counter: usize,
    event_log: VecDeque<SyncEventLogEntry>,
    active_alerts_zh: BTreeSet<String>,
}

impl WordClockSyncMonitor {
    pub fn new(config: WordClockMonitorConfig) -> Result<Self, WordClockSpecError> {
        config.validate()?;
        let ppm_estimator = PpmDriftEstimator::new(config.ppm_window_capacity)?;
        let jitter_analyzer = JitterAnalyzer::new(
            config.jitter_window_capacity,
            config.jitter_warning_rms_ps,
            config.jitter_critical_rms_ps,
        )?;
        let initial_state = match config.preferred_topology {
            ClockSourceTopology::Internal => SyncLockState::Locked,
            ClockSourceTopology::WordClockBnc | ClockSourceTopology::LoopSync => {
                SyncLockState::Acquiring
            }
        };
        let active_topology = config.preferred_topology;
        Ok(Self {
            config,
            lock_state: initial_state,
            active_topology,
            last_multiplier: None,
            ppm_estimator,
            jitter_analyzer,
            stable_relock_counter: 0,
            event_log: VecDeque::new(),
            active_alerts_zh: BTreeSet::new(),
        })
    }

    pub fn ingest_observation(
        &mut self,
        observation: WordClockObservation,
    ) -> Result<WordClockTelemetryFrame, WordClockSpecError> {
        let jitter_stats = self.jitter_analyzer.push(observation.jitter_sample_ps)?;
        let termination_status = observation.bnc_reading.evaluate_termination();

        if self.config.preferred_topology == ClockSourceTopology::Internal {
            let ppm_snapshot = self.ppm_estimator.push(observation.timestamp_ms, 0.0);
            self.lock_state = SyncLockState::Locked;
            self.active_topology = ClockSourceTopology::Internal;
            let src_decision = SrcDecision {
                mode: SrcInterventionMode::Bypassed,
                crossfade_ms: 0.0,
                target_resample_ratio: 1.0,
                reason_zh: String::from("使用内部主时钟运行，无需重采样介入"),
            };
            return Ok(WordClockTelemetryFrame {
                lock_state: self.lock_state,
                active_topology: self.active_topology,
                termination_status,
                detected_rate: None,
                ppm_snapshot,
                jitter_stats,
                src_decision,
                stable_relock_counter: self.stable_relock_counter,
            });
        }

        let hard_electrical_fault = matches!(
            termination_status,
            BncTerminationStatus::OpenCableDisconnected | BncTerminationStatus::ShortCircuitFault
        );

        let detected_rate = if hard_electrical_fault {
            None
        } else {
            detect_clock_rate_and_multiplier(
                observation.measured_pulse_hz,
                self.config.target_sample_rate,
            )
            .ok()
        };

        if hard_electrical_fault || detected_rate.is_none() {
            let reason = if hard_electrical_fault {
                format!(
                    "检测到 {}，外置时钟载波失效，立即回退至内部主时钟",
                    termination_status.label_zh()
                )
            } else {
                format!(
                    "外置输入频率 {:.2} Hz 无法匹配目标采样率体系，立即回退至内部主时钟",
                    observation.measured_pulse_hz
                )
            };
            return Ok(self.trigger_internal_fallback(
                observation.timestamp_ms,
                termination_status,
                jitter_stats,
                reason,
            ));
        }

        let rate_info = match detected_rate {
            Some(info) => info,
            None => {
                return Ok(self.trigger_internal_fallback(
                    observation.timestamp_ms,
                    termination_status,
                    jitter_stats,
                    String::from("外置时钟速率识别缺失，回退至内部主时钟"),
                ));
            }
        };

        if self.last_multiplier != Some(rate_info.multiplier) {
            self.last_multiplier = Some(rate_info.multiplier);
            self.record_event(
                observation.timestamp_ms,
                AlertSeverity::Info,
                SyncEventKind::MultiplierChanged,
                rate_info.instant_ppm,
                jitter_stats.rms_ps,
                format!(
                    "识别到外置倍频模式：{}（标称 {:.0} Hz，实测 {:.2} Hz）",
                    rate_info.multiplier.label_zh(),
                    rate_info.nominal_rate.hz(),
                    rate_info.measured_pulse_hz
                ),
            );
        }

        let ppm_snapshot = self
            .ppm_estimator
            .push(observation.timestamp_ms, rate_info.instant_ppm);

        if ppm_snapshot.mean_ppm.abs() >= self.config.ppm_unlock_threshold {
            let reason = format!(
                "滑动窗口频偏达 {:.2} ppm，超过失锁上限 {:.2} ppm，切换回内部主时钟",
                ppm_snapshot.mean_ppm, self.config.ppm_unlock_threshold
            );
            return Ok(self.trigger_internal_fallback(
                observation.timestamp_ms,
                termination_status,
                jitter_stats,
                reason,
            ));
        }

        let mut has_warning = false;

        if !termination_status.is_healthy() {
            has_warning = true;
            self.active_alerts_zh
                .insert(String::from(termination_status.label_zh()));
            self.record_event(
                observation.timestamp_ms,
                AlertSeverity::Warning,
                SyncEventKind::TerminationAnomaly,
                ppm_snapshot.mean_ppm,
                jitter_stats.rms_ps,
                format!(
                    "BNC 端接状态异常：{}（阻抗 {:.1} 欧姆，峰峰值 {:.2} V）",
                    termination_status.label_zh(),
                    observation.bnc_reading.impedance_ohms,
                    observation.bnc_reading.vpp_volts
                ),
            );
        } else {
            self.active_alerts_zh
                .remove(BncTerminationStatus::HighImpedanceUnterminated.label_zh());
            self.active_alerts_zh
                .remove(BncTerminationStatus::DoubleTerminated37Point5Ohm.label_zh());
            self.active_alerts_zh
                .remove(BncTerminationStatus::VoltageOutOfRange.label_zh());
        }

        let drift_warning = ppm_snapshot.mean_ppm.abs() >= self.config.ppm_warning_threshold;
        if drift_warning {
            has_warning = true;
            self.active_alerts_zh
                .insert(String::from("外置字时钟 PPM 频偏超限"));
            self.record_event(
                observation.timestamp_ms,
                AlertSeverity::Warning,
                SyncEventKind::DriftThresholdExceeded,
                ppm_snapshot.mean_ppm,
                jitter_stats.rms_ps,
                format!(
                    "滑动窗口平均频偏 {:.2} ppm 超过预警阈值 {:.2} ppm",
                    ppm_snapshot.mean_ppm, self.config.ppm_warning_threshold
                ),
            );
        } else {
            self.active_alerts_zh.remove("外置字时钟 PPM 频偏超限");
        }

        let jitter_critical = jitter_stats.grade == JitterGrade::CriticalExcess;
        let jitter_warning = jitter_stats.grade == JitterGrade::Elevated || jitter_critical;
        if jitter_warning {
            has_warning = true;
            let severity = if jitter_critical {
                AlertSeverity::Critical
            } else {
                AlertSeverity::Warning
            };
            self.active_alerts_zh
                .insert(String::from("外置字时钟抖动超限"));
            self.record_event(
                observation.timestamp_ms,
                severity,
                SyncEventKind::JitterThresholdExceeded,
                ppm_snapshot.mean_ppm,
                jitter_stats.rms_ps,
                format!(
                    "时钟抖动达到 {:.1} ps RMS（{}）",
                    jitter_stats.rms_ps,
                    jitter_stats.grade.label_zh()
                ),
            );
        } else {
            self.active_alerts_zh.remove("外置字时钟抖动超限");
        }

        let resample_ratio = 1.0 + (ppm_snapshot.mean_ppm / 1_000_000.0);

        match self.lock_state {
            SyncLockState::HoldoverFallbackInternal | SyncLockState::ReacquiringRelock => {
                if has_warning {
                    self.stable_relock_counter = 0;
                    self.lock_state = SyncLockState::HoldoverFallbackInternal;
                    self.active_topology = ClockSourceTopology::Internal;
                } else {
                    if self.lock_state == SyncLockState::HoldoverFallbackInternal {
                        self.lock_state = SyncLockState::ReacquiringRelock;
                        self.stable_relock_counter = 1;
                        self.record_event(
                            observation.timestamp_ms,
                            AlertSeverity::Info,
                            SyncEventKind::RelockStarted,
                            ppm_snapshot.mean_ppm,
                            jitter_stats.rms_ps,
                            String::from("外置字时钟信号已恢复稳定，启动滞回重锁验证"),
                        );
                    } else {
                        self.stable_relock_counter += 1;
                    }

                    if self.stable_relock_counter >= self.config.relock_stable_frames {
                        self.lock_state = SyncLockState::Locked;
                        self.active_topology = self.config.preferred_topology;
                        self.stable_relock_counter = 0;
                        self.active_alerts_zh.remove("外置时钟失锁回退内部时钟");
                        self.record_event(
                            observation.timestamp_ms,
                            AlertSeverity::Info,
                            SyncEventKind::RelockCompleted,
                            ppm_snapshot.mean_ppm,
                            jitter_stats.rms_ps,
                            format!(
                                "外置时钟已通过连续稳定窗口校验，重新锁定至 {}",
                                self.active_topology.label_zh()
                            ),
                        );
                    }
                }
            }
            SyncLockState::Acquiring => {
                if has_warning {
                    self.lock_state = SyncLockState::DriftWarning;
                    self.active_topology = self.config.preferred_topology;
                } else {
                    self.lock_state = SyncLockState::Locked;
                    self.active_topology = self.config.preferred_topology;
                    self.record_event(
                        observation.timestamp_ms,
                        AlertSeverity::Info,
                        SyncEventKind::LockAcquired,
                        ppm_snapshot.mean_ppm,
                        jitter_stats.rms_ps,
                        format!(
                            "首次完成 {} 锁定（{}）",
                            self.active_topology.label_zh(),
                            rate_info.multiplier.label_zh()
                        ),
                    );
                }
            }
            SyncLockState::Locked | SyncLockState::DriftWarning => {
                self.active_topology = self.config.preferred_topology;
                if has_warning {
                    self.lock_state = SyncLockState::DriftWarning;
                } else {
                    self.lock_state = SyncLockState::Locked;
                }
            }
        }

        let src_decision = match self.lock_state {
            SyncLockState::Locked => SrcDecision {
                mode: SrcInterventionMode::Bypassed,
                crossfade_ms: 0.0,
                target_resample_ratio: 1.0,
                reason_zh: String::from("外置时钟锁定稳定，保持硬件直通并旁路 SRC"),
            },
            SyncLockState::DriftWarning => {
                if jitter_critical {
                    SrcDecision {
                        mode: SrcInterventionMode::SmoothCrossfadeEngaged,
                        crossfade_ms: self.config.smooth_crossfade_ms,
                        target_resample_ratio: resample_ratio,
                        reason_zh: String::from("抖动严重超限，平滑切入异步 SRC 隔离时钟毛刺"),
                    }
                } else {
                    SrcDecision {
                        mode: SrcInterventionMode::MicroPitchTracking,
                        crossfade_ms: self.config.smooth_crossfade_ms * 0.5,
                        target_resample_ratio: resample_ratio,
                        reason_zh: String::from("检测到频偏或端接告警，启用微调重采样跟踪漂移"),
                    }
                }
            }
            SyncLockState::ReacquiringRelock => SrcDecision {
                mode: SrcInterventionMode::SmoothCrossfadeEngaged,
                crossfade_ms: self.config.smooth_crossfade_ms,
                target_resample_ratio: resample_ratio,
                reason_zh: String::from("重锁过渡期间保持平滑 SRC 淡出，避免音高跳变"),
            },
            SyncLockState::HoldoverFallbackInternal => SrcDecision {
                mode: SrcInterventionMode::FullAsynchronousSrc,
                crossfade_ms: self.config.smooth_crossfade_ms,
                target_resample_ratio: 1.0,
                reason_zh: String::from("处于内部时钟回退保持状态，启用全异步 SRC 保障音频连续"),
            },
            SyncLockState::Acquiring => SrcDecision {
                mode: SrcInterventionMode::MicroPitchTracking,
                crossfade_ms: self.config.smooth_crossfade_ms,
                target_resample_ratio: resample_ratio,
                reason_zh: String::from("外置时钟捕获阶段启用轻度 SRC 缓冲保护"),
            },
        };

        Ok(WordClockTelemetryFrame {
            lock_state: self.lock_state,
            active_topology: self.active_topology,
            termination_status,
            detected_rate: Some(rate_info),
            ppm_snapshot,
            jitter_stats,
            src_decision,
            stable_relock_counter: self.stable_relock_counter,
        })
    }

    fn trigger_internal_fallback(
        &mut self,
        timestamp_ms: u64,
        termination_status: BncTerminationStatus,
        jitter_stats: JitterStats,
        reason_zh: String,
    ) -> WordClockTelemetryFrame {
        let was_fallback = self.lock_state == SyncLockState::HoldoverFallbackInternal;
        self.lock_state = SyncLockState::HoldoverFallbackInternal;
        self.active_topology = ClockSourceTopology::Internal;
        self.stable_relock_counter = 0;
        self.ppm_estimator.clear();
        self.active_alerts_zh
            .insert(String::from("外置时钟失锁回退内部时钟"));

        if !was_fallback {
            self.record_event(
                timestamp_ms,
                AlertSeverity::Emergency,
                SyncEventKind::CarrierLostFallback,
                0.0,
                jitter_stats.rms_ps,
                reason_zh,
            );
        }

        let src_decision = SrcDecision {
            mode: SrcInterventionMode::FullAsynchronousSrc,
            crossfade_ms: self.config.smooth_crossfade_ms,
            target_resample_ratio: 1.0,
            reason_zh: String::from("外置时钟失锁，已无缝切换至内部主时钟并全量介入异步 SRC"),
        };

        WordClockTelemetryFrame {
            lock_state: self.lock_state,
            active_topology: self.active_topology,
            termination_status,
            detected_rate: None,
            ppm_snapshot: self.ppm_estimator.snapshot(),
            jitter_stats,
            src_decision,
            stable_relock_counter: self.stable_relock_counter,
        }
    }

    fn record_event(
        &mut self,
        timestamp_ms: u64,
        severity: AlertSeverity,
        kind: SyncEventKind,
        mean_ppm: f64,
        jitter_rms_ps: f64,
        message_zh: String,
    ) {
        if self.event_log.len() == MAX_EVENT_LOG_LIMIT {
            let _ = self.event_log.pop_front();
        }
        self.event_log.push_back(SyncEventLogEntry {
            timestamp_ms,
            severity,
            kind,
            active_topology: self.active_topology,
            mean_ppm,
            jitter_rms_ps,
            message_zh,
        });
    }

    pub fn lock_state(&self) -> SyncLockState {
        self.lock_state
    }

    pub fn active_topology(&self) -> ClockSourceTopology {
        self.active_topology
    }

    pub fn event_log(&self) -> &VecDeque<SyncEventLogEntry> {
        &self.event_log
    }

    pub fn diagnostics_summary(&self) -> WordClockDiagnosticsSummary {
        let mut severity_counts = BTreeMap::new();
        for entry in &self.event_log {
            let counter = severity_counts.entry(entry.severity).or_insert(0);
            *counter += 1;
        }
        WordClockDiagnosticsSummary {
            current_state: self.lock_state,
            active_topology: self.active_topology,
            severity_counts,
            active_alerts_zh: self.active_alerts_zh.clone(),
            total_events: self.event_log.len(),
        }
    }
}

#[cfg(test)]
mod tests;
