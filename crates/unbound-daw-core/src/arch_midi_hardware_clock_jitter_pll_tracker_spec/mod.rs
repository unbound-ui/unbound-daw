use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_PPQN: u32 = 24;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const NANOS_PER_SEC: f64 = 1_000_000_000.0;
const NANOS_PER_MIN: f64 = 60_000_000_000.0;
const NANOS_PER_US: f64 = 1_000.0;
const NANOS_PER_MS: f64 = 1_000_000.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const TWO_PI: f64 = 6.283_185_307_179_586;

const MIN_ALLOWED_BPM: f64 = 1.0;
const MAX_ALLOWED_BPM: f64 = 999.0;
const MIN_ALLOWED_SAMPLE_RATE: u32 = 8_000;
const MAX_ALLOWED_SAMPLE_RATE: u32 = 768_000;
const MAX_ALLOWED_PPQN: u32 = 960;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PllError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidPpqn {
        ppqn: u32,
    },
    InvalidBpmRange {
        min_bpm_x100: i64,
        max_bpm_x100: i64,
    },
    InvalidInitialBpm {
        bpm_x100: i64,
    },
    InvalidLoopBandwidth {
        bandwidth_hz_x1000: i64,
    },
    InvalidDampingRatio {
        damping_x1000: i64,
    },
    InvalidDriftClamp {
        max_drift_ppm_x10: i64,
    },
    InvalidSlewLimit {
        max_bpm_per_sec_x100: i64,
    },
    InvalidOutlierGate {
        sigma_x100: i64,
        ratio_x100: i64,
    },
    InvalidLockThresholds {
        acquire_pulses: u32,
        relock_error_us: u64,
        lost_timeout_ms: u64,
    },
    NonFiniteInput {
        field: String,
    },
    NonMonotonicTimestamp {
        previous_ns: u64,
        current_ns: u64,
    },
    InvalidStatusByte {
        status: u8,
    },
    InvalidSourceId {
        reason: String,
    },
    DuplicateSourceId {
        source_id: String,
    },
    UnknownSourceId {
        source_id: String,
    },
    NoClockSources,
    InvalidHistoryCapacity {
        capacity: usize,
    },
    InvalidJitterLimit {
        max_rms_us_x10: i64,
    },
}

impl fmt::Display for PllError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率超出允许范围（{} Hz，需在 8000 至 768000 Hz 之间）",
                    rate_hz
                )
            }
            Self::InvalidPpqn { ppqn } => {
                write!(f, "每四分音符脉冲数无效（{}，需在 1 至 960 之间）", ppqn)
            }
            Self::InvalidBpmRange {
                min_bpm_x100,
                max_bpm_x100,
            } => {
                write!(
                    f,
                    "速度范围无效（最小 {:.2} BPM，最大 {:.2} BPM）",
                    (*min_bpm_x100 as f64) / 100.0,
                    (*max_bpm_x100 as f64) / 100.0
                )
            }
            Self::InvalidInitialBpm { bpm_x100 } => {
                write!(
                    f,
                    "初始速度超出有效范围（{:.2} BPM）",
                    (*bpm_x100 as f64) / 100.0
                )
            }
            Self::InvalidLoopBandwidth { bandwidth_hz_x1000 } => {
                write!(
                    f,
                    "环路带宽无效（{:.3} Hz，必须为有限正数且不超过 20.000 Hz）",
                    (*bandwidth_hz_x1000 as f64) / 1000.0
                )
            }
            Self::InvalidDampingRatio { damping_x1000 } => {
                write!(
                    f,
                    "阻尼系数无效（{:.3}，需在 0.250 至 4.000 之间）",
                    (*damping_x1000 as f64) / 1000.0
                )
            }
            Self::InvalidDriftClamp { max_drift_ppm_x10 } => {
                write!(
                    f,
                    "漂移限幅无效（{:.1} ppm，需在 10.0 至 200000.0 ppm 之间）",
                    (*max_drift_ppm_x10 as f64) / 10.0
                )
            }
            Self::InvalidSlewLimit {
                max_bpm_per_sec_x100,
            } => {
                write!(
                    f,
                    "速率斜率限制无效（{:.2} BPM/s，必须为正数）",
                    (*max_bpm_per_sec_x100 as f64) / 100.0
                )
            }
            Self::InvalidOutlierGate {
                sigma_x100,
                ratio_x100,
            } => {
                write!(
                    f,
                    "离群脉冲门限无效（标准差倍数 {:.2}，周期比值阈值 {:.2}）",
                    (*sigma_x100 as f64) / 100.0,
                    (*ratio_x100 as f64) / 100.0
                )
            }
            Self::InvalidLockThresholds {
                acquire_pulses,
                relock_error_us,
                lost_timeout_ms,
            } => {
                write!(
                    f,
                    "锁定阈值配置无效（捕获脉冲数 {}，失锁误差 {} 微秒，超时 {} 毫秒）",
                    acquire_pulses, relock_error_us, lost_timeout_ms
                )
            }
            Self::NonFiniteInput { field } => {
                write!(f, "字段「{}」包含非有限数值（NaN 或无穷大）", field)
            }
            Self::NonMonotonicTimestamp {
                previous_ns,
                current_ns,
            } => {
                write!(
                    f,
                    "时钟时间戳发生回退（上一时刻 {} ns，当前时刻 {} ns）",
                    previous_ns, current_ns
                )
            }
            Self::InvalidStatusByte { status } => {
                write!(f, "无效的 MIDI 实时时钟状态字节（0x{:02X}）", status)
            }
            Self::InvalidSourceId { reason } => {
                write!(f, "时钟源标识无效：{}", reason)
            }
            Self::DuplicateSourceId { source_id } => {
                write!(f, "时钟源标识重复：「{}」已注册", source_id)
            }
            Self::UnknownSourceId { source_id } => {
                write!(f, "未找到已注册的时钟源：「{}」", source_id)
            }
            Self::NoClockSources => write!(f, "时钟源中枢尚未注册任何硬件时钟端口"),
            Self::InvalidHistoryCapacity { capacity } => {
                write!(f, "采样窗口容量无效（{}，需在 4 至 4096 之间）", capacity)
            }
            Self::InvalidJitterLimit { max_rms_us_x10 } => {
                write!(
                    f,
                    "抖动上限无效（{:.1} 微秒，必须为正数）",
                    (*max_rms_us_x10 as f64) / 10.0
                )
            }
        }
    }
}

impl std::error::Error for PllError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiClockByte {
    TimingClock,
    Start,
    Continue,
    Stop,
    ActiveSensing,
    SystemReset,
}

impl MidiClockByte {
    pub fn from_byte(status: u8) -> Result<Self, PllError> {
        match status {
            0xF8 => Ok(Self::TimingClock),
            0xFA => Ok(Self::Start),
            0xFB => Ok(Self::Continue),
            0xFC => Ok(Self::Stop),
            0xFE => Ok(Self::ActiveSensing),
            0xFF => Ok(Self::SystemReset),
            _ => Err(PllError::InvalidStatusByte { status }),
        }
    }

