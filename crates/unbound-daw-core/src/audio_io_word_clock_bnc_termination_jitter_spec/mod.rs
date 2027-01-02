use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const SPEED_OF_LIGHT_M_PER_S: f64 = 299_792_458.0;
const DEFAULT_COAX_IMPEDANCE_OHM: f64 = 75.0;
const DEFAULT_HIGH_Z_OHM: f64 = 10_000.0;
const DEFAULT_NOMINAL_DUTY_PCT: f64 = 50.0;
const DEFAULT_DUTY_TOLERANCE_PCT: f64 = 10.0;
const DEFAULT_MIN_VPP_TERMINATED: f64 = 2.0;
const DEFAULT_MAX_VPP_TERMINATED: f64 = 5.5;
const DEFAULT_MAX_OVERSHOOT_PCT: f64 = 15.0;
const DEFAULT_REFERENCE_AUDIO_HZ: f64 = 20_000.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const MAX_CHAIN_NODES: usize = 32;
const MAX_HISTORY_ENTRIES: usize = 256;
const MIN_POSITIVE_IMPEDANCE_OHM: f64 = 1.0;
const MAX_REASONABLE_IMPEDANCE_OHM: f64 = 1_000_000.0;

#[derive(Debug, Clone, PartialEq)]
pub enum WordClockError {
    InvalidSampleRate(String),
    InvalidImpedance(String),
    InvalidCableParameters(String),
    InvalidSignalLevel(String),
    InvalidDutyCycle(String),
    InvalidRiseTime(String),
    InvalidJitterValue(String),
    InvalidPllConfig(String),
    InvalidNodeId(String),
    DuplicateNodeId(String),
    UnknownNodeId(String),
    EmptyTopology(String),
    ChainLimitExceeded(String),
    CycleDetected(String),
    InvalidStateTransition(String),
}

impl fmt::Display for WordClockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(msg)
            | Self::InvalidImpedance(msg)
            | Self::InvalidCableParameters(msg)
            | Self::InvalidSignalLevel(msg)
            | Self::InvalidDutyCycle(msg)
            | Self::InvalidRiseTime(msg)
            | Self::InvalidJitterValue(msg)
            | Self::InvalidPllConfig(msg)
            | Self::InvalidNodeId(msg)
            | Self::DuplicateNodeId(msg)
            | Self::UnknownNodeId(msg)
            | Self::EmptyTopology(msg)
            | Self::ChainLimitExceeded(msg)
            | Self::CycleDetected(msg)
            | Self::InvalidStateTransition(msg) => write!(f, "{msg}"),
        }
    }
}

impl Error for WordClockError {}

fn ensure_finite_positive(value: f64, label: &str) -> Result<f64, String> {
    if !value.is_finite() || value <= 0.0 {
        return Err(format!("{label}必须为大于零的有限数值，当前为 {value}"));
    }
    Ok(value)
}

