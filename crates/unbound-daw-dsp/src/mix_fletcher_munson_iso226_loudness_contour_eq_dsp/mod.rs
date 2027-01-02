#![cfg_attr(not(test), no_std)]

use core::fmt;

const TWO_PI_F64: f64 = 6.28318530717958647692528676655900577;
const HALF_PI_F64: f64 = 1.57079632679489661923132169163975144;
const LN_2_F64: f64 = 0.69314718055994530941723212145817657;
const LN_10_F64: f64 = 2.30258509299404568401799145468436421;
const INV_LN_10_F64: f64 = 0.43429448190325182765112891891660508;
const DENORMAL_FLOOR_F64: f64 = 1.0e-24;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_SPL_DB: f64 = 20.0;
const MAX_SPL_DB: f64 = 110.0;
const MIN_FREQ_HZ: f64 = 20.0;
const MAX_FREQ_HZ: f64 = 20000.0;
const REF_FREQ_1KHZ: f64 = 1000.0;
const ISO226_POINT_COUNT: usize = 29;
const EQ_BAND_COUNT: usize = 5;
const TOTAL_STAGE_COUNT: usize = 6;

const ISO226_FREQS_HZ: [f64; ISO226_POINT_COUNT] = [
    20.0, 25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0,
    500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0, 4000.0, 5000.0, 6300.0,
    8000.0, 10000.0, 12500.0,
];

const ISO226_ALPHA_F: [f64; ISO226_POINT_COUNT] = [
    0.532, 0.506, 0.480, 0.455, 0.432, 0.409, 0.387, 0.367, 0.349, 0.330, 0.315, 0.301, 0.288,
    0.276, 0.267, 0.259, 0.253, 0.250, 0.246, 0.244, 0.243, 0.243, 0.243, 0.242, 0.242, 0.245,
    0.254, 0.271, 0.301,
];

const ISO226_LU_DB: [f64; ISO226_POINT_COUNT] = [
    -31.6, -27.2, -23.0, -19.1, -15.9, -13.0, -10.3, -8.1, -6.2, -4.5, -3.1, -2.0, -1.1, -0.4, 0.0,
    0.3, 0.5, 0.0, -2.7, -4.1, -1.0, 1.7, 2.5, 1.2, -2.1, -7.1, -11.2, -10.7, -3.1,
];

const ISO226_TF_DB: [f64; ISO226_POINT_COUNT] = [
    78.5, 68.7, 59.5, 51.1, 44.0, 37.5, 31.5, 26.5, 22.1, 17.9, 14.4, 11.4, 8.6, 6.2, 4.4, 3.0,
    2.2, 2.4, 3.5, 1.7, -1.3, -4.2, -6.0, -5.4, -1.5, 6.0, 12.6, 13.9, 12.3,
];

const DIFFUSE_FIELD_DELTA_DB: [f64; ISO226_POINT_COUNT] = [
    0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.5, 0.3, 0.0, -0.5,
    -1.0, -1.3, -1.5, -1.8, -2.0, -1.8, -1.2, -0.8, -0.6, -0.5,
];

const FLETCHER_MUNSON_ALPHA_OFFSET: [f64; ISO226_POINT_COUNT] = [
    -0.028, -0.025, -0.022, -0.019, -0.016, -0.013, -0.010, -0.008, -0.006, -0.004, -0.003, -0.002,
    -0.001, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.001, 0.002, 0.003, 0.004, 0.004, 0.003, 0.002, 0.001,
    -0.002, -0.005,
];

const BAND_FREQS_HZ: [f64; EQ_BAND_COUNT] = [45.0, 115.0, 315.0, 2800.0, 10500.0];
const BAND_Q_OR_SLOPE: [f64; EQ_BAND_COUNT] = [0.72, 0.78, 0.85, 1.15, 0.75];

const FIT_WEIGHTS: [f64; ISO226_POINT_COUNT] = [
    0.75, 0.85, 1.0, 1.15, 1.25, 1.25, 1.20, 1.15, 1.10, 1.05, 1.0, 1.0, 1.0, 0.95, 0.95, 0.95,
    1.0, 1.35, 1.0, 1.0, 1.05, 1.10, 1.15, 1.15, 1.05, 1.0, 1.05, 1.10, 1.0,
];

pub fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

pub fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

pub fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

pub fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

pub fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let truncated = (x as i64) as f64;
    if x < truncated {
        truncated - 1.0
    } else {
        truncated
    }
}

pub fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let half_exp = exp >> 1;
    let seed_bits = (((half_exp + 1023) as u64) << 52) | (bits & 0x000f_ffff_ffff_ffff);
    let mut y = f64::from_bits(seed_bits);
    if y <= 0.0 || !y.is_finite() {
        y = 1.0;
    }
    let mut idx = 0usize;
    while idx < 8 {
        y = 0.5 * (y + x / y);
        idx += 1;
    }
    y
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NAN;
    }
    let mut bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    if exp == -1023 {
        let scaled = x * 4503599627370496.0;
        bits = scaled.to_bits();
        exp = ((bits >> 52) & 0x7ff) as i32 - 1023 - 52;
    }
    let mantissa_bits = (1023u64 << 52) | (bits & 0x000f_ffff_ffff_ffff);
    let mut m = f64::from_bits(mantissa_bits);
    if m > 1.4142135623730951 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut k = 1u32;
    while k <= 11 {
        term *= t2;
        sum += term / (2 * k + 1) as f64;
        k += 1;
    }
    2.0 * sum + (exp as f64) * LN_2_F64
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_nan() {
            f64::NAN
        } else if x > 0.0 {
            f64::INFINITY
        } else {
            0.0
        };
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -745.0 {
        return 0.0;
    }
    let scaled = x / LN_2_F64;
    let k_f = floor_f64(scaled + 0.5);
    let k = k_f as i32;
    let r = x - k_f * LN_2_F64;
    let mut term = 1.0;
    let mut poly = 1.0;
    let mut n = 1u32;
    while n <= 16 {
        term *= r / (n as f64);
        poly += term;
        n += 1;
    }
    if k < -1022 {
        let shift = (k + 1022) as i32;
        let base_pow = f64::from_bits(1u64 << 52);
        let extra = f64::from_bits(((shift + 1023) as u64) << 52);
        poly * base_pow * extra
    } else {
        let pow2 = f64::from_bits(((k + 1023) as u64) << 52);
        poly * pow2
    }
}

pub fn pow_f64(base: f64, exponent: f64) -> f64 {
    if !base.is_finite() || !exponent.is_finite() {
        return f64::NAN;
    }
    if exponent == 0.0 {
        return 1.0;
    }
    if base == 0.0 {
        return if exponent > 0.0 { 0.0 } else { f64::INFINITY };
    }
    if base < 0.0 {
        return f64::NAN;
    }
    exp_f64(exponent * ln_f64(base))
}

pub fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN_10_F64
}

pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10_F64)
}

fn reduce_angle_quadrant(x: f64) -> (i64, f64) {
    let q_f = floor_f64(x / HALF_PI_F64 + 0.5);
    let q = q_f as i64;
    let r = x - q_f * HALF_PI_F64;
    (q, r)
}

fn sin_poly_small(r: f64) -> f64 {
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut k = 1u32;
    while k <= 8 {
        let denom = ((2 * k) * (2 * k + 1)) as f64;
        term = -term * r2 / denom;
        sum += term;
        k += 1;
    }
    sum
}