    pub fn to_byte(self) -> u8 {
        match self {
            Self::TimingClock => 0xF8,
            Self::Start => 0xFA,
            Self::Continue => 0xFB,
            Self::Stop => 0xFC,
            Self::ActiveSensing => 0xFE,
            Self::SystemReset => 0xFF,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TimingClock => "定时时钟",
            Self::Start => "开始",
            Self::Continue => "继续",
            Self::Stop => "停止",
            Self::ActiveSensing => "主动传感",
            Self::SystemReset => "系统复位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiClockEvent {
    pub kind: MidiClockByte,
    pub timestamp_ns: u64,
    pub port_sequence: u64,
}

impl MidiClockEvent {
    pub fn new(kind: MidiClockByte, timestamp_ns: u64, port_sequence: u64) -> Self {
        Self {
            kind,
            timestamp_ns,
            port_sequence,
        }
    }

    pub fn from_raw(status: u8, timestamp_ns: u64, port_sequence: u64) -> Result<Self, PllError> {
        let kind = MidiClockByte::from_byte(status)?;
        Ok(Self::new(kind, timestamp_ns, port_sequence))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportState {
    Stopped,
    Running,
    Paused,
}

impl TransportState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::Running => "运行中",
            Self::Paused => "已暂停",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockState {
    Unlocked,
    Acquiring,
    Locked,
    Holdover,
    Faulted,
}

impl LockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Acquiring => "捕获中",
            Self::Locked => "已锁定",
            Self::Holdover => "保持中",
            Self::Faulted => "故障",
        }
    }

    pub fn stability_rank(self) -> u8 {
        match self {
            Self::Locked => 4,
            Self::Acquiring => 3,
            Self::Holdover => 2,
            Self::Unlocked => 1,
            Self::Faulted => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PllProfile {
    LowLatencyLive,
    BalancedStudio,
    HighJitterHardware,
    TightSyncMastering,
    Custom,
}

impl PllProfile {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LowLatencyLive => "现场低延迟",
            Self::BalancedStudio => "录音室均衡",
            Self::HighJitterHardware => "高抖动硬件滤波",
            Self::TightSyncMastering => "母带精密同步",
            Self::Custom => "自定义参数",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopGains {
    pub proportional: f64,
    pub integral: f64,
    pub natural_freq_rad_per_sec: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllConfig {
    pub profile: PllProfile,
    pub sample_rate_hz: u32,
    pub ppqn: u32,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub initial_bpm: f64,
    pub loop_bandwidth_hz: f64,
    pub damping_ratio: f64,
    pub max_drift_ppm: f64,
    pub max_bpm_slew_per_sec: f64,
    pub outlier_sigma_multiplier: f64,
    pub outlier_period_ratio: f64,
    pub max_consecutive_outliers: u32,
    pub acquire_pulse_count: u32,
    pub lock_phase_error_us: u64,
    pub relock_phase_error_us: u64,
    pub lost_clock_timeout_ms: u64,
    pub ewma_jitter_alpha: f64,
    pub history_capacity: usize,
    pub drift_filter_alpha: f64,
}

impl PllConfig {
    pub fn from_profile(profile: PllProfile) -> Self {
        match profile {
            PllProfile::LowLatencyLive => Self {
                profile,
                sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
                ppqn: DEFAULT_PPQN,
                min_bpm: 20.0,
                max_bpm: 360.0,
                initial_bpm: 120.0,
                loop_bandwidth_hz: 1.80,
                damping_ratio: 0.707,
                max_drift_ppm: 50_000.0,
                max_bpm_slew_per_sec: 120.0,
                outlier_sigma_multiplier: 4.5,
                outlier_period_ratio: 0.35,
                max_consecutive_outliers: 4,
                acquire_pulse_count: 12,
                lock_phase_error_us: 1_500,
                relock_phase_error_us: 6_000,
                lost_clock_timeout_ms: 500,
                ewma_jitter_alpha: 0.25,
                history_capacity: 64,
                drift_filter_alpha: 0.18,
            },
            PllProfile::BalancedStudio => Self {
                profile,
                sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
                ppqn: DEFAULT_PPQN,
                min_bpm: 20.0,
                max_bpm: 320.0,
                initial_bpm: 120.0,
                loop_bandwidth_hz: 0.85,
                damping_ratio: 0.90,
                max_drift_ppm: 25_000.0,
                max_bpm_slew_per_sec: 45.0,
                outlier_sigma_multiplier: 3.8,
                outlier_period_ratio: 0.28,
                max_consecutive_outliers: 5,
                acquire_pulse_count: 16,
                lock_phase_error_us: 1_000,
                relock_phase_error_us: 4_500,
                lost_clock_timeout_ms: 600,
                ewma_jitter_alpha: 0.15,
                history_capacity: 128,
                drift_filter_alpha: 0.10,
            },
            PllProfile::HighJitterHardware => Self {
                profile,
                sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
                ppqn: DEFAULT_PPQN,
                min_bpm: 20.0,
                max_bpm: 300.0,
                initial_bpm: 120.0,
                loop_bandwidth_hz: 0.42,
                damping_ratio: 1.15,
                max_drift_ppm: 15_000.0,
                max_bpm_slew_per_sec: 18.0,
                outlier_sigma_multiplier: 3.2,
                outlier_period_ratio: 0.22,
                max_consecutive_outliers: 6,
                acquire_pulse_count: 24,
                lock_phase_error_us: 2_500,
                relock_phase_error_us: 9_000,
                lost_clock_timeout_ms: 800,
                ewma_jitter_alpha: 0.08,
                history_capacity: 256,
                drift_filter_alpha: 0.05,
            },
            PllProfile::TightSyncMastering | PllProfile::Custom => Self {
                profile,
                sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
                ppqn: DEFAULT_PPQN,
                min_bpm: 20.0,
                max_bpm: 300.0,
                initial_bpm: 120.0,
                loop_bandwidth_hz: 0.28,
                damping_ratio: 1.00,
                max_drift_ppm: 5_000.0,
                max_bpm_slew_per_sec: 8.0,
                outlier_sigma_multiplier: 3.0,
                outlier_period_ratio: 0.15,
                max_consecutive_outliers: 5,
                acquire_pulse_count: 32,
                lock_phase_error_us: 400,
                relock_phase_error_us: 2_000,
                lost_clock_timeout_ms: 500,
                ewma_jitter_alpha: 0.06,
                history_capacity: 256,
                drift_filter_alpha: 0.04,
            },
        }
    }

    pub fn validate(&self) -> Result<(), PllError> {
        if self.sample_rate_hz < MIN_ALLOWED_SAMPLE_RATE
            || self.sample_rate_hz > MAX_ALLOWED_SAMPLE_RATE
        {
            return Err(PllError::InvalidSampleRate {
                rate_hz: self.sample_rate_hz,
            });
        }
        if self.ppqn == 0 || self.ppqn > MAX_ALLOWED_PPQN {
            return Err(PllError::InvalidPpqn { ppqn: self.ppqn });
        }
        check_finite(self.min_bpm, "min_bpm")?;
        check_finite(self.max_bpm, "max_bpm")?;
        check_finite(self.initial_bpm, "initial_bpm")?;
        check_finite(self.loop_bandwidth_hz, "loop_bandwidth_hz")?;
        check_finite(self.damping_ratio, "damping_ratio")?;
        check_finite(self.max_drift_ppm, "max_drift_ppm")?;
        check_finite(self.max_bpm_slew_per_sec, "max_bpm_slew_per_sec")?;
        check_finite(self.outlier_sigma_multiplier, "outlier_sigma_multiplier")?;
        check_finite(self.outlier_period_ratio, "outlier_period_ratio")?;
        check_finite(self.ewma_jitter_alpha, "ewma_jitter_alpha")?;
        check_finite(self.drift_filter_alpha, "drift_filter_alpha")?;

        if self.min_bpm < MIN_ALLOWED_BPM
            || self.max_bpm > MAX_ALLOWED_BPM
            || self.min_bpm >= self.max_bpm
        {
            return Err(PllError::InvalidBpmRange {
                min_bpm_x100: (self.min_bpm * 100.0).round() as i64,
                max_bpm_x100: (self.max_bpm * 100.0).round() as i64,
            });
        }
        if self.initial_bpm < self.min_bpm || self.initial_bpm > self.max_bpm {
            return Err(PllError::InvalidInitialBpm {
                bpm_x100: (self.initial_bpm * 100.0).round() as i64,
            });
        }
        if self.loop_bandwidth_hz <= 0.0 || self.loop_bandwidth_hz > 20.0 {
            return Err(PllError::InvalidLoopBandwidth {
                bandwidth_hz_x1000: (self.loop_bandwidth_hz * 1000.0).round() as i64,
            });
        }
        if self.damping_ratio < 0.25 || self.damping_ratio > 4.0 {
            return Err(PllError::InvalidDampingRatio {
                damping_x1000: (self.damping_ratio * 1000.0).round() as i64,
            });
        }
        if self.max_drift_ppm < 10.0 || self.max_drift_ppm > 200_000.0 {
            return Err(PllError::InvalidDriftClamp {
                max_drift_ppm_x10: (self.max_drift_ppm * 10.0).round() as i64,
            });
        }
        if self.max_bpm_slew_per_sec <= 0.0 {
            return Err(PllError::InvalidSlewLimit {
                max_bpm_per_sec_x100: (self.max_bpm_slew_per_sec * 100.0).round() as i64,
            });
        }
        if self.outlier_sigma_multiplier < 1.5
            || self.outlier_period_ratio <= 0.01
            || self.outlier_period_ratio >= 0.95
            || self.max_consecutive_outliers == 0
        {
            return Err(PllError::InvalidOutlierGate {
                sigma_x100: (self.outlier_sigma_multiplier * 100.0).round() as i64,
                ratio_x100: (self.outlier_period_ratio * 100.0).round() as i64,
            });
        }
        if self.acquire_pulse_count < 2
            || self.lock_phase_error_us == 0
            || self.relock_phase_error_us < self.lock_phase_error_us
            || self.lost_clock_timeout_ms == 0
        {
            return Err(PllError::InvalidLockThresholds {
                acquire_pulses: self.acquire_pulse_count,
                relock_error_us: self.relock_phase_error_us,
                lost_timeout_ms: self.lost_clock_timeout_ms,
            });
        }
        if self.ewma_jitter_alpha <= 0.0 || self.ewma_jitter_alpha > 1.0 {
            return Err(PllError::NonFiniteInput {
                field: String::from("ewma_jitter_alpha 超出 (0, 1]"),
            });
        }
        if self.drift_filter_alpha <= 0.0 || self.drift_filter_alpha > 1.0 {
            return Err(PllError::NonFiniteInput {
                field: String::from("drift_filter_alpha 超出 (0, 1]"),
            });
        }
        if self.history_capacity < 4 || self.history_capacity > 4_096 {
            return Err(PllError::InvalidHistoryCapacity {
                capacity: self.history_capacity,
            });
        }
        Ok(())
    }

    pub fn compute_gains(&self, pulse_period_sec: f64) -> LoopGains {
        let dt = pulse_period_sec.max(1e-6);
        let omega_n = TWO_PI * self.loop_bandwidth_hz;
        let wn_t = (omega_n * dt).clamp(1e-6, 1.5);
        let denom = 1.0 + 2.0 * self.damping_ratio * wn_t + wn_t * wn_t;
        let kp = (2.0 * self.damping_ratio * wn_t) / denom;
        let ki = (wn_t * wn_t) / denom;
        LoopGains {
            proportional: kp.clamp(0.001, 0.85),
            integral: ki.clamp(0.000_05, 0.25),
            natural_freq_rad_per_sec: omega_n,
        }
    }
}

impl Default for PllConfig {
    fn default() -> Self {
        Self::from_profile(PllProfile::BalancedStudio)
    }
}

pub fn bpm_to_pulse_period_ns(bpm: f64, ppqn: u32) -> f64 {
    let safe_bpm = bpm.max(MIN_ALLOWED_BPM);
    let safe_ppqn = ppqn.max(1) as f64;
    NANOS_PER_MIN / (safe_bpm * safe_ppqn)
}

pub fn pulse_period_ns_to_bpm(period_ns: f64, ppqn: u32) -> f64 {
    let safe_period = period_ns.max(1.0);
    let safe_ppqn = ppqn.max(1) as f64;
    NANOS_PER_MIN / (safe_period * safe_ppqn)
}

fn check_finite(value: f64, field: &str) -> Result<(), PllError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(PllError::NonFiniteInput {
            field: String::from(field),
        })
    }
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update_bytes(hash, &normalized.to_le_bytes());
}

#[derive(Debug, Clone)]
pub struct RollingStats {
    count: u64,
    mean_ns: f64,
    m2_ns: f64,
    min_error_ns: f64,
    max_error_ns: f64,
    ewma_abs_ns: f64,
    alpha: f64,
    ring: Vec<f64>,
    cursor: usize,
    filled: bool,
}

impl RollingStats {
    pub fn new(capacity: usize, ewma_alpha: f64) -> Self {
        let cap = capacity.max(4);
        Self {
            count: 0,
            mean_ns: 0.0,
            m2_ns: 0.0,
            min_error_ns: 0.0,
            max_error_ns: 0.0,
            ewma_abs_ns: 0.0,
            alpha: ewma_alpha.clamp(0.01, 1.0),
            ring: vec![0.0; cap],
            cursor: 0,
            filled: false,
        }
    }

    pub fn reset(&mut self) {
        self.count = 0;
        self.mean_ns = 0.0;
        self.m2_ns = 0.0;
        self.min_error_ns = 0.0;
        self.max_error_ns = 0.0;
        self.ewma_abs_ns = 0.0;
        for slot in &mut self.ring {
            *slot = 0.0;
        }
        self.cursor = 0;
        self.filled = false;
    }

    pub fn push(&mut self, error_ns: f64) {
        if !error_ns.is_finite() {
            return;
        }
        self.count = self.count.saturating_add(1);
        let delta = error_ns - self.mean_ns;
        self.mean_ns += delta / (self.count as f64);
        let delta2 = error_ns - self.mean_ns;
        self.m2_ns += delta * delta2;
        if self.count == 1 {
            self.min_error_ns = error_ns;
            self.max_error_ns = error_ns;
            self.ewma_abs_ns = error_ns.abs();
        } else {
            if error_ns < self.min_error_ns {
                self.min_error_ns = error_ns;
            }
            if error_ns > self.max_error_ns {
                self.max_error_ns = error_ns;
            }
            self.ewma_abs_ns = self.alpha * error_ns.abs() + (1.0 - self.alpha) * self.ewma_abs_ns;
        }
        if !self.ring.is_empty() {
            self.ring[self.cursor] = error_ns;
            self.cursor += 1;
            if self.cursor >= self.ring.len() {
                self.cursor = 0;
                self.filled = true;
            }
        }
    }

    pub fn count(&self) -> u64 {
        self.count
    }

    pub fn mean_error_ns(&self) -> f64 {
        self.mean_ns
    }

    pub fn rms_jitter_ns(&self) -> f64 {
        let len = if self.filled {
            self.ring.len()
        } else {
            self.cursor
        };
        if len == 0 {
            return 0.0;
        }
        let mut sum_sq = 0.0;
        for &val in &self.ring[..len] {
            sum_sq += val * val;
        }
        (sum_sq / (len as f64)).sqrt()
    }

    pub fn stddev_ns(&self) -> f64 {
        if self.count < 2 {
            return 0.0;
        }
        (self.m2_ns / ((self.count - 1) as f64)).max(0.0).sqrt()
    }

    pub fn peak_to_peak_ns(&self) -> f64 {
        let len = if self.filled {
            self.ring.len()
        } else {
            self.cursor
        };
        if len == 0 {
            return 0.0;
        }
        let mut lo = self.ring[0];
        let mut hi = self.ring[0];
        for &val in &self.ring[1..len] {
            if val < lo {
                lo = val;
            }
            if val > hi {
                hi = val;
            }
        }
        (hi - lo).max(0.0)
    }

    pub fn ewma_abs_jitter_ns(&self) -> f64 {
        self.ewma_abs_ns
    }

    pub fn global_min_ns(&self) -> f64 {
        self.min_error_ns
    }

    pub fn global_max_ns(&self) -> f64 {
        self.max_error_ns
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftEstimate {
    pub raw_bpm: f64,
    pub filtered_bpm: f64,
    pub drift_ppm: f64,
    pub period_ns: f64,
    pub confidence_bp: u16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllStepOutcome {
    pub event_kind: MidiClockByte,
    pub timestamp_ns: u64,
    pub transport_state: TransportState,
    pub lock_state: LockState,
    pub pulse_index: u64,
    pub observed_dt_ns: Option<u64>,
    pub phase_error_ns: f64,
    pub outlier_rejected: bool,
    pub resync_triggered: bool,
    pub drift: DriftEstimate,
    pub rms_jitter_us: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllSnapshot {
    pub transport_state: TransportState,
    pub lock_state: LockState,
    pub total_events: u64,
    pub pulse_count: u64,
    pub accepted_pulses: u64,
    pub rejected_outliers: u64,
    pub consecutive_outliers: u32,
    pub resync_count: u64,
    pub last_timestamp_ns: Option<u64>,
    pub predicted_period_ns: f64,
    pub raw_bpm: f64,
    pub filtered_bpm: f64,
    pub reference_bpm: f64,
    pub drift_ppm: f64,
    pub integrator_error_ns: f64,
    pub mean_phase_error_us: f64,
    pub rms_jitter_us: f64,
    pub ewma_jitter_us: f64,
    pub peak_to_peak_jitter_us: f64,
    pub confidence_bp: u16,
    pub state_fingerprint: u64,
}

#[derive(Debug, Clone)]
pub struct MidiClockPllTracker {
    config: PllConfig,
    transport_state: TransportState,
    lock_state: LockState,
    total_events: u64,
    pulse_count: u64,
    accepted_pulses: u64,
    rejected_outliers: u64,
    consecutive_outliers: u32,
    resync_count: u64,
    good_lock_streak: u32,
    last_event_timestamp_ns: Option<u64>,
    last_pulse_timestamp_ns: Option<u64>,
    reference_period_ns: f64,
    predicted_period_ns: f64,
    integrator_ns: f64,
    raw_bpm: f64,
    filtered_bpm: f64,
    drift_ppm: f64,
    stats: RollingStats,
    last_phase_error_ns: f64,
    confidence_bp: u16,
    fault_reason: Option<String>,
}

impl MidiClockPllTracker {
    pub fn new(config: PllConfig) -> Result<Self, PllError> {
        config.validate()?;
        let initial_period_ns = bpm_to_pulse_period_ns(config.initial_bpm, config.ppqn);
        let stats = RollingStats::new(config.history_capacity, config.ewma_jitter_alpha);
        Ok(Self {
            config: config.clone(),
            transport_state: TransportState::Stopped,
            lock_state: LockState::Unlocked,
            total_events: 0,
            pulse_count: 0,
            accepted_pulses: 0,
            rejected_outliers: 0,
            consecutive_outliers: 0,
            resync_count: 0,
            good_lock_streak: 0,
            last_event_timestamp_ns: None,
            last_pulse_timestamp_ns: None,
            reference_period_ns: initial_period_ns,
            predicted_period_ns: initial_period_ns,
            integrator_ns: 0.0,
            raw_bpm: config.initial_bpm,
            filtered_bpm: config.initial_bpm,
            drift_ppm: 0.0,
            stats,
            last_phase_error_ns: 0.0,
            confidence_bp: 0,
            fault_reason: None,
        })
    }

    pub fn with_profile(profile: PllProfile) -> Result<Self, PllError> {
        Self::new(PllConfig::from_profile(profile))
    }

    pub fn config(&self) -> &PllConfig {
        &self.config
    }

    pub fn lock_state(&self) -> LockState {
        self.lock_state
    }

    pub fn transport_state(&self) -> TransportState {
        self.transport_state
    }

    pub fn fault_reason(&self) -> Option<&str> {
        self.fault_reason.as_deref()
    }

    pub fn reset(&mut self) {
        let initial_period_ns = bpm_to_pulse_period_ns(self.config.initial_bpm, self.config.ppqn);
        self.transport_state = TransportState::Stopped;
        self.lock_state = LockState::Unlocked;
        self.total_events = 0;
        self.pulse_count = 0;
        self.accepted_pulses = 0;
        self.rejected_outliers = 0;
        self.consecutive_outliers = 0;
        self.resync_count = 0;
        self.good_lock_streak = 0;
        self.last_event_timestamp_ns = None;
        self.last_pulse_timestamp_ns = None;
        self.reference_period_ns = initial_period_ns;
        self.predicted_period_ns = initial_period_ns;
        self.integrator_ns = 0.0;
        self.raw_bpm = self.config.initial_bpm;
        self.filtered_bpm = self.config.initial_bpm;
        self.drift_ppm = 0.0;
        self.stats.reset();
        self.last_phase_error_ns = 0.0;
        self.confidence_bp = 0;
        self.fault_reason = None;
    }

    pub fn process_event(&mut self, event: MidiClockEvent) -> Result<PllStepOutcome, PllError> {
        if let Some(prev_ns) = self.last_event_timestamp_ns {
            if event.timestamp_ns < prev_ns {
                self.lock_state = LockState::Faulted;
                self.fault_reason = Some(format!(
                    "时间戳回退：上一时刻 {} ns 大于当前时刻 {} ns",
                    prev_ns, event.timestamp_ns
                ));
                return Err(PllError::NonMonotonicTimestamp {
                    previous_ns: prev_ns,
                    current_ns: event.timestamp_ns,
                });
            }
        }
        self.last_event_timestamp_ns = Some(event.timestamp_ns);
        self.total_events = self.total_events.saturating_add(1);

        match event.kind {
            MidiClockByte::Start => {
                self.transport_state = TransportState::Running;
                self.pulse_count = 0;
                self.last_pulse_timestamp_ns = None;
                self.consecutive_outliers = 0;
                self.good_lock_streak = 0;
                if self.lock_state == LockState::Holdover || self.lock_state == LockState::Faulted {
                    self.lock_state = LockState::Acquiring;
                    self.fault_reason = None;
                }
                Ok(self.build_outcome(event, None, 0.0, false, false))
            }
            MidiClockByte::Continue => {
                if self.transport_state == TransportState::Paused {
                    self.transport_state = TransportState::Running;
                }
                self.last_pulse_timestamp_ns = None;
                self.consecutive_outliers = 0;
                if self.lock_state == LockState::Holdover {
                    self.lock_state = LockState::Acquiring;
                }
                Ok(self.build_outcome(event, None, 0.0, false, false))
            }
            MidiClockByte::Stop => {
                self.transport_state = TransportState::Paused;
                self.last_pulse_timestamp_ns = None;
                Ok(self.build_outcome(event, None, 0.0, false, false))
            }
            MidiClockByte::ActiveSensing => Ok(self.build_outcome(event, None, 0.0, false, false)),
            MidiClockByte::SystemReset => {
                self.reset();
                self.last_event_timestamp_ns = Some(event.timestamp_ns);
                self.total_events = 1;
                Ok(self.build_outcome(event, None, 0.0, false, true))
            }
            MidiClockByte::TimingClock => self.process_timing_pulse(event),
        }
    }

    fn process_timing_pulse(&mut self, event: MidiClockEvent) -> Result<PllStepOutcome, PllError> {
        self.fault_reason = None;
        self.pulse_count = self.pulse_count.saturating_add(1);

        let Some(prev_pulse_ns) = self.last_pulse_timestamp_ns else {
            self.last_pulse_timestamp_ns = Some(event.timestamp_ns);
            if self.lock_state == LockState::Unlocked || self.lock_state == LockState::Holdover {
                self.lock_state = LockState::Acquiring;
            }
            return Ok(self.build_outcome(event, None, 0.0, false, false));
        };

        let dt_ns = event.timestamp_ns.saturating_sub(prev_pulse_ns);
        self.last_pulse_timestamp_ns = Some(event.timestamp_ns);
        if dt_ns == 0 {
            self.rejected_outliers = self.rejected_outliers.saturating_add(1);
            self.consecutive_outliers = self.consecutive_outliers.saturating_add(1);
            return Ok(self.build_outcome(event, Some(0), 0.0, true, false));
        }

        let observed_dt = dt_ns as f64;
        let min_period = bpm_to_pulse_period_ns(self.config.max_bpm, self.config.ppqn);
        let max_period = bpm_to_pulse_period_ns(self.config.min_bpm, self.config.ppqn);
        if observed_dt < min_period * 0.5 || observed_dt > max_period * 2.0 {
            self.rejected_outliers = self.rejected_outliers.saturating_add(1);
            self.consecutive_outliers = self.consecutive_outliers.saturating_add(1);
            let error_ns = observed_dt - self.predicted_period_ns;
            let resync = self.maybe_trigger_resync(observed_dt, min_period, max_period);
            return Ok(self.build_outcome(event, Some(dt_ns), error_ns, true, resync));
        }

        let raw_bpm = pulse_period_ns_to_bpm(observed_dt, self.config.ppqn)
            .clamp(self.config.min_bpm, self.config.max_bpm);
        self.raw_bpm = raw_bpm;

        let phase_error_ns = observed_dt - self.predicted_period_ns;
        self.last_phase_error_ns = phase_error_ns;

        let should_gate = self.accepted_pulses >= (self.config.acquire_pulse_count as u64)
            && self.is_outlier(phase_error_ns);

        if should_gate {
            self.rejected_outliers = self.rejected_outliers.saturating_add(1);
            self.consecutive_outliers = self.consecutive_outliers.saturating_add(1);
            self.good_lock_streak = 0;
            let resync = self.maybe_trigger_resync(observed_dt, min_period, max_period);
            if !resync && self.lock_state == LockState::Locked {
                let relock_ns = (self.config.relock_phase_error_us as f64) * NANOS_PER_US;
                if phase_error_ns.abs() > relock_ns {
                    self.lock_state = LockState::Acquiring;
                }
            }
            self.recompute_confidence();
            return Ok(self.build_outcome(event, Some(dt_ns), phase_error_ns, true, resync));
        }

        self.consecutive_outliers = 0;
        self.accepted_pulses = self.accepted_pulses.saturating_add(1);
        self.stats.push(phase_error_ns);

        let dt_sec = observed_dt / NANOS_PER_SEC;
        let gains = self.config.compute_gains(dt_sec);

        let max_drift_ns = self.reference_period_ns * (self.config.max_drift_ppm / 1_000_000.0);
        let updated_integrator = (self.integrator_ns + gains.integral * phase_error_ns)
            .clamp(-max_drift_ns, max_drift_ns);
        self.integrator_ns = updated_integrator;

        let candidate_period = (self.predicted_period_ns
            + gains.proportional * phase_error_ns
            + self.integrator_ns * 0.25)
            .clamp(min_period, max_period);

        let prev_bpm = self.filtered_bpm;
        let candidate_bpm = pulse_period_ns_to_bpm(candidate_period, self.config.ppqn)
            .clamp(self.config.min_bpm, self.config.max_bpm);
        let max_delta_bpm = self.config.max_bpm_slew_per_sec * dt_sec;
        let limited_bpm = if self.accepted_pulses <= 4 {
            candidate_bpm
        } else {
            candidate_bpm.clamp(prev_bpm - max_delta_bpm, prev_bpm + max_delta_bpm)
        };

        self.filtered_bpm = limited_bpm;
        self.predicted_period_ns = bpm_to_pulse_period_ns(limited_bpm, self.config.ppqn);

        let instant_drift_ppm = ((self.predicted_period_ns - self.reference_period_ns)
            / self.reference_period_ns.max(1.0))
            * 1_000_000.0;
        let clamped_drift =
            instant_drift_ppm.clamp(-self.config.max_drift_ppm, self.config.max_drift_ppm);
        self.drift_ppm = self.config.drift_filter_alpha * clamped_drift
            + (1.0 - self.config.drift_filter_alpha) * self.drift_ppm;

        self.update_lock_state(phase_error_ns);
        self.recompute_confidence();

        Ok(self.build_outcome(event, Some(dt_ns), phase_error_ns, false, false))
    }

    fn is_outlier(&self, phase_error_ns: f64) -> bool {
        let abs_err = phase_error_ns.abs();
        let ratio_limit = self.predicted_period_ns * self.config.outlier_period_ratio;
        let stddev = self.stats.stddev_ns();
        let sigma_limit = if stddev > 50_000.0 {
            stddev * self.config.outlier_sigma_multiplier
        } else {
            ratio_limit
        };
        let threshold = ratio_limit.min(sigma_limit.max(250_000.0));
        abs_err > threshold
    }

    fn maybe_trigger_resync(&mut self, observed_dt: f64, min_period: f64, max_period: f64) -> bool {
        if self.consecutive_outliers < self.config.max_consecutive_outliers {
            return false;
        }
        let clamped = observed_dt.clamp(min_period, max_period);
        self.predicted_period_ns = clamped;
        self.reference_period_ns = clamped;
        self.filtered_bpm = pulse_period_ns_to_bpm(clamped, self.config.ppqn)
            .clamp(self.config.min_bpm, self.config.max_bpm);
        self.raw_bpm = self.filtered_bpm;
        self.integrator_ns = 0.0;
        self.drift_ppm = 0.0;
        self.consecutive_outliers = 0;
        self.good_lock_streak = 0;
        self.stats.reset();
        self.lock_state = LockState::Acquiring;
        self.resync_count = self.resync_count.saturating_add(1);
        true
    }

    fn update_lock_state(&mut self, phase_error_ns: f64) {
        let abs_err = phase_error_ns.abs();
        let lock_limit = (self.config.lock_phase_error_us as f64) * NANOS_PER_US;
        let relock_limit = (self.config.relock_phase_error_us as f64) * NANOS_PER_US;

        if abs_err <= lock_limit {
            self.good_lock_streak = self.good_lock_streak.saturating_add(1);
        } else if abs_err > relock_limit {
            self.good_lock_streak = 0;
        } else if self.good_lock_streak > 0 {
            self.good_lock_streak -= 1;
        }

        match self.lock_state {
            LockState::Unlocked | LockState::Holdover | LockState::Faulted => {
                self.lock_state = LockState::Acquiring;
            }
            LockState::Acquiring => {
                if self.accepted_pulses >= (self.config.acquire_pulse_count as u64)
                    && self.good_lock_streak >= (self.config.acquire_pulse_count / 2).max(3)
                {
                    self.lock_state = LockState::Locked;
                }
            }
            LockState::Locked => {
                if abs_err > relock_limit {
                    self.lock_state = LockState::Acquiring;
                }
            }
        }
    }

    fn recompute_confidence(&mut self) {
        if self.accepted_pulses == 0 {
            self.confidence_bp = 0;
            return;
        }
        let progress =
            (self.accepted_pulses as f64) / (self.config.acquire_pulse_count.max(1) as f64);
        let progress_factor = progress.clamp(0.0, 1.0);
        let rms_us = self.stats.rms_jitter_ns() / NANOS_PER_US;
        let ref_us = (self.config.lock_phase_error_us.max(200) as f64) * 2.0;
        let jitter_penalty = (rms_us / ref_us).clamp(0.0, 1.0);
        let outlier_penalty = ((self.consecutive_outliers as f64) * 0.15).clamp(0.0, 0.75);
        let raw_score =
            (progress_factor * (1.0 - 0.65 * jitter_penalty) - outlier_penalty).clamp(0.0, 1.0);
        self.confidence_bp = (raw_score * 10_000.0).round() as u16;
    }

    pub fn tick_watchdog(&mut self, now_ns: u64) -> Result<LockState, PllError> {
        if let Some(last_ev) = self.last_event_timestamp_ns {
            if now_ns < last_ev {
                return Err(PllError::NonMonotonicTimestamp {
                    previous_ns: last_ev,
                    current_ns: now_ns,
                });
            }
        }
        if let Some(last_pulse) = self.last_pulse_timestamp_ns {
            let elapsed_ms = (now_ns.saturating_sub(last_pulse) as f64) / NANOS_PER_MS;
            if elapsed_ms > (self.config.lost_clock_timeout_ms as f64)
                && (self.lock_state == LockState::Locked || self.lock_state == LockState::Acquiring)
            {
                self.lock_state = LockState::Holdover;
                self.good_lock_streak = 0;
                self.confidence_bp = self.confidence_bp.saturating_div(2);
            }
        }
        Ok(self.lock_state)
    }

    pub fn predict_next_pulse_ns(&self) -> Option<u64> {
        let last = self.last_pulse_timestamp_ns?;
        let step = self.predicted_period_ns.round().max(1.0) as u64;
        Some(last.saturating_add(step))
    }

    pub fn predict_pulse_at_offset(&self, offset_pulses: u64) -> Option<u64> {
        let last = self.last_pulse_timestamp_ns?;
        let delta = (self.predicted_period_ns * (offset_pulses as f64))
            .round()
            .max(0.0) as u64;
        Some(last.saturating_add(delta))
    }

    pub fn sample_position_for_pulse(&self, pulse_index: u64) -> f64 {
        let samples_per_pulse =
            ((self.config.sample_rate_hz as f64) * self.predicted_period_ns) / NANOS_PER_SEC;
        (pulse_index as f64) * samples_per_pulse
    }

    pub fn set_reference_bpm(&mut self, bpm: f64) -> Result<(), PllError> {
        check_finite(bpm, "reference_bpm")?;
        if bpm < self.config.min_bpm || bpm > self.config.max_bpm {
            return Err(PllError::InvalidInitialBpm {
                bpm_x100: (bpm * 100.0).round() as i64,
            });
        }
        self.reference_period_ns = bpm_to_pulse_period_ns(bpm, self.config.ppqn);
        Ok(())
    }

    pub fn drift_estimate(&self) -> DriftEstimate {
        DriftEstimate {
            raw_bpm: self.raw_bpm,
            filtered_bpm: self.filtered_bpm,
            drift_ppm: self.drift_ppm,
            period_ns: self.predicted_period_ns,
            confidence_bp: self.confidence_bp,
        }
    }

    pub fn snapshot(&self) -> PllSnapshot {
        PllSnapshot {
            transport_state: self.transport_state,
            lock_state: self.lock_state,
            total_events: self.total_events,
            pulse_count: self.pulse_count,
            accepted_pulses: self.accepted_pulses,
            rejected_outliers: self.rejected_outliers,
            consecutive_outliers: self.consecutive_outliers,
            resync_count: self.resync_count,
            last_timestamp_ns: self.last_event_timestamp_ns,
            predicted_period_ns: self.predicted_period_ns,
            raw_bpm: self.raw_bpm,
            filtered_bpm: self.filtered_bpm,
            reference_bpm: pulse_period_ns_to_bpm(self.reference_period_ns, self.config.ppqn),
            drift_ppm: self.drift_ppm,
            integrator_error_ns: self.integrator_ns,
            mean_phase_error_us: self.stats.mean_error_ns() / NANOS_PER_US,
            rms_jitter_us: self.stats.rms_jitter_ns() / NANOS_PER_US,
            ewma_jitter_us: self.stats.ewma_abs_jitter_ns() / NANOS_PER_US,
            peak_to_peak_jitter_us: self.stats.peak_to_peak_ns() / NANOS_PER_US,
            confidence_bp: self.confidence_bp,
            state_fingerprint: self.state_fingerprint(),
        }
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fnv1a_update_bytes(
            &mut hash,
            &[self.transport_state as u8, self.lock_state as u8],
        );
        fnv1a_update_bytes(&mut hash, &self.config.sample_rate_hz.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &self.config.ppqn.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &self.pulse_count.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &self.accepted_pulses.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &self.rejected_outliers.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &self.resync_count.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &self.confidence_bp.to_le_bytes());
        fnv1a_update_f64(&mut hash, self.filtered_bpm);
        fnv1a_update_f64(&mut hash, self.drift_ppm);
        fnv1a_update_f64(&mut hash, self.predicted_period_ns);
        hash
    }

    fn build_outcome(
        &self,
        event: MidiClockEvent,
        observed_dt_ns: Option<u64>,
        phase_error_ns: f64,
        outlier_rejected: bool,
        resync_triggered: bool,
    ) -> PllStepOutcome {
        PllStepOutcome {
            event_kind: event.kind,
            timestamp_ns: event.timestamp_ns,
            transport_state: self.transport_state,
            lock_state: self.lock_state,
            pulse_index: self.pulse_count,
            observed_dt_ns,
            phase_error_ns,
            outlier_rejected,
            resync_triggered,
            drift: self.drift_estimate(),
            rms_jitter_us: self.stats.rms_jitter_ns() / NANOS_PER_US,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncArbitrationPolicy {
    HighestPriority,
    LowestJitter,
    MostStableLock,
    ManualPinned,
}

impl SyncArbitrationPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HighestPriority => "最高优先级",
            Self::LowestJitter => "最低抖动",
            Self::MostStableLock => "最稳锁定",
            Self::ManualPinned => "手动锁定端口",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceHealth {
    pub source_id: String,
    pub priority: u32,
    pub lock_state: LockState,
    pub filtered_bpm: f64,
    pub drift_ppm: f64,
    pub rms_jitter_us: f64,
    pub confidence_bp: u16,
    pub rejected_outliers: u64,
    pub eligible: bool,
}

#[derive(Debug, Clone)]
struct ClockSourceEntry {
    priority: u32,
    enabled: bool,
    tracker: MidiClockPllTracker,
}

#[derive(Debug, Clone)]
pub struct ClockSourceHub {
    policy: SyncArbitrationPolicy,
    max_allowed_rms_jitter_us: f64,
    sources: BTreeMap<String, ClockSourceEntry>,
    active_source_id: Option<String>,
    pinned_source_id: Option<String>,
    muted_sources: BTreeSet<String>,
    failover_count: u64,
}

impl ClockSourceHub {
    pub fn new(
        policy: SyncArbitrationPolicy,
        max_allowed_rms_jitter_us: f64,
    ) -> Result<Self, PllError> {
        check_finite(max_allowed_rms_jitter_us, "max_allowed_rms_jitter_us")?;
        if max_allowed_rms_jitter_us <= 0.0 {
            return Err(PllError::InvalidJitterLimit {
                max_rms_us_x10: (max_allowed_rms_jitter_us * 10.0).round() as i64,
            });
        }
        Ok(Self {
            policy,
            max_allowed_rms_jitter_us,
            sources: BTreeMap::new(),
            active_source_id: None,
            pinned_source_id: None,
            muted_sources: BTreeSet::new(),
            failover_count: 0,
        })
    }

    pub fn register_source(
        &mut self,
        source_id: &str,
        priority: u32,
        config: PllConfig,
    ) -> Result<(), PllError> {
        validate_source_id(source_id)?;
        if self.sources.contains_key(source_id) {
            return Err(PllError::DuplicateSourceId {
                source_id: String::from(source_id),
            });
        }
        let tracker = MidiClockPllTracker::new(config)?;
        self.sources.insert(
            String::from(source_id),
            ClockSourceEntry {
                priority,
                enabled: true,
                tracker,
            },
        );
        if self.active_source_id.is_none() {
            self.active_source_id = Some(String::from(source_id));
        }
        Ok(())
    }

    pub fn set_source_muted(&mut self, source_id: &str, muted: bool) -> Result<(), PllError> {
        if !self.sources.contains_key(source_id) {
            return Err(PllError::UnknownSourceId {
                source_id: String::from(source_id),
            });
        }
        if muted {
            self.muted_sources.insert(String::from(source_id));
        } else {
            self.muted_sources.remove(source_id);
        }
        Ok(())
    }

    pub fn pin_source(&mut self, source_id: Option<&str>) -> Result<(), PllError> {
        match source_id {
            Some(id) => {
                if !self.sources.contains_key(id) {
                    return Err(PllError::UnknownSourceId {
                        source_id: String::from(id),
                    });
                }
                self.pinned_source_id = Some(String::from(id));
                self.policy = SyncArbitrationPolicy::ManualPinned;
                Ok(())
            }
            None => {
                self.pinned_source_id = None;
                Ok(())
            }
        }
    }

    pub fn set_policy(&mut self, policy: SyncArbitrationPolicy) {
        self.policy = policy;
    }

    pub fn ingest_event(
        &mut self,
        source_id: &str,
        event: MidiClockEvent,
    ) -> Result<PllStepOutcome, PllError> {
        let entry = self
            .sources
            .get_mut(source_id)
            .ok_or_else(|| PllError::UnknownSourceId {
                source_id: String::from(source_id),
            })?;
        entry.tracker.process_event(event)
    }

    pub fn tick_all_watchdogs(&mut self, now_ns: u64) -> Result<(), PllError> {
        for entry in self.sources.values_mut() {
            let _ = entry.tracker.tick_watchdog(now_ns)?;
        }
        Ok(())
    }

    pub fn arbitrate(&mut self) -> Result<String, PllError> {
        if self.sources.is_empty() {
            return Err(PllError::NoClockSources);
        }

        if self.policy == SyncArbitrationPolicy::ManualPinned {
            if let Some(pinned) = self.pinned_source_id.clone() {
                if self.sources.contains_key(&pinned) && !self.muted_sources.contains(&pinned) {
                    self.record_active_switch(pinned.clone());
                    return Ok(pinned);
                }
            }
        }

        let health_list = self.collect_health();
        let mut best: Option<&SourceHealth> = None;

        for item in &health_list {
            let replace = match best {
                None => true,
                Some(current) => self.is_candidate_better(item, current),
            };
            if replace {
                best = Some(item);
            }
        }

        let selected = match best {
            Some(item) => item.source_id.clone(),
            None => {
                let first_id = match self.sources.keys().next() {
                    Some(k) => k.clone(),
                    None => return Err(PllError::NoClockSources),
                };
                first_id
            }
        };

        self.record_active_switch(selected.clone());
        Ok(selected)
    }

    fn record_active_switch(&mut self, next_id: String) {
        if let Some(ref current) = self.active_source_id {
            if current != &next_id {
                self.failover_count = self.failover_count.saturating_add(1);
            }
        }
        self.active_source_id = Some(next_id);
    }

    fn is_candidate_better(&self, candidate: &SourceHealth, current: &SourceHealth) -> bool {
        if candidate.eligible != current.eligible {
            return candidate.eligible;
        }
        match self.policy {
            SyncArbitrationPolicy::HighestPriority | SyncArbitrationPolicy::ManualPinned => {
                if candidate.priority != current.priority {
                    candidate.priority > current.priority
                } else if candidate.lock_state.stability_rank()
                    != current.lock_state.stability_rank()
                {
                    candidate.lock_state.stability_rank() > current.lock_state.stability_rank()
                } else {
                    candidate.rms_jitter_us < current.rms_jitter_us
                }
            }
            SyncArbitrationPolicy::LowestJitter => {
                if candidate.lock_state.stability_rank() >= 3
                    && current.lock_state.stability_rank() < 3
                {
                    true
                } else if current.lock_state.stability_rank() >= 3
                    && candidate.lock_state.stability_rank() < 3
                {
                    false
                } else {
                    candidate.rms_jitter_us < current.rms_jitter_us
                }
            }
            SyncArbitrationPolicy::MostStableLock => {
                if candidate.lock_state.stability_rank() != current.lock_state.stability_rank() {
                    candidate.lock_state.stability_rank() > current.lock_state.stability_rank()
                } else if candidate.confidence_bp != current.confidence_bp {
                    candidate.confidence_bp > current.confidence_bp
                } else {
                    candidate.rms_jitter_us < current.rms_jitter_us
                }
            }
        }
    }

    pub fn collect_health(&self) -> Vec<SourceHealth> {
        let mut out = Vec::with_capacity(self.sources.len());
        for (source_id, entry) in &self.sources {
            let snap = entry.tracker.snapshot();
            let muted = self.muted_sources.contains(source_id);
            let eligible = entry.enabled
                && !muted
                && snap.lock_state != LockState::Faulted
                && snap.lock_state != LockState::Holdover
                && snap.rms_jitter_us <= self.max_allowed_rms_jitter_us;
            out.push(SourceHealth {
                source_id: source_id.clone(),
                priority: entry.priority,
                lock_state: snap.lock_state,
                filtered_bpm: snap.filtered_bpm,
                drift_ppm: snap.drift_ppm,
                rms_jitter_us: snap.rms_jitter_us,
                confidence_bp: snap.confidence_bp,
                rejected_outliers: snap.rejected_outliers,
                eligible,
            });
        }
        out
    }

    pub fn active_source_id(&self) -> Option<&str> {
        self.active_source_id.as_deref()
    }

    pub fn failover_count(&self) -> u64 {
        self.failover_count
    }

    pub fn source_snapshot(&self, source_id: &str) -> Result<PllSnapshot, PllError> {
        let entry = self
            .sources
            .get(source_id)
            .ok_or_else(|| PllError::UnknownSourceId {
                source_id: String::from(source_id),
            })?;
        Ok(entry.tracker.snapshot())
    }

    pub fn format_diagnostic_report(&self) -> String {
        let mut lines = Vec::new();
        let active = match self.active_source_id.as_deref() {
            Some(id) => id,
            None => "无",
        };
        lines.push(format!(
            "时钟中枢诊断报告 | 策略：{} | 当前主源：{} | 切换次数：{} | 抖动上限：{:.1} us",
            self.policy.label_zh(),
            active,
            self.failover_count,
            self.max_allowed_rms_jitter_us
        ));
        for health in self.collect_health() {
            lines.push(format!(
                "- {} [优先级={}] 状态={} 可用={} BPM={:.3} 漂移={:.1}ppm 抖动RMS={:.1}us 置信度={}bp 拦截离群={}",
                health.source_id,
                health.priority,
                health.lock_state.label_zh(),
                if health.eligible { "是" } else { "否" },
                health.filtered_bpm,
                health.drift_ppm,
                health.rms_jitter_us,
                health.confidence_bp,
                health.rejected_outliers
            ));
        }
        lines.join("\n")
    }
}

fn validate_source_id(source_id: &str) -> Result<(), PllError> {
    let trimmed = source_id.trim();
    if trimmed.is_empty() {
        return Err(PllError::InvalidSourceId {
            reason: String::from("标识不能为空"),
        });
    }
    if trimmed.len() > 64 {
        return Err(PllError::InvalidSourceId {
            reason: String::from("标识长度不能超过 64 字节"),
        });
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(PllError::InvalidSourceId {
            reason: String::from("标识不能包含控制字符"),
        });
    }
    Ok(())
}

pub fn build_synthetic_clock_stream(
    start_ns: u64,
    bpm: f64,
    ppqn: u32,
    pulse_count: usize,
    jitter_amplitude_us: f64,
    drift_ppm: f64,
) -> Vec<MidiClockEvent> {
    let base_period = bpm_to_pulse_period_ns(bpm, ppqn);
    let drifted_period = base_period * (1.0 + drift_ppm / 1_000_000.0);
    let mut events = Vec::with_capacity(pulse_count + 1);
    events.push(MidiClockEvent::new(MidiClockByte::Start, start_ns, 0));
    let mut ideal_ns = start_ns as f64;
    let mut last_ts = start_ns;
    for i in 0..pulse_count {
        if i > 0 {
            ideal_ns += drifted_period;
        }
        let phase = (i as f64) * 0.73;
        let jitter_ns = phase.sin() * jitter_amplitude_us * NANOS_PER_US;
        let ts = (ideal_ns + jitter_ns).round().max(last_ts as f64) as u64;
        last_ts = ts;
        events.push(MidiClockEvent::new(
            MidiClockByte::TimingClock,
            ts,
            (i as u64) + 1,
        ));
    }
    events
}

#[cfg(test)]
mod tests;