fn ensure_finite_non_negative(value: f64, label: &str) -> Result<f64, String> {
    if !value.is_finite() || value < 0.0 {
        return Err(format!("{label}必须为非负有限数值，当前为 {value}"));
    }
    Ok(value)
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WordClockRate {
    Hz44100,
    Hz48000,
    Hz88200,
    Hz96000,
    Hz176400,
    Hz192000,
    Hz352800,
    Hz384000,
    Custom(u32),
}

impl WordClockRate {
    pub fn hz(self) -> Result<u32, WordClockError> {
        let rate = match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz88200 => 88_200,
            Self::Hz96000 => 96_000,
            Self::Hz176400 => 176_400,
            Self::Hz192000 => 192_000,
            Self::Hz352800 => 352_800,
            Self::Hz384000 => 384_000,
            Self::Custom(v) => v,
        };
        if !(8_000..=768_000).contains(&rate) {
            return Err(WordClockError::InvalidSampleRate(format!(
                "采样率超出允许范围（8000 到 768000 Hz），当前为 {rate} Hz"
            )));
        }
        Ok(rate)
    }

    pub fn is_44k1_family(self) -> bool {
        match self.hz() {
            Ok(rate) => rate.is_multiple_of(44_100),
            Err(_) => false,
        }
    }

    pub fn is_48k_family(self) -> bool {
        match self.hz() {
            Ok(rate) => rate.is_multiple_of(48_000),
            Err(_) => false,
        }
    }

    pub fn label_zh(self) -> String {
        match self {
            Self::Hz44100 => String::from("44.1 kHz"),
            Self::Hz48000 => String::from("48 kHz"),
            Self::Hz88200 => String::from("88.2 kHz"),
            Self::Hz96000 => String::from("96 kHz"),
            Self::Hz176400 => String::from("176.4 kHz"),
            Self::Hz192000 => String::from("192 kHz"),
            Self::Hz352800 => String::from("352.8 kHz"),
            Self::Hz384000 => String::from("384 kHz"),
            Self::Custom(v) => format!("{v} Hz"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockMultiplier {
    Single1x,
    DualWire2x,
    QuadWire4x,
    SuperClock256x,
    SuperClock512x,
}

impl ClockMultiplier {
    pub fn factor(self) -> u32 {
        match self {
            Self::Single1x => 1,
            Self::DualWire2x => 2,
            Self::QuadWire4x => 4,
            Self::SuperClock256x => 256,
            Self::SuperClock512x => 512,
        }
    }

    pub fn carrier_frequency_hz(
        self,
        base_rate: WordClockRate,
        pull_ppm: i32,
    ) -> Result<f64, WordClockError> {
        if !(-50_000..=50_000).contains(&pull_ppm) {
            return Err(WordClockError::InvalidSampleRate(format!(
                "拉偏量超出允许范围（-50000 到 50000 ppm），当前为 {pull_ppm} ppm"
            )));
        }
        let base = f64::from(base_rate.hz()?);
        let mult = f64::from(self.factor());
        let scale = 1.0 + f64::from(pull_ppm) / 1_000_000.0;
        let freq = base * mult * scale;
        if !freq.is_finite() || freq <= 0.0 {
            return Err(WordClockError::InvalidSampleRate(String::from(
                "计算得到的字时钟载波频率无效",
            )));
        }
        Ok(freq)
    }

    pub fn period_ps(self, base_rate: WordClockRate, pull_ppm: i32) -> Result<f64, WordClockError> {
        let freq = self.carrier_frequency_hz(base_rate, pull_ppm)?;
        Ok(1_000_000_000_000.0 / freq)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PullMode {
    Nominal,
    PullUp01Pct,
    PullDown01Pct,
    PullUp41667Pct,
    PullDown4Pct,
    CustomPpm(i32),
}

impl PullMode {
    pub fn ppm(self) -> Result<i32, WordClockError> {
        let value = match self {
            Self::Nominal => 0,
            Self::PullUp01Pct => 1_000,
            Self::PullDown01Pct => -1_000,
            Self::PullUp41667Pct => 41_667,
            Self::PullDown4Pct => -40_000,
            Self::CustomPpm(p) => p,
        };
        if !(-50_000..=50_000).contains(&value) {
            return Err(WordClockError::InvalidSampleRate(format!(
                "自定义时钟拉偏值越界，当前为 {value} ppm"
            )));
        }
        Ok(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TerminationMode {
    Terminated75Ohm,
    HighZPassThrough,
    Terminated50OhmMismatch,
    DoubleTerminated37Point5Ohm,
    OpenUnterminated,
    CustomOhm(f64),
}

impl TerminationMode {
    pub fn effective_impedance_ohm(self) -> Result<f64, WordClockError> {
        let ohm = match self {
            Self::Terminated75Ohm => 75.0,
            Self::HighZPassThrough => DEFAULT_HIGH_Z_OHM,
            Self::Terminated50OhmMismatch => 50.0,
            Self::DoubleTerminated37Point5Ohm => 37.5,
            Self::OpenUnterminated => 1_000_000.0,
            Self::CustomOhm(v) => {
                if !v.is_finite()
                    || !(MIN_POSITIVE_IMPEDANCE_OHM..=MAX_REASONABLE_IMPEDANCE_OHM).contains(&v)
                {
                    return Err(WordClockError::InvalidImpedance(format!(
                        "端接阻抗必须位于 1 到 1000000 欧姆之间，当前为 {v} 欧姆"
                    )));
                }
                v
            }
        };
        Ok(ohm)
    }

    pub fn is_nominal_75_ohm(self) -> bool {
        match self.effective_impedance_ohm() {
            Ok(ohm) => (ohm - DEFAULT_COAX_IMPEDANCE_OHM).abs() <= 2.5,
            Err(_) => false,
        }
    }

    pub fn is_high_z(self) -> bool {
        match self.effective_impedance_ohm() {
            Ok(ohm) => ohm >= 2_000.0,
            Err(_) => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImpedanceMatchMetrics {
    pub source_z0_ohm: f64,
    pub load_zl_ohm: f64,
    pub reflection_coeff: f64,
    pub reflection_magnitude: f64,
    pub vswr: f64,
    pub return_loss_db: f64,
    pub matched_within_tolerance: bool,
}

pub fn evaluate_impedance_match(
    source_z0_ohm: f64,
    load_zl_ohm: f64,
    tolerance_pct: f64,
) -> Result<ImpedanceMatchMetrics, WordClockError> {
    let z0 = ensure_finite_positive(source_z0_ohm, "特性阻抗")
        .map_err(WordClockError::InvalidImpedance)?;
    let zl = ensure_finite_positive(load_zl_ohm, "负载端接阻抗")
        .map_err(WordClockError::InvalidImpedance)?;
    let tol = ensure_finite_non_negative(tolerance_pct, "阻抗容差百分比")
        .map_err(WordClockError::InvalidImpedance)?;
    if tol > 50.0 {
        return Err(WordClockError::InvalidImpedance(format!(
            "阻抗容差百分比不得超过 50%，当前为 {tol}%"
        )));
    }

    let gamma = (zl - z0) / (zl + z0);
    let mag = gamma.abs();
    let vswr = if mag >= 0.999_999 {
        f64::INFINITY
    } else {
        (1.0 + mag) / (1.0 - mag)
    };
    let return_loss_db = if mag <= 1e-12 {
        240.0
    } else {
        -20.0 * mag.log10()
    };
    let rel_err_pct = ((zl - z0).abs() / z0) * 100.0;
    let matched_within_tolerance = rel_err_pct <= tol;

    Ok(ImpedanceMatchMetrics {
        source_z0_ohm: z0,
        load_zl_ohm: zl,
        reflection_coeff: gamma,
        reflection_magnitude: mag,
        vswr,
        return_loss_db,
        matched_within_tolerance,
    })
}

pub fn parallel_impedance_ohm(loads_ohm: &[f64]) -> Result<f64, WordClockError> {
    if loads_ohm.is_empty() {
        return Err(WordClockError::InvalidImpedance(String::from(
            "并联阻抗列表不能为空",
        )));
    }
    let mut admittance = 0.0;
    for &r in loads_ohm {
        let valid =
            ensure_finite_positive(r, "单节点阻抗").map_err(WordClockError::InvalidImpedance)?;
        admittance += 1.0 / valid;
    }
    if admittance <= 0.0 || !admittance.is_finite() {
        return Err(WordClockError::InvalidImpedance(String::from(
            "并联导纳计算结果无效",
        )));
    }
    Ok(1.0 / admittance)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoaxCableSpec {
    pub characteristic_impedance_ohm: f64,
    pub velocity_factor: f64,
    pub length_m: f64,
    pub capacitance_pf_per_m: f64,
    pub attenuation_db_per_100m: f64,
}

impl CoaxCableSpec {
    pub fn belden_1694a(length_m: f64) -> Result<Self, WordClockError> {
        let len = ensure_finite_non_negative(length_m, "同轴线缆长度")
            .map_err(WordClockError::InvalidCableParameters)?;
        Ok(Self {
            characteristic_impedance_ohm: 75.0,
            velocity_factor: 0.82,
            length_m: len,
            capacitance_pf_per_m: 53.0,
            attenuation_db_per_100m: 0.9,
        })
    }

    pub fn rg59_u(length_m: f64) -> Result<Self, WordClockError> {
        let len = ensure_finite_non_negative(length_m, "同轴线缆长度")
            .map_err(WordClockError::InvalidCableParameters)?;
        Ok(Self {
            characteristic_impedance_ohm: 75.0,
            velocity_factor: 0.66,
            length_m: len,
            capacitance_pf_per_m: 67.3,
            attenuation_db_per_100m: 2.0,
        })
    }

    pub fn validate(&self) -> Result<(), WordClockError> {
        ensure_finite_positive(self.characteristic_impedance_ohm, "同轴特性阻抗")
            .map_err(WordClockError::InvalidCableParameters)?;
        if !self.velocity_factor.is_finite()
            || self.velocity_factor <= 0.1
            || self.velocity_factor > 1.0
        {
            return Err(WordClockError::InvalidCableParameters(format!(
                "电缆速率因子必须位于 0.1 到 1.0 之间，当前为 {}",
                self.velocity_factor
            )));
        }
        ensure_finite_non_negative(self.length_m, "电缆长度")
            .map_err(WordClockError::InvalidCableParameters)?;
        ensure_finite_non_negative(self.capacitance_pf_per_m, "单位长度电容")
            .map_err(WordClockError::InvalidCableParameters)?;
        ensure_finite_non_negative(self.attenuation_db_per_100m, "百米衰减")
            .map_err(WordClockError::InvalidCableParameters)?;
        Ok(())
    }

    pub fn propagation_delay_ns(&self) -> Result<f64, WordClockError> {
        self.validate()?;
        let velocity = SPEED_OF_LIGHT_M_PER_S * self.velocity_factor;
        Ok((self.length_m / velocity) * 1_000_000_000.0)
    }

    pub fn total_capacitance_pf(&self) -> Result<f64, WordClockError> {
        self.validate()?;
        Ok(self.length_m * self.capacitance_pf_per_m)
    }

    pub fn total_attenuation_db(&self) -> Result<f64, WordClockError> {
        self.validate()?;
        Ok((self.length_m / 100.0) * self.attenuation_db_per_100m)
    }

    pub fn critical_stub_length_m(&self, rise_time_ns: f64) -> Result<f64, WordClockError> {
        self.validate()?;
        let tr_ns = ensure_finite_positive(rise_time_ns, "信号上升时间")
            .map_err(WordClockError::InvalidRiseTime)?;
        let velocity = SPEED_OF_LIGHT_M_PER_S * self.velocity_factor;
        let tr_s = tr_ns * 1e-9;
        Ok((velocity * tr_s) / 6.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignalWaveformMetrics {
    pub vpp_volts: f64,
    pub dc_offset_volts: f64,
    pub duty_cycle_pct: f64,
    pub rise_time_ns: f64,
    pub fall_time_ns: f64,
    pub overshoot_pct: f64,
    pub undershoot_pct: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SignalIntegrityResult {
    pub compliant: bool,
    pub issues: Vec<String>,
    pub slew_rate_v_per_ns: f64,
}

pub fn validate_bnc_signal_waveform(
    metrics: &SignalWaveformMetrics,
    terminated: bool,
) -> Result<SignalIntegrityResult, WordClockError> {
    let vpp = ensure_finite_positive(metrics.vpp_volts, "峰峰值电压")
        .map_err(WordClockError::InvalidSignalLevel)?;
    if !metrics.dc_offset_volts.is_finite() {
        return Err(WordClockError::InvalidSignalLevel(String::from(
            "直流偏置必须为有限数值",
        )));
    }
    if !metrics.duty_cycle_pct.is_finite()
        || metrics.duty_cycle_pct <= 0.0
        || metrics.duty_cycle_pct >= 100.0
    {
        return Err(WordClockError::InvalidDutyCycle(format!(
            "占空比必须严格位于 0% 到 100% 之间，当前为 {}%",
            metrics.duty_cycle_pct
        )));
    }
    let rise_ns = ensure_finite_positive(metrics.rise_time_ns, "上升时间")
        .map_err(WordClockError::InvalidRiseTime)?;
    let fall_ns = ensure_finite_positive(metrics.fall_time_ns, "下降时间")
        .map_err(WordClockError::InvalidRiseTime)?;
    ensure_finite_non_negative(metrics.overshoot_pct, "过冲百分比")
        .map_err(WordClockError::InvalidSignalLevel)?;
    ensure_finite_non_negative(metrics.undershoot_pct, "下冲百分比")
        .map_err(WordClockError::InvalidSignalLevel)?;

    let mut issues = Vec::new();
    let min_vpp = if terminated {
        DEFAULT_MIN_VPP_TERMINATED
    } else {
        3.5
    };
    let max_vpp = if terminated {
        DEFAULT_MAX_VPP_TERMINATED
    } else {
        10.5
    };
    if vpp < min_vpp {
        issues.push(format!(
            "峰峰值幅度偏低：{vpp:.2} Vpp 低于建议下限 {min_vpp:.2} Vpp"
        ));
    }
    if vpp > max_vpp {
        issues.push(format!(
            "峰峰值幅度偏高：{vpp:.2} Vpp 超过建议上限 {max_vpp:.2} Vpp，请排查是否漏接 75 欧姆端接"
        ));
    }
    if (metrics.duty_cycle_pct - DEFAULT_NOMINAL_DUTY_PCT).abs() > DEFAULT_DUTY_TOLERANCE_PCT {
        issues.push(format!(
            "占空比偏差过大：当前为 {:.1}%，允许范围 {:.1}% 到 {:.1}%",
            metrics.duty_cycle_pct,
            DEFAULT_NOMINAL_DUTY_PCT - DEFAULT_DUTY_TOLERANCE_PCT,
            DEFAULT_NOMINAL_DUTY_PCT + DEFAULT_DUTY_TOLERANCE_PCT
        ));
    }
    if rise_ns > 15.0 || fall_ns > 15.0 {
        issues.push(format!(
            "边沿转换偏慢：上升 {rise_ns:.2} ns / 下降 {fall_ns:.2} ns，超过 15 ns 阈值"
        ));
    }
    if metrics.overshoot_pct > DEFAULT_MAX_OVERSHOOT_PCT {
        issues.push(format!(
            "上升沿过冲超标：{:.1}% 超过上限 {:.1}%",
            metrics.overshoot_pct, DEFAULT_MAX_OVERSHOOT_PCT
        ));
    }
    if metrics.undershoot_pct > DEFAULT_MAX_OVERSHOOT_PCT {
        issues.push(format!(
            "下降沿下冲超标：{:.1}% 超过上限 {:.1}%",
            metrics.undershoot_pct, DEFAULT_MAX_OVERSHOOT_PCT
        ));
    }

    let slew_rate_v_per_ns = (0.8 * vpp) / rise_ns;
    Ok(SignalIntegrityResult {
        compliant: issues.is_empty(),
        issues,
        slew_rate_v_per_ns,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LockQualityGrade {
    MasteringGrade,
    BroadcastGrade,
    StudioGrade,
    Marginal,
    UnlockedOrExcessive,
}

impl LockQualityGrade {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MasteringGrade => "母带级",
            Self::BroadcastGrade => "广播级",
            Self::StudioGrade => "棚录级",
            Self::Marginal => "临界可用",
            Self::UnlockedOrExcessive => "失锁或抖动超标",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JitterMeasurement {
    pub rms_jitter_ps: f64,
    pub peak_to_peak_jitter_ps: f64,
    pub period_jitter_ps: f64,
    pub cycle_to_cycle_jitter_ps: f64,
    pub wander_ns: f64,
}

impl JitterMeasurement {
    pub fn validate(&self) -> Result<(), WordClockError> {
        ensure_finite_non_negative(self.rms_jitter_ps, "均方根抖动")
            .map_err(WordClockError::InvalidJitterValue)?;
        ensure_finite_non_negative(self.peak_to_peak_jitter_ps, "峰峰值抖动")
            .map_err(WordClockError::InvalidJitterValue)?;
        ensure_finite_non_negative(self.period_jitter_ps, "周期抖动")
            .map_err(WordClockError::InvalidJitterValue)?;
        ensure_finite_non_negative(self.cycle_to_cycle_jitter_ps, "相邻周期抖动")
            .map_err(WordClockError::InvalidJitterValue)?;
        ensure_finite_non_negative(self.wander_ns, "低频漂移")
            .map_err(WordClockError::InvalidJitterValue)?;
        if self.peak_to_peak_jitter_ps + 1e-9 < self.rms_jitter_ps {
            return Err(WordClockError::InvalidJitterValue(format!(
                "峰峰值抖动（{} ps）不得小于均方根抖动（{} ps）",
                self.peak_to_peak_jitter_ps, self.rms_jitter_ps
            )));
        }
        Ok(())
    }

    pub fn classify(&self) -> Result<LockQualityGrade, WordClockError> {
        self.validate()?;
        let grade = if self.rms_jitter_ps <= 100.0 && self.peak_to_peak_jitter_ps <= 800.0 {
            LockQualityGrade::MasteringGrade
        } else if self.rms_jitter_ps <= 250.0 && self.peak_to_peak_jitter_ps <= 2_000.0 {
            LockQualityGrade::BroadcastGrade
        } else if self.rms_jitter_ps <= 500.0 && self.peak_to_peak_jitter_ps <= 4_000.0 {
            LockQualityGrade::StudioGrade
        } else if self.rms_jitter_ps <= 1_000.0 && self.peak_to_peak_jitter_ps <= 8_000.0 {
            LockQualityGrade::Marginal
        } else {
            LockQualityGrade::UnlockedOrExcessive
        };
        Ok(grade)
    }

    pub fn ui_fraction_pct(
        &self,
        base_rate: WordClockRate,
        multiplier: ClockMultiplier,
        pull_ppm: i32,
    ) -> Result<f64, WordClockError> {
        self.validate()?;
        let period = multiplier.period_ps(base_rate, pull_ppm)?;
        Ok((self.peak_to_peak_jitter_ps / period) * 100.0)
    }

    pub fn snr_limit_db(&self, audio_freq_hz: f64) -> Result<f64, WordClockError> {
        self.validate()?;
        let freq = ensure_finite_positive(audio_freq_hz, "参考音频频率")
            .map_err(WordClockError::InvalidJitterValue)?;
        let jitter_s = self.rms_jitter_ps * 1e-12;
        if jitter_s <= 1e-18 {
            return Ok(240.0);
        }
        let arg = 2.0 * core::f64::consts::PI * freq * jitter_s;
        Ok(-20.0 * arg.log10())
    }

    pub fn default_20khz_snr_limit_db(&self) -> Result<f64, WordClockError> {
        self.snr_limit_db(DEFAULT_REFERENCE_AUDIO_HZ)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PllLockState {
    FreeRun,
    Acquiring,
    PhaseTracking,
    Locked,
    Holdover,
    Faulted,
}

impl PllLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FreeRun => "自由运行",
            Self::Acquiring => "频率捕获中",
            Self::PhaseTracking => "相位跟踪中",
            Self::Locked => "已锁定",
            Self::Holdover => "保持模式",
            Self::Faulted => "故障",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllLockConfig {
    pub acquire_ppm_limit: f64,
    pub lock_phase_error_ps: f64,
    pub unlock_phase_error_ps: f64,
    pub lock_jitter_rms_ps: f64,
    pub consecutive_good_for_lock: u32,
    pub consecutive_bad_for_holdover: u32,
    pub max_holdover_frames: u32,
}

impl PllLockConfig {
    pub fn studio_default() -> Self {
        Self {
            acquire_ppm_limit: 50.0,
            lock_phase_error_ps: 500.0,
            unlock_phase_error_ps: 1_500.0,
            lock_jitter_rms_ps: 500.0,
            consecutive_good_for_lock: 8,
            consecutive_bad_for_holdover: 3,
            max_holdover_frames: 64,
        }
    }

    pub fn validate(&self) -> Result<(), WordClockError> {
        ensure_finite_positive(self.acquire_ppm_limit, "频率捕获容差")
            .map_err(WordClockError::InvalidPllConfig)?;
        ensure_finite_positive(self.lock_phase_error_ps, "锁定相位误差阈值")
            .map_err(WordClockError::InvalidPllConfig)?;
        ensure_finite_positive(self.unlock_phase_error_ps, "失锁相位误差阈值")
            .map_err(WordClockError::InvalidPllConfig)?;
        ensure_finite_positive(self.lock_jitter_rms_ps, "锁定均方根抖动阈值")
            .map_err(WordClockError::InvalidPllConfig)?;
        if self.unlock_phase_error_ps <= self.lock_phase_error_ps {
            return Err(WordClockError::InvalidPllConfig(String::from(
                "失锁相位误差阈值必须严格大于锁定阈值以保留迟滞保护",
            )));
        }
        if self.consecutive_good_for_lock == 0 || self.consecutive_bad_for_holdover == 0 {
            return Err(WordClockError::InvalidPllConfig(String::from(
                "锁定与失锁连续确认帧数必须大于零",
            )));
        }
        if self.max_holdover_frames == 0 {
            return Err(WordClockError::InvalidPllConfig(String::from(
                "最大保持帧数必须大于零",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllTransitionRecord {
    pub frame_index: u64,
    pub from: PllLockState,
    pub to: PllLockState,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllSample {
    pub signal_present: bool,
    pub freq_offset_ppm: f64,
    pub phase_error_ps: f64,
    pub rms_jitter_ps: f64,
}

#[derive(Debug, Clone)]
pub struct PllLockMonitor {
    config: PllLockConfig,
    state: PllLockState,
    frame_index: u64,
    good_streak: u32,
    bad_streak: u32,
    holdover_frames: u32,
    lock_count: u64,
    unlock_count: u64,
    history: Vec<PllTransitionRecord>,
}

impl PllLockMonitor {
    pub fn new(config: PllLockConfig) -> Result<Self, WordClockError> {
        config.validate()?;
        Ok(Self {
            config,
            state: PllLockState::FreeRun,
            frame_index: 0,
            good_streak: 0,
            bad_streak: 0,
            holdover_frames: 0,
            lock_count: 0,
            unlock_count: 0,
            history: Vec::new(),
        })
    }

    pub fn state(&self) -> PllLockState {
        self.state
    }

    pub fn lock_count(&self) -> u64 {
        self.lock_count
    }

    pub fn unlock_count(&self) -> u64 {
        self.unlock_count
    }

    pub fn history(&self) -> &[PllTransitionRecord] {
        &self.history
    }

    fn transition(&mut self, to: PllLockState, reason_zh: String) {
        if self.state == to {
            return;
        }
        let from = self.state;
        self.state = to;
        if to == PllLockState::Locked {
            self.lock_count += 1;
        }
        if from == PllLockState::Locked && to != PllLockState::Locked {
            self.unlock_count += 1;
        }
        if self.history.len() >= MAX_HISTORY_ENTRIES {
            self.history.remove(0);
        }
        self.history.push(PllTransitionRecord {
            frame_index: self.frame_index,
            from,
            to,
            reason_zh,
        });
    }

    pub fn reset(&mut self) {
        self.good_streak = 0;
        self.bad_streak = 0;
        self.holdover_frames = 0;
        self.transition(PllLockState::FreeRun, String::from("手动复位回自由运行"));
    }

    pub fn update(&mut self, sample: &PllSample) -> Result<PllLockState, WordClockError> {
        if !sample.freq_offset_ppm.is_finite() || !sample.phase_error_ps.is_finite() {
            return Err(WordClockError::InvalidPllConfig(String::from(
                "锁相环采样中的频偏与相位误差必须为有限数值",
            )));
        }
        ensure_finite_non_negative(sample.rms_jitter_ps, "锁相环均方根抖动")
            .map_err(WordClockError::InvalidJitterValue)?;

        self.frame_index += 1;
        let freq_ok =
            sample.signal_present && sample.freq_offset_ppm.abs() <= self.config.acquire_ppm_limit;
        let lock_phase_ok = sample.phase_error_ps.abs() <= self.config.lock_phase_error_ps;
        let stay_phase_ok = sample.phase_error_ps.abs() <= self.config.unlock_phase_error_ps;
        let jitter_ok = sample.rms_jitter_ps <= self.config.lock_jitter_rms_ps;
        let fully_good = freq_ok && lock_phase_ok && jitter_ok;

        match self.state {
            PllLockState::FreeRun => {
                if sample.signal_present {
                    self.good_streak = 0;
                    self.bad_streak = 0;
                    self.transition(
                        PllLockState::Acquiring,
                        String::from("检测到外部 BNC 字时钟信号，开始频率捕获"),
                    );
                }
            }
            PllLockState::Acquiring => {
                if !sample.signal_present {
                    self.transition(PllLockState::FreeRun, String::from("捕获期间信号丢失"));
                } else if freq_ok {
                    self.good_streak = 1;
                    self.bad_streak = 0;
                    self.transition(
                        PllLockState::PhaseTracking,
                        String::from("频率进入捕获窗口，转入相位跟踪"),
                    );
                }
            }
            PllLockState::PhaseTracking => {
                if !sample.signal_present {
                    self.good_streak = 0;
                    self.transition(PllLockState::FreeRun, String::from("相位跟踪期间信号丢失"));
                } else if fully_good {
                    self.good_streak += 1;
                    self.bad_streak = 0;
                    if self.good_streak >= self.config.consecutive_good_for_lock {
                        self.transition(
                            PllLockState::Locked,
                            String::from("相位与抖动连续达标，锁相环进入锁定状态"),
                        );
                    }
                } else if !freq_ok {
                    self.good_streak = 0;
                    self.transition(
                        PllLockState::Acquiring,
                        String::from("频偏超出捕获窗口，退回频率捕获"),
                    );
                } else {
                    self.good_streak = 0;
                }
            }
            PllLockState::Locked => {
                if sample.signal_present && freq_ok && stay_phase_ok && jitter_ok {
                    self.bad_streak = 0;
                } else {
                    self.bad_streak += 1;
                    if self.bad_streak >= self.config.consecutive_bad_for_holdover {
                        self.holdover_frames = 0;
                        self.good_streak = 0;
                        self.transition(
                            PllLockState::Holdover,
                            String::from("连续检测到信号异常或相位超界，切换至保持模式"),
                        );
                    }
                }
            }
            PllLockState::Holdover => {
                self.holdover_frames += 1;
                if fully_good {
                    self.good_streak += 1;
                    if self.good_streak >= self.config.consecutive_good_for_lock {
                        self.holdover_frames = 0;
                        self.bad_streak = 0;
                        self.transition(
                            PllLockState::Locked,
                            String::from("信号恢复稳定，从保持模式重新锁定"),
                        );
                    }
                } else {
                    self.good_streak = 0;
                    if self.holdover_frames >= self.config.max_holdover_frames {
                        self.transition(
                            PllLockState::Faulted,
                            String::from("保持模式超时仍未恢复锁定，进入故障状态"),
                        );
                    }
                }
            }
            PllLockState::Faulted => {
                if sample.signal_present && freq_ok {
                    self.good_streak = 0;
                    self.bad_streak = 0;
                    self.holdover_frames = 0;
                    self.transition(
                        PllLockState::Acquiring,
                        String::from("故障后重新检测到合格频偏信号，尝试重新捕获"),
                    );
                }
            }
        }
        Ok(self.state)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TopologyKind {
    DaisyChain,
    StarDistribution,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BncChainNode {
    pub id: String,
    pub device_name: String,
    pub termination: TerminationMode,
    pub cable_from_upstream: CoaxCableSpec,
    pub input_capacitance_pf: f64,
    pub upstream_id: Option<String>,
}

impl BncChainNode {
    pub fn validate(&self) -> Result<(), WordClockError> {
        if self.id.trim().is_empty() {
            return Err(WordClockError::InvalidNodeId(String::from(
                "节点标识不能为空",
            )));
        }
        self.cable_from_upstream.validate()?;
        ensure_finite_non_negative(self.input_capacitance_pf, "节点输入电容")
            .map_err(WordClockError::InvalidCableParameters)?;
        self.termination.effective_impedance_ohm()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WordClockTopology {
    pub kind: TopologyKind,
    pub master_id: String,
    pub base_rate: WordClockRate,
    pub multiplier: ClockMultiplier,
    pub pull_mode: PullMode,
    pub source_rise_time_ns: f64,
    pub nodes: BTreeMap<String, BncChainNode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FindingSeverity {
    Pass,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopologyFinding {
    pub severity: FindingSeverity,
    pub node_id: Option<String>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopologyAuditReport {
    pub compliant: bool,
    pub score_bps: u32,
    pub total_nodes: usize,
    pub terminated_count: usize,
    pub max_propagation_delay_ns: f64,
    pub worst_return_loss_db: f64,
    pub findings: Vec<TopologyFinding>,
    pub fingerprint_hex: String,
}

impl WordClockTopology {
    pub fn new(
        kind: TopologyKind,
        master_id: impl Into<String>,
        base_rate: WordClockRate,
        multiplier: ClockMultiplier,
        pull_mode: PullMode,
        source_rise_time_ns: f64,
    ) -> Result<Self, WordClockError> {
        let master = master_id.into();
        if master.trim().is_empty() {
            return Err(WordClockError::InvalidNodeId(String::from(
                "主时钟节点标识不能为空",
            )));
        }
        base_rate.hz()?;
        pull_mode.ppm()?;
        ensure_finite_positive(source_rise_time_ns, "主时钟边沿上升时间")
            .map_err(WordClockError::InvalidRiseTime)?;
        Ok(Self {
            kind,
            master_id: master,
            base_rate,
            multiplier,
            pull_mode,
            source_rise_time_ns,
            nodes: BTreeMap::new(),
        })
    }

    pub fn add_node(&mut self, node: BncChainNode) -> Result<(), WordClockError> {
        node.validate()?;
        if self.nodes.len() >= MAX_CHAIN_NODES {
            return Err(WordClockError::ChainLimitExceeded(format!(
                "字时钟拓扑节点数量已达上限 {MAX_CHAIN_NODES}"
            )));
        }
        if self.nodes.contains_key(&node.id) {
            return Err(WordClockError::DuplicateNodeId(format!(
                "节点标识重复：{}",
                node.id
            )));
        }
        self.nodes.insert(node.id.clone(), node);
        Ok(())
    }

    fn detect_cycles_and_orphans(&self) -> Result<BTreeMap<String, Vec<String>>, WordClockError> {
        let mut children: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for node in self.nodes.values() {
            if let Some(ref up) = node.upstream_id {
                if up != &self.master_id && !self.nodes.contains_key(up) {
                    return Err(WordClockError::UnknownNodeId(format!(
                        "节点 {} 引用的上游节点 {up} 不存在",
                        node.id
                    )));
                }
                children
                    .entry(up.clone())
                    .or_default()
                    .push(node.id.clone());
            }
        }
        for node in self.nodes.values() {
            let mut visited = BTreeSet::new();
            visited.insert(node.id.clone());
            let mut current = node.upstream_id.as_deref();
            while let Some(up) = current {
                if up == self.master_id {
                    break;
                }
                if !visited.insert(up.to_string()) {
                    return Err(WordClockError::CycleDetected(format!(
                        "检测到字时钟拓扑环路，涉及节点 {up}"
                    )));
                }
                current = self.nodes.get(up).and_then(|n| n.upstream_id.as_deref());
            }
        }
        Ok(children)
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_update(&mut hash, self.master_id.as_bytes());
        let kind_byte = match self.kind {
            TopologyKind::DaisyChain => [1u8],
            TopologyKind::StarDistribution => [2u8],
        };
        fnv1a_update(&mut hash, &kind_byte);
        if let Ok(rate) = self.base_rate.hz() {
            fnv1a_update(&mut hash, &rate.to_le_bytes());
        }
        fnv1a_update(&mut hash, &self.multiplier.factor().to_le_bytes());
        if let Ok(ppm) = self.pull_mode.ppm() {
            fnv1a_update(&mut hash, &ppm.to_le_bytes());
        }
        for node in self.nodes.values() {
            fnv1a_update(&mut hash, node.id.as_bytes());
            if let Ok(ohm) = node.termination.effective_impedance_ohm() {
                fnv1a_update(&mut hash, &ohm.to_bits().to_le_bytes());
            }
            fnv1a_update(
                &mut hash,
                &node.cable_from_upstream.length_m.to_bits().to_le_bytes(),
            );
            if let Some(ref up) = node.upstream_id {
                fnv1a_update(&mut hash, up.as_bytes());
            }
        }
        hash
    }

    pub fn audit(&self) -> Result<TopologyAuditReport, WordClockError> {
        if self.nodes.is_empty() {
            return Err(WordClockError::EmptyTopology(String::from(
                "字时钟拓扑中没有任何从属设备节点",
            )));
        }
        let children = self.detect_cycles_and_orphans()?;
        let mut findings = Vec::new();
        let mut score_deductions: u32 = 0;
        let mut terminated_count: usize = 0;
        let mut worst_return_loss_db = 240.0_f64;
        let mut max_propagation_delay_ns = 0.0_f64;

        for node in self.nodes.values() {
            let ohm = node.termination.effective_impedance_ohm()?;
            let has_downstream = children.get(&node.id).is_some_and(|list| !list.is_empty());
            let delay_ns = node.cable_from_upstream.propagation_delay_ns()?;
            if delay_ns > max_propagation_delay_ns {
                max_propagation_delay_ns = delay_ns;
            }

            let is_terminated = !node.termination.is_high_z();
            if is_terminated {
                terminated_count += 1;
                let match_metrics = evaluate_impedance_match(
                    node.cable_from_upstream.characteristic_impedance_ohm,
                    ohm,
                    5.0,
                )?;
                if match_metrics.return_loss_db < worst_return_loss_db {
                    worst_return_loss_db = match_metrics.return_loss_db;
                }
                if !match_metrics.matched_within_tolerance {
                    score_deductions += 2_000;
                    findings.push(TopologyFinding {
                        severity: FindingSeverity::Error,
                        node_id: Some(node.id.clone()),
                        message_zh: format!(
                            "节点 {} 端接阻抗失配：线缆 {:.1} Ω，负载 {:.1} Ω，回波损耗 {:.1} dB",
                            node.id,
                            match_metrics.source_z0_ohm,
                            match_metrics.load_zl_ohm,
                            match_metrics.return_loss_db
                        ),
                    });
                }
            }

            let cable_z0 = node.cable_from_upstream.characteristic_impedance_ohm;
            if (cable_z0 - DEFAULT_COAX_IMPEDANCE_OHM).abs() > 2.5 {
                score_deductions += 1_500;
                findings.push(TopologyFinding {
                    severity: FindingSeverity::Error,
                    node_id: Some(node.id.clone()),
                    message_zh: format!(
                        "节点 {} 上游线缆非标准 75 Ω 同轴（当前 {:.1} Ω），将引发严重反射",
                        node.id, cable_z0
                    ),
                });
            }

            let crit_m = node
                .cable_from_upstream
                .critical_stub_length_m(self.source_rise_time_ns)?;
            if node.input_capacitance_pf > 35.0 {
                score_deductions += 500;
                findings.push(TopologyFinding {
                    severity: FindingSeverity::Warning,
                    node_id: Some(node.id.clone()),
                    message_zh: format!(
                        "节点 {} 输入电容偏大（{:.1} pF > 35 pF），高频边沿将产生拖尾",
                        node.id, node.input_capacitance_pf
                    ),
                });
            }

            match self.kind {
                TopologyKind::DaisyChain => {
                    if has_downstream && is_terminated {
                        score_deductions += 2_500;
                        findings.push(TopologyFinding {
                            severity: FindingSeverity::Error,
                            node_id: Some(node.id.clone()),
                            message_zh: format!(
                                "菊花链中间节点 {} 错误开启了端接（{:.1} Ω），应切换为高阻透传",
                                node.id, ohm
                            ),
                        });
                    } else if !has_downstream && node.termination.is_high_z() {
                        score_deductions += 2_500;
                        findings.push(TopologyFinding {
                            severity: FindingSeverity::Error,
                            node_id: Some(node.id.clone()),
                            message_zh: format!(
                                "菊花链末端节点 {} 未开启 75 Ω 端接，将导致开路反射与抖动倍增",
                                node.id
                            ),
                        });
                    }
                    if has_downstream && node.cable_from_upstream.length_m > crit_m * 10.0 {
                        score_deductions += 400;
                        findings.push(TopologyFinding {
                            severity: FindingSeverity::Warning,
                            node_id: Some(node.id.clone()),
                            message_zh: format!(
                                "菊花链中间跳线偏长（{:.1} m），建议缩短或改用星型分配器",
                                node.cable_from_upstream.length_m
                            ),
                        });
                    }
                }
                TopologyKind::StarDistribution => {
                    if has_downstream {
                        score_deductions += 1_500;
                        findings.push(TopologyFinding {
                            severity: FindingSeverity::Error,
                            node_id: Some(node.id.clone()),
                            message_zh: format!(
                                "星型分配拓扑节点 {} 不应再挂载下游菊花链节点",
                                node.id
                            ),
                        });
                    }
                    if node.termination.is_high_z() {
                        score_deductions += 2_000;
                        findings.push(TopologyFinding {
                            severity: FindingSeverity::Error,
                            node_id: Some(node.id.clone()),
                            message_zh: format!(
                                "星型分配端口节点 {} 未启用 75 Ω 终端端接",
                                node.id
                            ),
                        });
                    }
                }
            }
        }

        if self.kind == TopologyKind::DaisyChain && self.nodes.len() > 4 {
            score_deductions += 600;
            findings.push(TopologyFinding {
                severity: FindingSeverity::Warning,
                node_id: None,
                message_zh: format!(
                    "菊花链串联节点数达到 {} 台，超过推荐上限 4 台，建议改用有源星型分配器",
                    self.nodes.len()
                ),
            });
        }

        let has_error = findings
            .iter()
            .any(|item| item.severity == FindingSeverity::Error);
        if !has_error && findings.is_empty() {
            findings.push(TopologyFinding {
                severity: FindingSeverity::Pass,
                node_id: None,
                message_zh: String::from("BNC 字时钟端接阻抗与拓扑结构全部符合规范"),
            });
        }

        let score_bps = 10_000u32.saturating_sub(score_deductions);
        let fp = format!("{:016x}", self.fingerprint());
        Ok(TopologyAuditReport {
            compliant: !has_error,
            score_bps,
            total_nodes: self.nodes.len(),
            terminated_count,
            max_propagation_delay_ns,
            worst_return_loss_db,
            findings,
            fingerprint_hex: fp,
        })
    }
}

#[cfg(test)]
mod tests;