fn cos_poly_small(r: f64) -> f64 {
    let r2 = r * r;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1u32;
    while k <= 8 {
        let denom = ((2 * k - 1) * (2 * k)) as f64;
        term = -term * r2 / denom;
        sum += term;
        k += 1;
    }
    sum
}

pub fn sin_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    let (q, r) = reduce_angle_quadrant(x);
    let quad = ((q % 4) + 4) % 4;
    match quad {
        0 => sin_poly_small(r),
        1 => cos_poly_small(r),
        2 => -sin_poly_small(r),
        _ => -cos_poly_small(r),
    }
}

pub fn cos_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return f64::NAN;
    }
    let (q, r) = reduce_angle_quadrant(x);
    let quad = ((q % 4) + 4) % 4;
    match quad {
        0 => cos_poly_small(r),
        1 => -sin_poly_small(r),
        2 => -cos_poly_small(r),
        _ => sin_poly_small(r),
    }
}

pub fn tan_f64(x: f64) -> f64 {
    let c = cos_f64(x);
    if abs_f64(c) < 1.0e-15 {
        return f64::NAN;
    }
    sin_f64(x) / c
}

pub fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

pub fn linear_to_db(linear: f64) -> f64 {
    let safe = max_f64(abs_f64(linear), 1.0e-12);
    20.0 * log10_f64(safe)
}

pub fn tau_ms_to_coeff(tau_ms: f64, sample_rate_hz: f64) -> f64 {
    if tau_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    let tau_samples = (tau_ms * 0.001) * sample_rate_hz;
    exp_f64(-1.0 / tau_samples)
}

fn sanitize_denormal(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_FLOOR_F64 {
        0.0
    } else {
        x
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LoudnessEqError {
    InvalidSampleRate,
    InvalidReferenceSpl,
    InvalidCurrentSpl,
    InvalidCompensationAmount,
    InvalidBoostLimit,
    InvalidCutLimit,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidSmoothingMs,
    InvalidDryWetMix,
    InvalidCalibrationDbfs,
    InvalidHybridWeight,
    InvalidSubsonicCutoff,
    InvalidFrequencyQuery,
    InvalidPhonLevel,
    MismatchedChannelLength,
    NonFiniteAudioInput,
}

impl fmt::Display for LoudnessEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效：必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidReferenceSpl => "参考监听声压级无效：必须在 20 dB 至 110 dB SPL 之间",
            Self::InvalidCurrentSpl => "当前监听声压级无效：必须在 20 dB 至 110 dB SPL 之间",
            Self::InvalidCompensationAmount => "等响度补偿深度无效：必须在 0.0 至 1.0 之间",
            Self::InvalidBoostLimit => "最大提升限幅无效：必须在 0.0 dB 至 24.0 dB 之间",
            Self::InvalidCutLimit => "最大衰减限幅无效：必须在 0.0 dB 至 24.0 dB 之间",
            Self::InvalidAttackMs => "动态检测启动时间无效：必须在 0.5 ms 至 2000.0 ms 之间",
            Self::InvalidReleaseMs => "动态检测释放时间无效：必须在 5.0 ms 至 10000.0 ms 之间",
            Self::InvalidSmoothingMs => "系数平滑时间无效：必须在 0.0 ms 至 2000.0 ms 之间",
            Self::InvalidDryWetMix => "干湿混合比无效：必须在 0.0 至 1.0 之间",
            Self::InvalidCalibrationDbfs => {
                "数字参考电平校准点无效：必须在 -60.0 dBFS 至 0.0 dBFS 之间"
            }
            Self::InvalidHybridWeight => "混合追踪权重无效：必须在 0.0 至 1.0 之间",
            Self::InvalidSubsonicCutoff => {
                "次声保护高通截止频率无效：必须在 10.0 Hz 至 60.0 Hz 之间"
            }
            Self::InvalidFrequencyQuery => {
                "查询频率无效：必须在 20.0 Hz 至 20000.0 Hz 之间且为有限值"
            }
            Self::InvalidPhonLevel => "响度级无效：必须在 0.0 phon 至 100.0 phon 之间且为有限值",
            Self::MismatchedChannelLength => "立体声左右声道缓冲区长度不一致",
            Self::NonFiniteAudioInput => "严格模式下检测到非有限音频采样值",
        };
        f.write_str(message)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ContourStandard {
    Iso226FreeField,
    Iso226DiffuseField,
    FletcherMunsonClassic,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MonitoringMode {
    ManualMonitorSpl,
    DynamicProgramRms,
    HybridMonitorAndProgram,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AutoHeadroomMode {
    Off,
    LoudnessMatched1kHz,
    PeakCurveTrim,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MonitorPreset {
    StudioNearfield83Spl,
    MasteringRoom85Spl,
    LateNightLowVolume60Spl,
    BroadcastEbu79Spl,
    HeadphoneDiffuseField,
    VintageWarmLoudness,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LoudnessContourConfig {
    pub sample_rate_hz: f64,
    pub standard: ContourStandard,
    pub monitoring_mode: MonitoringMode,
    pub headroom_mode: AutoHeadroomMode,
    pub reference_spl_db: f64,
    pub current_monitor_spl_db: f64,
    pub compensation_amount: f64,
    pub max_boost_db: f64,
    pub max_cut_db: f64,
    pub reference_dbfs_at_cal_spl: f64,
    pub hybrid_program_weight: f64,
    pub detector_attack_ms: f64,
    pub detector_release_ms: f64,
    pub coeff_smoothing_ms: f64,
    pub dry_wet_mix: f64,
    pub subsonic_protect_enabled: bool,
    pub subsonic_cutoff_hz: f64,
    pub bypass: bool,
}

impl Default for LoudnessContourConfig {
    fn default() -> Self {
        Self::from_preset(MonitorPreset::StudioNearfield83Spl, 48000.0)
    }
}

impl LoudnessContourConfig {
    pub fn from_preset(preset: MonitorPreset, sample_rate_hz: f64) -> Self {
        match preset {
            MonitorPreset::StudioNearfield83Spl => Self {
                sample_rate_hz,
                standard: ContourStandard::Iso226FreeField,
                monitoring_mode: MonitoringMode::ManualMonitorSpl,
                headroom_mode: AutoHeadroomMode::LoudnessMatched1kHz,
                reference_spl_db: 83.0,
                current_monitor_spl_db: 73.0,
                compensation_amount: 1.0,
                max_boost_db: 18.0,
                max_cut_db: 12.0,
                reference_dbfs_at_cal_spl: -20.0,
                hybrid_program_weight: 0.35,
                detector_attack_ms: 45.0,
                detector_release_ms: 350.0,
                coeff_smoothing_ms: 15.0,
                dry_wet_mix: 1.0,
                subsonic_protect_enabled: false,
                subsonic_cutoff_hz: 20.0,
                bypass: false,
            },
            MonitorPreset::MasteringRoom85Spl => Self {
                sample_rate_hz,
                standard: ContourStandard::Iso226FreeField,
                monitoring_mode: MonitoringMode::ManualMonitorSpl,
                headroom_mode: AutoHeadroomMode::PeakCurveTrim,
                reference_spl_db: 85.0,
                current_monitor_spl_db: 70.0,
                compensation_amount: 0.85,
                max_boost_db: 16.0,
                max_cut_db: 12.0,
                reference_dbfs_at_cal_spl: -20.0,
                hybrid_program_weight: 0.25,
                detector_attack_ms: 60.0,
                detector_release_ms: 450.0,
                coeff_smoothing_ms: 20.0,
                dry_wet_mix: 1.0,
                subsonic_protect_enabled: true,
                subsonic_cutoff_hz: 20.0,
                bypass: false,
            },
            MonitorPreset::LateNightLowVolume60Spl => Self {
                sample_rate_hz,
                standard: ContourStandard::Iso226FreeField,
                monitoring_mode: MonitoringMode::HybridMonitorAndProgram,
                headroom_mode: AutoHeadroomMode::PeakCurveTrim,
                reference_spl_db: 83.0,
                current_monitor_spl_db: 60.0,
                compensation_amount: 0.90,
                max_boost_db: 18.0,
                max_cut_db: 10.0,
                reference_dbfs_at_cal_spl: -18.0,
                hybrid_program_weight: 0.30,
                detector_attack_ms: 50.0,
                detector_release_ms: 400.0,
                coeff_smoothing_ms: 18.0,
                dry_wet_mix: 1.0,
                subsonic_protect_enabled: true,
                subsonic_cutoff_hz: 24.0,
                bypass: false,
            },
            MonitorPreset::BroadcastEbu79Spl => Self {
                sample_rate_hz,
                standard: ContourStandard::Iso226DiffuseField,
                monitoring_mode: MonitoringMode::DynamicProgramRms,
                headroom_mode: AutoHeadroomMode::LoudnessMatched1kHz,
                reference_spl_db: 79.0,
                current_monitor_spl_db: 79.0,
                compensation_amount: 0.80,
                max_boost_db: 15.0,
                max_cut_db: 10.0,
                reference_dbfs_at_cal_spl: -23.0,
                hybrid_program_weight: 0.50,
                detector_attack_ms: 80.0,
                detector_release_ms: 600.0,
                coeff_smoothing_ms: 25.0,
                dry_wet_mix: 1.0,
                subsonic_protect_enabled: true,
                subsonic_cutoff_hz: 22.0,
                bypass: false,
            },
            MonitorPreset::HeadphoneDiffuseField => Self {
                sample_rate_hz,
                standard: ContourStandard::Iso226DiffuseField,
                monitoring_mode: MonitoringMode::ManualMonitorSpl,
                headroom_mode: AutoHeadroomMode::PeakCurveTrim,
                reference_spl_db: 80.0,
                current_monitor_spl_db: 68.0,
                compensation_amount: 0.75,
                max_boost_db: 14.0,
                max_cut_db: 10.0,
                reference_dbfs_at_cal_spl: -20.0,
                hybrid_program_weight: 0.30,
                detector_attack_ms: 40.0,
                detector_release_ms: 300.0,
                coeff_smoothing_ms: 15.0,
                dry_wet_mix: 1.0,
                subsonic_protect_enabled: false,
                subsonic_cutoff_hz: 20.0,
                bypass: false,
            },
            MonitorPreset::VintageWarmLoudness => Self {
                sample_rate_hz,
                standard: ContourStandard::FletcherMunsonClassic,
                monitoring_mode: MonitoringMode::ManualMonitorSpl,
                headroom_mode: AutoHeadroomMode::Off,
                reference_spl_db: 83.0,
                current_monitor_spl_db: 65.0,
                compensation_amount: 1.0,
                max_boost_db: 20.0,
                max_cut_db: 14.0,
                reference_dbfs_at_cal_spl: -20.0,
                hybrid_program_weight: 0.35,
                detector_attack_ms: 45.0,
                detector_release_ms: 350.0,
                coeff_smoothing_ms: 15.0,
                dry_wet_mix: 1.0,
                subsonic_protect_enabled: false,
                subsonic_cutoff_hz: 20.0,
                bypass: false,
            },
        }
    }

    pub fn validate(&self) -> Result<(), LoudnessEqError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(LoudnessEqError::InvalidSampleRate);
        }
        if !self.reference_spl_db.is_finite()
            || self.reference_spl_db < MIN_SPL_DB
            || self.reference_spl_db > MAX_SPL_DB
        {
            return Err(LoudnessEqError::InvalidReferenceSpl);
        }
        if !self.current_monitor_spl_db.is_finite()
            || self.current_monitor_spl_db < MIN_SPL_DB
            || self.current_monitor_spl_db > MAX_SPL_DB
        {
            return Err(LoudnessEqError::InvalidCurrentSpl);
        }
        if !self.compensation_amount.is_finite()
            || self.compensation_amount < 0.0
            || self.compensation_amount > 1.0
        {
            return Err(LoudnessEqError::InvalidCompensationAmount);
        }
        if !self.max_boost_db.is_finite() || self.max_boost_db < 0.0 || self.max_boost_db > 24.0 {
            return Err(LoudnessEqError::InvalidBoostLimit);
        }
        if !self.max_cut_db.is_finite() || self.max_cut_db < 0.0 || self.max_cut_db > 24.0 {
            return Err(LoudnessEqError::InvalidCutLimit);
        }
        if !self.reference_dbfs_at_cal_spl.is_finite()
            || self.reference_dbfs_at_cal_spl < -60.0
            || self.reference_dbfs_at_cal_spl > 0.0
        {
            return Err(LoudnessEqError::InvalidCalibrationDbfs);
        }
        if !self.hybrid_program_weight.is_finite()
            || self.hybrid_program_weight < 0.0
            || self.hybrid_program_weight > 1.0
        {
            return Err(LoudnessEqError::InvalidHybridWeight);
        }
        if !self.detector_attack_ms.is_finite()
            || self.detector_attack_ms < 0.5
            || self.detector_attack_ms > 2000.0
        {
            return Err(LoudnessEqError::InvalidAttackMs);
        }
        if !self.detector_release_ms.is_finite()
            || self.detector_release_ms < 5.0
            || self.detector_release_ms > 10000.0
        {
            return Err(LoudnessEqError::InvalidReleaseMs);
        }
        if !self.coeff_smoothing_ms.is_finite()
            || self.coeff_smoothing_ms < 0.0
            || self.coeff_smoothing_ms > 2000.0
        {
            return Err(LoudnessEqError::InvalidSmoothingMs);
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(LoudnessEqError::InvalidDryWetMix);
        }
        if !self.subsonic_cutoff_hz.is_finite()
            || self.subsonic_cutoff_hz < 10.0
            || self.subsonic_cutoff_hz > 60.0
        {
            return Err(LoudnessEqError::InvalidSubsonicCutoff);
        }
        Ok(())
    }
}

fn iso226_spl_at_table_index(index: usize, phon: f64, standard: ContourStandard) -> f64 {
    let base_alpha = ISO226_ALPHA_F[index];
    let alpha = match standard {
        ContourStandard::FletcherMunsonClassic => {
            clamp_f64(base_alpha + FLETCHER_MUNSON_ALPHA_OFFSET[index], 0.20, 0.60)
        }
        ContourStandard::Iso226FreeField | ContourStandard::Iso226DiffuseField => base_alpha,
    };
    let lu = ISO226_LU_DB[index];
    let tf = ISO226_TF_DB[index];
    let term_loudness = 4.47e-3 * (pow10_f64(0.025 * phon) - 1.15);
    let term_threshold = pow_f64(0.4 * pow10_f64((tf + lu) * 0.1 - 9.0), alpha);
    let af = max_f64(term_loudness + term_threshold, 1.0e-18);
    let spl = (10.0 / alpha) * log10_f64(af) - lu + 94.0;
    match standard {
        ContourStandard::Iso226DiffuseField => spl + DIFFUSE_FIELD_DELTA_DB[index],
        ContourStandard::Iso226FreeField | ContourStandard::FletcherMunsonClassic => spl,
    }
}

pub fn iso226_equal_loudness_spl_db(
    freq_hz: f64,
    phon: f64,
    standard: ContourStandard,
) -> Result<f64, LoudnessEqError> {
    if !freq_hz.is_finite() || freq_hz < MIN_FREQ_HZ || freq_hz > MAX_FREQ_HZ {
        return Err(LoudnessEqError::InvalidFrequencyQuery);
    }
    if !phon.is_finite() || phon < 0.0 || phon > 100.0 {
        return Err(LoudnessEqError::InvalidPhonLevel);
    }
    if freq_hz <= ISO226_FREQS_HZ[0] {
        return Ok(iso226_spl_at_table_index(0, phon, standard));
    }
    let last = ISO226_POINT_COUNT - 1;
    if freq_hz >= ISO226_FREQS_HZ[last] {
        let spl_prev = iso226_spl_at_table_index(last - 1, phon, standard);
        let spl_last = iso226_spl_at_table_index(last, phon, standard);
        let log_span = log10_f64(ISO226_FREQS_HZ[last]) - log10_f64(ISO226_FREQS_HZ[last - 1]);
        let log_ext = log10_f64(freq_hz) - log10_f64(ISO226_FREQS_HZ[last]);
        let slope = clamp_f64((spl_last - spl_prev) / log_span, -24.0, 24.0);
        return Ok(spl_last + slope * log_ext * 0.5);
    }
    let mut lo = 0usize;
    let mut hi = last;
    while lo + 1 < hi {
        let mid = (lo + hi) / 2;
        if ISO226_FREQS_HZ[mid] <= freq_hz {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let f0 = ISO226_FREQS_HZ[lo];
    let f1 = ISO226_FREQS_HZ[hi];
    let t = (log10_f64(freq_hz) - log10_f64(f0)) / (log10_f64(f1) - log10_f64(f0));
    let y0 = iso226_spl_at_table_index(lo, phon, standard);
    let y1 = iso226_spl_at_table_index(hi, phon, standard);
    Ok(y0 + t * (y1 - y0))
}

pub fn compute_differential_compensation_db(
    freq_hz: f64,
    reference_spl_db: f64,
    current_spl_db: f64,
    standard: ContourStandard,
    compensation_amount: f64,
    max_boost_db: f64,
    max_cut_db: f64,
) -> Result<f64, LoudnessEqError> {
    if !reference_spl_db.is_finite()
        || reference_spl_db < MIN_SPL_DB
        || reference_spl_db > MAX_SPL_DB
    {
        return Err(LoudnessEqError::InvalidReferenceSpl);
    }
    if !current_spl_db.is_finite() || current_spl_db < MIN_SPL_DB || current_spl_db > MAX_SPL_DB {
        return Err(LoudnessEqError::InvalidCurrentSpl);
    }
    if !compensation_amount.is_finite() || compensation_amount < 0.0 || compensation_amount > 1.0 {
        return Err(LoudnessEqError::InvalidCompensationAmount);
    }
    if !max_boost_db.is_finite() || max_boost_db < 0.0 || max_boost_db > 24.0 {
        return Err(LoudnessEqError::InvalidBoostLimit);
    }
    if !max_cut_db.is_finite() || max_cut_db < 0.0 || max_cut_db > 24.0 {
        return Err(LoudnessEqError::InvalidCutLimit);
    }
    let ref_phon = clamp_f64(reference_spl_db, 0.0, 100.0);
    let cur_phon = clamp_f64(current_spl_db, 0.0, 100.0);
    let spl_f_cur = iso226_equal_loudness_spl_db(freq_hz, cur_phon, standard)?;
    let spl_1k_cur = iso226_equal_loudness_spl_db(REF_FREQ_1KHZ, cur_phon, standard)?;
    let spl_f_ref = iso226_equal_loudness_spl_db(freq_hz, ref_phon, standard)?;
    let spl_1k_ref = iso226_equal_loudness_spl_db(REF_FREQ_1KHZ, ref_phon, standard)?;
    let raw_delta = (spl_f_cur - spl_1k_cur) - (spl_f_ref - spl_1k_ref);
    let scaled = raw_delta * compensation_amount;
    Ok(clamp_f64(scaled, -max_cut_db, max_boost_db))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn design_low_shelf(sample_rate_hz: f64, freq_hz: f64, slope: f64, gain_db: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-5 {
            return Self::identity();
        }
        let nyquist = sample_rate_hz * 0.49;
        let fc = clamp_f64(freq_hz, 10.0, nyquist);
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TWO_PI_F64 * fc / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let s = max_f64(slope, 0.1);
        let inner = max_f64((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0, 1.0e-6);
        let alpha = 0.5 * sin_w0 * sqrt_f64(inner);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    pub fn design_high_shelf(sample_rate_hz: f64, freq_hz: f64, slope: f64, gain_db: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-5 {
            return Self::identity();
        }
        let nyquist = sample_rate_hz * 0.49;
        let fc = clamp_f64(freq_hz, 10.0, nyquist);
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TWO_PI_F64 * fc / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let s = max_f64(slope, 0.1);
        let inner = max_f64((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0, 1.0e-6);
        let alpha = 0.5 * sin_w0 * sqrt_f64(inner);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    pub fn design_peaking(sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-5 {
            return Self::identity();
        }
        let nyquist = sample_rate_hz * 0.49;
        let fc = clamp_f64(freq_hz, 10.0, nyquist);
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TWO_PI_F64 * fc / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 / (2.0 * max_f64(q, 0.1));
        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    pub fn design_butterworth_hpf(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let nyquist = sample_rate_hz * 0.45;
        let fc = clamp_f64(cutoff_hz, 5.0, nyquist);
        let w0 = TWO_PI_F64 * fc / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 / 1.4142135623730951;
        let b0 = (1.0 + cos_w0) * 0.5;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    pub fn magnitude_db(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let w = TWO_PI_F64 * freq_hz / sample_rate_hz;
        let cos_w = cos_f64(w);
        let sin_w = sin_f64(w);
        let cos_2w = 2.0 * cos_w * cos_w - 1.0;
        let sin_2w = 2.0 * sin_w * cos_w;
        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -(self.b1 * sin_w + self.b2 * sin_2w);
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -(self.a1 * sin_w + self.a2 * sin_2w);
        let num_mag_sq = num_re * num_re + num_im * num_im;
        let den_mag_sq = max_f64(den_re * den_re + den_im * den_im, 1.0e-24);
        10.0 * log10_f64(max_f64(num_mag_sq / den_mag_sq, 1.0e-24))
    }

    fn lerp_towards(&mut self, target: &Self, one_minus_alpha: f64) {
        self.b0 += (target.b0 - self.b0) * one_minus_alpha;
        self.b1 += (target.b1 - self.b1) * one_minus_alpha;
        self.b2 += (target.b2 - self.b2) * one_minus_alpha;
        self.a1 += (target.a1 - self.a1) * one_minus_alpha;
        self.a2 += (target.a2 - self.a2) * one_minus_alpha;
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn process(&mut self, x: f64, c: &BiquadCoeffs) -> f64 {
        let y = c.b0 * x + self.z1;
        self.z1 = sanitize_denormal(c.b1 * x - c.a1 * y + self.z2);
        self.z2 = sanitize_denormal(c.b2 * x - c.a2 * y);
        y
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FittedContourEq {
    pub band_gains_db: [f64; EQ_BAND_COUNT],
    pub stages: [BiquadCoeffs; TOTAL_STAGE_COUNT],
    pub trim_gain_db: f64,
    pub fit_rms_error_db: f64,
    pub fit_max_error_db: f64,
    pub low_band_net_db: f64,
    pub high_band_net_db: f64,
}

fn design_contour_stage(band_idx: usize, sample_rate_hz: f64, gain_db: f64) -> BiquadCoeffs {
    let freq = BAND_FREQS_HZ[band_idx];
    let q_or_s = BAND_Q_OR_SLOPE[band_idx];
    match band_idx {
        0 => BiquadCoeffs::design_low_shelf(sample_rate_hz, freq, q_or_s, gain_db),
        4 => BiquadCoeffs::design_high_shelf(sample_rate_hz, freq, q_or_s, gain_db),
        _ => BiquadCoeffs::design_peaking(sample_rate_hz, freq, q_or_s, gain_db),
    }
}

fn evaluate_cascade_db(stages: &[BiquadCoeffs; EQ_BAND_COUNT], freq_hz: f64, sr: f64) -> f64 {
    let mut total = 0.0;
    let mut idx = 0usize;
    while idx < EQ_BAND_COUNT {
        total += stages[idx].magnitude_db(freq_hz, sr);
        idx += 1;
    }
    total
}

fn weighted_squared_error(
    stages: &[BiquadCoeffs; EQ_BAND_COUNT],
    targets: &[f64; ISO226_POINT_COUNT],
    sr: f64,
) -> (f64, f64) {
    let mut w_sum = 0.0;
    let mut err_sq_sum = 0.0;
    let mut max_abs_err = 0.0;
    let mut i = 0usize;
    while i < ISO226_POINT_COUNT {
        let freq = ISO226_FREQS_HZ[i];
        if freq < sr * 0.45 {
            let pred = evaluate_cascade_db(stages, freq, sr);
            let err = pred - targets[i];
            let abs_err = abs_f64(err);
            if abs_err > max_abs_err {
                max_abs_err = abs_err;
            }
            let w = FIT_WEIGHTS[i];
            err_sq_sum += w * err * err;
            w_sum += w;
        }
        i += 1;
    }
    let rms = if w_sum > 0.0 {
        sqrt_f64(err_sq_sum / w_sum)
    } else {
        0.0
    };
    (rms, max_abs_err)
}

pub fn fit_iso226_contour_eq(
    config: &LoudnessContourConfig,
    effective_spl_db: f64,
) -> Result<FittedContourEq, LoudnessEqError> {
    config.validate()?;
    let clamped_spl = clamp_f64(effective_spl_db, MIN_SPL_DB, MAX_SPL_DB);
    let mut targets = [0.0f64; ISO226_POINT_COUNT];
    let mut i = 0usize;
    while i < ISO226_POINT_COUNT {
        targets[i] = compute_differential_compensation_db(
            ISO226_FREQS_HZ[i],
            config.reference_spl_db,
            clamped_spl,
            config.standard,
            config.compensation_amount,
            config.max_boost_db,
            config.max_cut_db,
        )?;
        i += 1;
    }

    let mut gains = [0.0f64; EQ_BAND_COUNT];
    let mut eq_stages = [BiquadCoeffs::identity(); EQ_BAND_COUNT];
    let max_spl_diff = abs_f64(clamped_spl - config.reference_spl_db);

    if max_spl_diff >= 1.0e-4 && config.compensation_amount >= 1.0e-4 {
        let mut b = 0usize;
        while b < EQ_BAND_COUNT {
            let anchor_target = compute_differential_compensation_db(
                BAND_FREQS_HZ[b],
                config.reference_spl_db,
                clamped_spl,
                config.standard,
                config.compensation_amount,
                config.max_boost_db,
                config.max_cut_db,
            )?;
            let init_scale = match b {
                0 => 0.72,
                1 => 0.45,
                2 => 0.35,
                3 => 0.80,
                _ => 0.78,
            };
            gains[b] = clamp_f64(
                anchor_target * init_scale,
                -config.max_cut_db,
                config.max_boost_db,
            );
            eq_stages[b] = design_contour_stage(b, config.sample_rate_hz, gains[b]);
            b += 1;
        }

        let step_schedule = [2.0, 0.8, 0.25];
        let mut pass = 0usize;
        while pass < step_schedule.len() {
            let step = step_schedule[pass];
            let mut band = 0usize;
            while band < EQ_BAND_COUNT {
                let (mut best_rms, _) =
                    weighted_squared_error(&eq_stages, &targets, config.sample_rate_hz);
                let mut best_gain = gains[band];
                let mut dir_idx = 0usize;
                while dir_idx < 2 {
                    let sign = if dir_idx == 0 { 1.0 } else { -1.0 };
                    let mut iter = 0usize;
                    while iter < 4 {
                        let candidate = clamp_f64(
                            best_gain + sign * step,
                            -config.max_cut_db,
                            config.max_boost_db,
                        );
                        if abs_f64(candidate - best_gain) < 1.0e-6 {
                            break;
                        }
                        let saved = eq_stages[band];
                        eq_stages[band] =
                            design_contour_stage(band, config.sample_rate_hz, candidate);
                        let (cand_rms, _) =
                            weighted_squared_error(&eq_stages, &targets, config.sample_rate_hz);
                        if cand_rms + 1.0e-5 < best_rms {
                            best_rms = cand_rms;
                            best_gain = candidate;
                        } else {
                            eq_stages[band] = saved;
                            break;
                        }
                        iter += 1;
                    }
                    dir_idx += 1;
                }
                gains[band] = best_gain;
                eq_stages[band] = design_contour_stage(band, config.sample_rate_hz, best_gain);
                band += 1;
            }
            pass += 1;
        }
    }

    let (fit_rms_error_db, fit_max_error_db) =
        weighted_squared_error(&eq_stages, &targets, config.sample_rate_hz);

    let gain_at_1k = evaluate_cascade_db(&eq_stages, REF_FREQ_1KHZ, config.sample_rate_hz);
    let mut peak_curve_db = 0.0f64;
    let mut k = 0usize;
    while k < ISO226_POINT_COUNT {
        let freq = ISO226_FREQS_HZ[k];
        if freq < config.sample_rate_hz * 0.45 {
            let resp = evaluate_cascade_db(&eq_stages, freq, config.sample_rate_hz);
            if resp > peak_curve_db {
                peak_curve_db = resp;
            }
        }
        k += 1;
    }

    let trim_gain_db = match config.headroom_mode {
        AutoHeadroomMode::Off => 0.0,
        AutoHeadroomMode::LoudnessMatched1kHz => -gain_at_1k,
        AutoHeadroomMode::PeakCurveTrim => -max_f64(peak_curve_db, 0.0),
    };

    let low_band_net_db =
        evaluate_cascade_db(&eq_stages, 50.0, config.sample_rate_hz) + trim_gain_db;
    let high_band_net_db =
        evaluate_cascade_db(&eq_stages, 10000.0, config.sample_rate_hz) + trim_gain_db;

    let hpf_stage = if config.subsonic_protect_enabled {
        BiquadCoeffs::design_butterworth_hpf(config.sample_rate_hz, config.subsonic_cutoff_hz)
    } else {
        BiquadCoeffs::identity()
    };

    let stages = [
        eq_stages[0],
        eq_stages[1],
        eq_stages[2],
        eq_stages[3],
        eq_stages[4],
        hpf_stage,
    ];

    Ok(FittedContourEq {
        band_gains_db: gains,
        stages,
        trim_gain_db,
        fit_rms_error_db,
        fit_max_error_db,
        low_band_net_db,
        high_band_net_db,
    })
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LoudnessEqTelemetry {
    pub reference_spl_db: f64,
    pub estimated_spl_db: f64,
    pub detected_program_dbfs: f64,
    pub band_gains_db: [f64; EQ_BAND_COUNT],
    pub trim_gain_db: f64,
    pub low_band_net_db: f64,
    pub high_band_net_db: f64,
    pub fit_rms_error_db: f64,
    pub fit_max_error_db: f64,
    pub sanitized_non_finite_count: u64,
    pub processed_frames: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct MonoLoudnessContourEq {
    config: LoudnessContourConfig,
    current_stages: [BiquadCoeffs; TOTAL_STAGE_COUNT],
    target_stages: [BiquadCoeffs; TOTAL_STAGE_COUNT],
    states: [BiquadState; TOTAL_STAGE_COUNT],
    current_trim_linear: f64,
    target_trim_linear: f64,
    current_wet_mix: f64,
    target_wet_mix: f64,
    rms_energy_sq: f64,
    estimated_spl_db: f64,
    last_fitted_spl_db: f64,
    attack_coeff: f64,
    release_coeff: f64,
    smooth_one_minus_alpha: f64,
    control_hop_samples: u32,
    control_counter: u32,
    last_fit: FittedContourEq,
    sanitized_non_finite_count: u64,
    processed_frames: u64,
}

impl MonoLoudnessContourEq {
    pub fn new(config: LoudnessContourConfig) -> Result<Self, LoudnessEqError> {
        config.validate()?;
        let initial_spl = config.current_monitor_spl_db;
        let fitted = fit_iso226_contour_eq(&config, initial_spl)?;
        let trim_lin = db_to_linear(fitted.trim_gain_db);
        let wet = if config.bypass {
            0.0
        } else {
            config.dry_wet_mix
        };
        let attack_coeff = tau_ms_to_coeff(config.detector_attack_ms, config.sample_rate_hz);
        let release_coeff = tau_ms_to_coeff(config.detector_release_ms, config.sample_rate_hz);
        let smooth_alpha = tau_ms_to_coeff(config.coeff_smoothing_ms, config.sample_rate_hz);
        let smooth_one_minus_alpha = if config.coeff_smoothing_ms <= 0.0 {
            1.0
        } else {
            1.0 - smooth_alpha
        };
        let hop = max_f64(config.sample_rate_hz * 0.002, 16.0) as u32;
        let initial_rms = db_to_linear(config.reference_dbfs_at_cal_spl);
        Ok(Self {
            config,
            current_stages: fitted.stages,
            target_stages: fitted.stages,
            states: [BiquadState::zero(); TOTAL_STAGE_COUNT],
            current_trim_linear: trim_lin,
            target_trim_linear: trim_lin,
            current_wet_mix: wet,
            target_wet_mix: wet,
            rms_energy_sq: initial_rms * initial_rms,
            estimated_spl_db: initial_spl,
            last_fitted_spl_db: initial_spl,
            attack_coeff,
            release_coeff,
            smooth_one_minus_alpha,
            control_hop_samples: hop,
            control_counter: 0,
            last_fit: fitted,
            sanitized_non_finite_count: 0,
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> LoudnessContourConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.states = [BiquadState::zero(); TOTAL_STAGE_COUNT];
        let initial_rms = db_to_linear(self.config.reference_dbfs_at_cal_spl);
        self.rms_energy_sq = initial_rms * initial_rms;
        self.control_counter = 0;
        self.sanitized_non_finite_count = 0;
        self.processed_frames = 0;
        self.current_stages = self.target_stages;
        self.current_trim_linear = self.target_trim_linear;
        self.current_wet_mix = self.target_wet_mix;
    }

    pub fn update_config(&mut self, config: LoudnessContourConfig) -> Result<(), LoudnessEqError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;
        self.config = config;
        self.attack_coeff = tau_ms_to_coeff(config.detector_attack_ms, config.sample_rate_hz);
        self.release_coeff = tau_ms_to_coeff(config.detector_release_ms, config.sample_rate_hz);
        let smooth_alpha = tau_ms_to_coeff(config.coeff_smoothing_ms, config.sample_rate_hz);
        self.smooth_one_minus_alpha = if config.coeff_smoothing_ms <= 0.0 {
            1.0
        } else {
            1.0 - smooth_alpha
        };
        self.control_hop_samples = max_f64(config.sample_rate_hz * 0.002, 16.0) as u32;
        self.target_wet_mix = if config.bypass {
            0.0
        } else {
            config.dry_wet_mix
        };
        let eff_spl = self.compute_effective_spl();
        let fitted = fit_iso226_contour_eq(&self.config, eff_spl)?;
        self.target_stages = fitted.stages;
        self.target_trim_linear = db_to_linear(fitted.trim_gain_db);
        self.last_fit = fitted;
        self.estimated_spl_db = eff_spl;
        self.last_fitted_spl_db = eff_spl;
        if sr_changed {
            self.current_stages = self.target_stages;
            self.current_trim_linear = self.target_trim_linear;
            self.states = [BiquadState::zero(); TOTAL_STAGE_COUNT];
        }
        Ok(())
    }

    pub fn set_current_monitor_spl(&mut self, spl_db: f64) -> Result<(), LoudnessEqError> {
        let mut next = self.config;
        next.current_monitor_spl_db = spl_db;
        self.update_config(next)
    }

    pub fn set_compensation_amount(&mut self, amount: f64) -> Result<(), LoudnessEqError> {
        let mut next = self.config;
        next.compensation_amount = amount;
        self.update_config(next)
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
        self.target_wet_mix = if bypass { 0.0 } else { self.config.dry_wet_mix };
    }

    fn compute_effective_spl(&self) -> f64 {
        let rms_lin = sqrt_f64(max_f64(self.rms_energy_sq, 1.0e-18));
        let prog_dbfs = linear_to_db(rms_lin);
        let prog_spl =
            self.config.reference_spl_db + (prog_dbfs - self.config.reference_dbfs_at_cal_spl);
        let raw = match self.config.monitoring_mode {
            MonitoringMode::ManualMonitorSpl => self.config.current_monitor_spl_db,
            MonitoringMode::DynamicProgramRms => prog_spl,
            MonitoringMode::HybridMonitorAndProgram => {
                let w = self.config.hybrid_program_weight;
                (1.0 - w) * self.config.current_monitor_spl_db + w * prog_spl
            }
        };
        clamp_f64(raw, MIN_SPL_DB, MAX_SPL_DB)
    }

    fn update_detector_and_targets(&mut self, sample_sq: f64) {
        let coeff = if sample_sq > self.rms_energy_sq {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.rms_energy_sq =
            sanitize_denormal(coeff * self.rms_energy_sq + (1.0 - coeff) * sample_sq);
        self.control_counter += 1;
        if self.control_counter >= self.control_hop_samples {
            self.control_counter = 0;
            if self.config.monitoring_mode != MonitoringMode::ManualMonitorSpl {
                let next_spl = self.compute_effective_spl();
                self.estimated_spl_db = next_spl;
                if abs_f64(next_spl - self.last_fitted_spl_db) >= 0.25 {
                    if let Ok(fitted) = fit_iso226_contour_eq(&self.config, next_spl) {
                        self.target_stages = fitted.stages;
                        self.target_trim_linear = db_to_linear(fitted.trim_gain_db);
                        self.last_fit = fitted;
                        self.last_fitted_spl_db = next_spl;
                    }
                }
            }
        }
    }

    fn smooth_parameters(&mut self) {
        let step = self.smooth_one_minus_alpha;
        let mut idx = 0usize;
        while idx < TOTAL_STAGE_COUNT {
            self.current_stages[idx].lerp_towards(&self.target_stages[idx], step);
            idx += 1;
        }
        self.current_trim_linear += (self.target_trim_linear - self.current_trim_linear) * step;
        self.current_wet_mix += (self.target_wet_mix - self.current_wet_mix) * step;
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let clean = if input.is_finite() {
            input
        } else {
            self.sanitized_non_finite_count += 1;
            0.0
        };
        self.update_detector_and_targets(clean * clean);
        self.smooth_parameters();
        let mut wet = clean;
        let mut idx = 0usize;
        while idx < TOTAL_STAGE_COUNT {
            wet = self.states[idx].process(wet, &self.current_stages[idx]);
            idx += 1;
        }
        wet *= self.current_trim_linear;
        let mix = self.current_wet_mix;
        self.processed_frames += 1;
        clean * (1.0 - mix) + wet * mix
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) {
        let mut i = 0usize;
        while i < buffer.len() {
            buffer[i] = self.process_sample(buffer[i]);
            i += 1;
        }
    }

    pub fn process_block_strict(&mut self, buffer: &mut [f64]) -> Result<(), LoudnessEqError> {
        let mut i = 0usize;
        while i < buffer.len() {
            if !buffer[i].is_finite() {
                return Err(LoudnessEqError::NonFiniteAudioInput);
            }
            i += 1;
        }
        self.process_block_in_place(buffer);
        Ok(())
    }

    pub fn current_magnitude_response_db(&self, freq_hz: f64) -> Result<f64, LoudnessEqError> {
        if !freq_hz.is_finite() || freq_hz < MIN_FREQ_HZ || freq_hz > MAX_FREQ_HZ {
            return Err(LoudnessEqError::InvalidFrequencyQuery);
        }
        let mut db = linear_to_db(self.current_trim_linear);
        let mut idx = 0usize;
        while idx < TOTAL_STAGE_COUNT {
            db += self.current_stages[idx].magnitude_db(freq_hz, self.config.sample_rate_hz);
            idx += 1;
        }
        Ok(db)
    }

    pub fn telemetry(&self) -> LoudnessEqTelemetry {
        let rms_lin = sqrt_f64(max_f64(self.rms_energy_sq, 1.0e-18));
        LoudnessEqTelemetry {
            reference_spl_db: self.config.reference_spl_db,
            estimated_spl_db: self.estimated_spl_db,
            detected_program_dbfs: linear_to_db(rms_lin),
            band_gains_db: self.last_fit.band_gains_db,
            trim_gain_db: self.last_fit.trim_gain_db,
            low_band_net_db: self.last_fit.low_band_net_db,
            high_band_net_db: self.last_fit.high_band_net_db,
            fit_rms_error_db: self.last_fit.fit_rms_error_db,
            fit_max_error_db: self.last_fit.fit_max_error_db,
            sanitized_non_finite_count: self.sanitized_non_finite_count,
            processed_frames: self.processed_frames,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StereoLoudnessContourEq {
    config: LoudnessContourConfig,
    current_stages: [BiquadCoeffs; TOTAL_STAGE_COUNT],
    target_stages: [BiquadCoeffs; TOTAL_STAGE_COUNT],
    left_states: [BiquadState; TOTAL_STAGE_COUNT],
    right_states: [BiquadState; TOTAL_STAGE_COUNT],
    current_trim_linear: f64,
    target_trim_linear: f64,
    current_wet_mix: f64,
    target_wet_mix: f64,
    rms_energy_sq: f64,
    estimated_spl_db: f64,
    last_fitted_spl_db: f64,
    attack_coeff: f64,
    release_coeff: f64,
    smooth_one_minus_alpha: f64,
    control_hop_samples: u32,
    control_counter: u32,
    last_fit: FittedContourEq,
    sanitized_non_finite_count: u64,
    processed_frames: u64,
}

impl StereoLoudnessContourEq {
    pub fn new(config: LoudnessContourConfig) -> Result<Self, LoudnessEqError> {
        config.validate()?;
        let initial_spl = config.current_monitor_spl_db;
        let fitted = fit_iso226_contour_eq(&config, initial_spl)?;
        let trim_lin = db_to_linear(fitted.trim_gain_db);
        let wet = if config.bypass {
            0.0
        } else {
            config.dry_wet_mix
        };
        let attack_coeff = tau_ms_to_coeff(config.detector_attack_ms, config.sample_rate_hz);
        let release_coeff = tau_ms_to_coeff(config.detector_release_ms, config.sample_rate_hz);
        let smooth_alpha = tau_ms_to_coeff(config.coeff_smoothing_ms, config.sample_rate_hz);
        let smooth_one_minus_alpha = if config.coeff_smoothing_ms <= 0.0 {
            1.0
        } else {
            1.0 - smooth_alpha
        };
        let hop = max_f64(config.sample_rate_hz * 0.002, 16.0) as u32;
        let initial_rms = db_to_linear(config.reference_dbfs_at_cal_spl);
        Ok(Self {
            config,
            current_stages: fitted.stages,
            target_stages: fitted.stages,
            left_states: [BiquadState::zero(); TOTAL_STAGE_COUNT],
            right_states: [BiquadState::zero(); TOTAL_STAGE_COUNT],
            current_trim_linear: trim_lin,
            target_trim_linear: trim_lin,
            current_wet_mix: wet,
            target_wet_mix: wet,
            rms_energy_sq: initial_rms * initial_rms,
            estimated_spl_db: initial_spl,
            last_fitted_spl_db: initial_spl,
            attack_coeff,
            release_coeff,
            smooth_one_minus_alpha,
            control_hop_samples: hop,
            control_counter: 0,
            last_fit: fitted,
            sanitized_non_finite_count: 0,
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> LoudnessContourConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.left_states = [BiquadState::zero(); TOTAL_STAGE_COUNT];
        self.right_states = [BiquadState::zero(); TOTAL_STAGE_COUNT];
        let initial_rms = db_to_linear(self.config.reference_dbfs_at_cal_spl);
        self.rms_energy_sq = initial_rms * initial_rms;
        self.control_counter = 0;
        self.sanitized_non_finite_count = 0;
        self.processed_frames = 0;
        self.current_stages = self.target_stages;
        self.current_trim_linear = self.target_trim_linear;
        self.current_wet_mix = self.target_wet_mix;
    }

    pub fn update_config(&mut self, config: LoudnessContourConfig) -> Result<(), LoudnessEqError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;
        self.config = config;
        self.attack_coeff = tau_ms_to_coeff(config.detector_attack_ms, config.sample_rate_hz);
        self.release_coeff = tau_ms_to_coeff(config.detector_release_ms, config.sample_rate_hz);
        let smooth_alpha = tau_ms_to_coeff(config.coeff_smoothing_ms, config.sample_rate_hz);
        self.smooth_one_minus_alpha = if config.coeff_smoothing_ms <= 0.0 {
            1.0
        } else {
            1.0 - smooth_alpha
        };
        self.control_hop_samples = max_f64(config.sample_rate_hz * 0.002, 16.0) as u32;
        self.target_wet_mix = if config.bypass {
            0.0
        } else {
            config.dry_wet_mix
        };
        let eff_spl = self.compute_effective_spl();
        let fitted = fit_iso226_contour_eq(&self.config, eff_spl)?;
        self.target_stages = fitted.stages;
        self.target_trim_linear = db_to_linear(fitted.trim_gain_db);
        self.last_fit = fitted;
        self.estimated_spl_db = eff_spl;
        self.last_fitted_spl_db = eff_spl;
        if sr_changed {
            self.current_stages = self.target_stages;
            self.current_trim_linear = self.target_trim_linear;
            self.left_states = [BiquadState::zero(); TOTAL_STAGE_COUNT];
            self.right_states = [BiquadState::zero(); TOTAL_STAGE_COUNT];
        }
        Ok(())
    }

    fn compute_effective_spl(&self) -> f64 {
        let rms_lin = sqrt_f64(max_f64(self.rms_energy_sq, 1.0e-18));
        let prog_dbfs = linear_to_db(rms_lin);
        let prog_spl =
            self.config.reference_spl_db + (prog_dbfs - self.config.reference_dbfs_at_cal_spl);
        let raw = match self.config.monitoring_mode {
            MonitoringMode::ManualMonitorSpl => self.config.current_monitor_spl_db,
            MonitoringMode::DynamicProgramRms => prog_spl,
            MonitoringMode::HybridMonitorAndProgram => {
                let w = self.config.hybrid_program_weight;
                (1.0 - w) * self.config.current_monitor_spl_db + w * prog_spl
            }
        };
        clamp_f64(raw, MIN_SPL_DB, MAX_SPL_DB)
    }

    fn update_detector_and_targets(&mut self, stereo_energy_sq: f64) {
        let coeff = if stereo_energy_sq > self.rms_energy_sq {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.rms_energy_sq =
            sanitize_denormal(coeff * self.rms_energy_sq + (1.0 - coeff) * stereo_energy_sq);
        self.control_counter += 1;
        if self.control_counter >= self.control_hop_samples {
            self.control_counter = 0;
            if self.config.monitoring_mode != MonitoringMode::ManualMonitorSpl {
                let next_spl = self.compute_effective_spl();
                self.estimated_spl_db = next_spl;
                if abs_f64(next_spl - self.last_fitted_spl_db) >= 0.25 {
                    if let Ok(fitted) = fit_iso226_contour_eq(&self.config, next_spl) {
                        self.target_stages = fitted.stages;
                        self.target_trim_linear = db_to_linear(fitted.trim_gain_db);
                        self.last_fit = fitted;
                        self.last_fitted_spl_db = next_spl;
                    }
                }
            }
        }
    }

    fn smooth_parameters(&mut self) {
        let step = self.smooth_one_minus_alpha;
        let mut idx = 0usize;
        while idx < TOTAL_STAGE_COUNT {
            self.current_stages[idx].lerp_towards(&self.target_stages[idx], step);
            idx += 1;
        }
        self.current_trim_linear += (self.target_trim_linear - self.current_trim_linear) * step;
        self.current_wet_mix += (self.target_wet_mix - self.current_wet_mix) * step;
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let clean_l = if left.is_finite() {
            left
        } else {
            self.sanitized_non_finite_count += 1;
            0.0
        };
        let clean_r = if right.is_finite() {
            right
        } else {
            self.sanitized_non_finite_count += 1;
            0.0
        };
        let stereo_sq = 0.5 * (clean_l * clean_l + clean_r * clean_r);
        self.update_detector_and_targets(stereo_sq);
        self.smooth_parameters();
        let mut wet_l = clean_l;
        let mut wet_r = clean_r;
        let mut idx = 0usize;
        while idx < TOTAL_STAGE_COUNT {
            let coeffs = &self.current_stages[idx];
            wet_l = self.left_states[idx].process(wet_l, coeffs);
            wet_r = self.right_states[idx].process(wet_r, coeffs);
            idx += 1;
        }
        wet_l *= self.current_trim_linear;
        wet_r *= self.current_trim_linear;
        let mix = self.current_wet_mix;
        self.processed_frames += 1;
        (
            clean_l * (1.0 - mix) + wet_l * mix,
            clean_r * (1.0 - mix) + wet_r * mix,
        )
    }

    pub fn process_stereo_block_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), LoudnessEqError> {
        if left.len() != right.len() {
            return Err(LoudnessEqError::MismatchedChannelLength);
        }
        let mut i = 0usize;
        while i < left.len() {
            let (out_l, out_r) = self.process_frame(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> LoudnessEqTelemetry {
        let rms_lin = sqrt_f64(max_f64(self.rms_energy_sq, 1.0e-18));
        LoudnessEqTelemetry {
            reference_spl_db: self.config.reference_spl_db,
            estimated_spl_db: self.estimated_spl_db,
            detected_program_dbfs: linear_to_db(rms_lin),
            band_gains_db: self.last_fit.band_gains_db,
            trim_gain_db: self.last_fit.trim_gain_db,
            low_band_net_db: self.last_fit.low_band_net_db,
            high_band_net_db: self.last_fit.high_band_net_db,
            fit_rms_error_db: self.last_fit.fit_rms_error_db,
            fit_max_error_db: self.last_fit.fit_max_error_db,
            sanitized_non_finite_count: self.sanitized_non_finite_count,
            processed_frames: self.processed_frames,
        }
    }
}

pub fn sample_iso226_table_frequencies() -> [f64; ISO226_POINT_COUNT] {
    ISO226_FREQS_HZ
}

pub fn sample_compensation_curve(
    config: &LoudnessContourConfig,
    effective_spl_db: f64,
) -> Result<[f64; ISO226_POINT_COUNT], LoudnessEqError> {
    config.validate()?;
    let mut curve = [0.0f64; ISO226_POINT_COUNT];
    let mut i = 0usize;
    while i < ISO226_POINT_COUNT {
        curve[i] = compute_differential_compensation_db(
            ISO226_FREQS_HZ[i],
            config.reference_spl_db,
            effective_spl_db,
            config.standard,
            config.compensation_amount,
            config.max_boost_db,
            config.max_cut_db,
        )?;
        i += 1;
    }
    Ok(curve)
}

pub fn compute_curve_fingerprint_fnv1a64(values: &[f64]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    let mut i = 0usize;
    while i < values.len() {
        let quantized = (values[i] * 1000.0) as i64;
        let bytes = quantized.to_le_bytes();
        let mut b = 0usize;
        while b < bytes.len() {
            hash ^= bytes[b] as u64;
            hash = hash.wrapping_mul(0x00000100000001b3);
            b += 1;
        }
        i += 1;
    }
    hash
}

#[cfg(test)]
mod tests;
