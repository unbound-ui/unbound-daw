#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = 3.14159265358979323846;
const TAU: f64 = 6.28318530717958647692;
const LN_2: f64 = 0.69314718055994530942;
const LN_10: f64 = 2.30258509299404568402;
const INV_LN_2: f64 = 1.44269504088896340736;
const INV_LN_10: f64 = 0.43429448190325182765;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const MIN_LINEAR_LEVEL: f64 = 1.0e-9;
const FLOOR_DB: f64 = -180.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_FREQ_HZ: f64 = 10.0;
const MIN_Q_FACTOR: f64 = 0.1;
const MAX_Q_FACTOR: f64 = 32.0;
const MIN_THRESHOLD_DB: f64 = -96.0;
const MAX_THRESHOLD_DB: f64 = 24.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 100.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 48.0;
const MAX_ABS_GAIN_DB: f64 = 36.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_HOLD_MS: f64 = 0.0;
const MAX_HOLD_MS: f64 = 1_000.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 5_000.0;
const MIN_RMS_WINDOW_MS: f64 = 0.1;
const MAX_RMS_WINDOW_MS: f64 = 250.0;
const MAX_SIDECHAIN_GAIN_DB: f64 = 24.0;
const MIN_SIDECHAIN_GAIN_DB: f64 = -24.0;

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR || !x.is_finite() {
        0.0
    } else {
        x
    }
}

#[inline]
fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000 >> 1));
    let mut i = 0;
    while i < 6 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

#[inline]
fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() { f64::MAX } else { 0.0 };
    }
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::MAX;
    }
    let scaled = x * INV_LN_2;
    let mut k = scaled as i64;
    if scaled < 0.0 && (k as f64) != scaled {
        k -= 1;
    }
    let mut r = x - (k as f64) * LN_2;
    if r > 0.5 * LN_2 {
        r -= LN_2;
        k += 1;
    }
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(exp_bits)
}

#[inline]
fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return FLOOR_DB * LN_10 * 0.05;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64;
    let k = exp_raw - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut adjust = k as f64;
    if m > 1.4142135623730951 {
        m *= 0.5;
        adjust += 1.0;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 1;
    while n <= 12 {
        term *= y2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    adjust * LN_2 + 2.0 * sum
}

#[inline]
fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN_10
}

#[inline]
fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

#[inline]
fn sin_cos_f64(angle: f64) -> (f64, f64) {
    if !angle.is_finite() {
        return (0.0, 1.0);
    }
    let turns = (angle / TAU) as i64;
    let mut x = angle - (turns as f64) * TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }
    let mut sign_cos = 1.0;
    if x > 0.5 * PI {
        x = PI - x;
        sign_cos = -1.0;
    } else if x < -0.5 * PI {
        x = -PI - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let sin_val = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5040.0
                        + x2 * (1.0 / 362_880.0
                            + x2 * (-1.0 / 39_916_800.0 + x2 / 6_227_020_800.0))))));
    let cos_raw = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0 + x2 * (-1.0 / 3_628_800.0 + x2 / 479_001_600.0)))));
    (sin_val, sign_cos * cos_raw)
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    if db <= FLOOR_DB {
        0.0
    } else {
        pow10_f64(db * 0.05)
    }
}

#[inline]
fn linear_to_db(linear: f64) -> f64 {
    let clamped = max_f64(abs_f64(linear), MIN_LINEAR_LEVEL);
    20.0 * log10_f64(clamped)
}

#[inline]
fn power_to_db(power: f64) -> f64 {
    let clamped = max_f64(power, MIN_LINEAR_LEVEL * MIN_LINEAR_LEVEL);
    10.0 * log10_f64(clamped)
}

#[inline]
fn ms_to_coeff(ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = max_f64(ms * 0.001 * sample_rate_hz, 1.0);
    exp_f64(-1.0 / samples)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DynamicEqBellError {
    InvalidSampleRate,
    InvalidCenterFrequency,
    InvalidQFactor,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidMaxGainDb,
    InvalidStaticGainDb,
    InvalidAttackMs,
    InvalidHoldMs,
    InvalidReleaseMs,
    InvalidRmsWindowMs,
    InvalidSidechainGainDb,
    InvalidSidechainFilterFreq,
    InvalidSidechainFilterQ,
    NonFiniteSample,
    LengthMismatch,
}

impl DynamicEqBellError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限数值",
            Self::InvalidCenterFrequency => "中心频率无效，必须在 10 Hz 至奈奎斯特频率之间",
            Self::InvalidQFactor => "品质因数 Q 无效，必须在 0.1 至 32.0 之间",
            Self::InvalidThresholdDb => "阈值无效，必须在 -96.0 dB 至 24.0 dB 之间",
            Self::InvalidRatio => "压缩比或扩展比无效，必须在 1.0 至 100.0 之间",
            Self::InvalidKneeDb => "软拐点宽度无效，必须在 0.0 dB 至 48.0 dB 之间",
            Self::InvalidMaxGainDb => "最大动态增益范围无效，绝对值不得超过 36.0 dB",
            Self::InvalidStaticGainDb => "静态增益无效，必须在 -36.0 dB 至 36.0 dB 之间",
            Self::InvalidAttackMs => "起音时间无效，必须在 0.05 ms 至 500.0 ms 之间",
            Self::InvalidHoldMs => "保持时间无效，必须在 0.0 ms 至 1000.0 ms 之间",
            Self::InvalidReleaseMs => "释放时间无效，必须在 1.0 ms 至 5000.0 ms 之间",
            Self::InvalidRmsWindowMs => "均方根检测窗口无效，必须在 0.1 ms 至 250.0 ms 之间",
            Self::InvalidSidechainGainDb => "侧链输入增益无效，必须在 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidSidechainFilterFreq => {
                "侧链滤波器频率无效，必须在 10 Hz 至奈奎斯特频率之间"
            }
            Self::InvalidSidechainFilterQ => "侧链滤波器品质因数 Q 无效，必须在 0.1 至 32.0 之间",
            Self::NonFiniteSample => "检测到非有限音频采样值（NaN 或无穷大）",
            Self::LengthMismatch => "输入与输出缓冲长度不一致",
        }
    }
}

impl fmt::Display for DynamicEqBellError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DynamicEqMode {
    Compress,
    Expand,
    DeEss,
    Duck,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidechainSource {
    Internal,
    External,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectorTopology {
    Peak,
    Rms,
    HybridPeakRms,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidechainFilterMode {
    Bypass,
    HighPass,
    LowPass,
    BandPass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoLinkMode {
    Unlinked,
    Max,
    Average,
    MidSide,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DynamicEqBellConfig {
    pub sample_rate_hz: f64,
    pub center_freq_hz: f64,
    pub q_factor: f64,
    pub static_gain_db: f64,
    pub max_dynamic_gain_db: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub rms_window_ms: f64,
    pub sidechain_gain_db: f64,
    pub sidechain_filter_mode: SidechainFilterMode,
    pub sidechain_filter_freq_hz: f64,
    pub sidechain_filter_q: f64,
    pub mode: DynamicEqMode,
    pub sidechain_source: SidechainSource,
    pub detector_topology: DetectorTopology,
    pub stereo_link_mode: StereoLinkMode,
    pub auto_makeup_enable: bool,
    pub listen_sidechain: bool,
    pub bypass: bool,
}

impl Default for DynamicEqBellConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            center_freq_hz: 1_000.0,
            q_factor: 1.4142135623730951,
            static_gain_db: 0.0,
            max_dynamic_gain_db: -12.0,
            threshold_db: -18.0,
            ratio: 4.0,
            knee_db: 6.0,
            attack_ms: 5.0,
            hold_ms: 10.0,
            release_ms: 80.0,
            rms_window_ms: 10.0,
            sidechain_gain_db: 0.0,
            sidechain_filter_mode: SidechainFilterMode::BandPass,
            sidechain_filter_freq_hz: 1_000.0,
            sidechain_filter_q: 1.0,
            mode: DynamicEqMode::Compress,
            sidechain_source: SidechainSource::Internal,
            detector_topology: DetectorTopology::HybridPeakRms,
            stereo_link_mode: StereoLinkMode::Max,
            auto_makeup_enable: false,
            listen_sidechain: false,
            bypass: false,
        }
    }
}

impl DynamicEqBellConfig {
    pub fn validate(&self) -> Result<(), DynamicEqBellError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DynamicEqBellError::InvalidSampleRate);
        }
        let nyquist_limit = self.sample_rate_hz * 0.49;
        if !self.center_freq_hz.is_finite()
            || self.center_freq_hz < MIN_FREQ_HZ
            || self.center_freq_hz > nyquist_limit
        {
            return Err(DynamicEqBellError::InvalidCenterFrequency);
        }
        if !self.q_factor.is_finite()
            || self.q_factor < MIN_Q_FACTOR
            || self.q_factor > MAX_Q_FACTOR
        {
            return Err(DynamicEqBellError::InvalidQFactor);
        }
        if !self.static_gain_db.is_finite() || abs_f64(self.static_gain_db) > MAX_ABS_GAIN_DB {
            return Err(DynamicEqBellError::InvalidStaticGainDb);
        }
        if !self.max_dynamic_gain_db.is_finite()
            || abs_f64(self.max_dynamic_gain_db) > MAX_ABS_GAIN_DB
        {
            return Err(DynamicEqBellError::InvalidMaxGainDb);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DynamicEqBellError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(DynamicEqBellError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(DynamicEqBellError::InvalidKneeDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DynamicEqBellError::InvalidAttackMs);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(DynamicEqBellError::InvalidHoldMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DynamicEqBellError::InvalidReleaseMs);
        }
        if !self.rms_window_ms.is_finite()
            || self.rms_window_ms < MIN_RMS_WINDOW_MS
            || self.rms_window_ms > MAX_RMS_WINDOW_MS
        {
            return Err(DynamicEqBellError::InvalidRmsWindowMs);
        }
        if !self.sidechain_gain_db.is_finite()
            || self.sidechain_gain_db < MIN_SIDECHAIN_GAIN_DB
            || self.sidechain_gain_db > MAX_SIDECHAIN_GAIN_DB
        {
            return Err(DynamicEqBellError::InvalidSidechainGainDb);
        }
        if !self.sidechain_filter_freq_hz.is_finite()
            || self.sidechain_filter_freq_hz < MIN_FREQ_HZ
            || self.sidechain_filter_freq_hz > nyquist_limit
        {
            return Err(DynamicEqBellError::InvalidSidechainFilterFreq);
        }
        if !self.sidechain_filter_q.is_finite()
            || self.sidechain_filter_q < MIN_Q_FACTOR
            || self.sidechain_filter_q > MAX_Q_FACTOR
        {
            return Err(DynamicEqBellError::InvalidSidechainFilterQ);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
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

    pub fn peaking_eq(sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-5 {
            return Self::identity();
        }
        let omega = TAU * clamp_f64(freq_hz, MIN_FREQ_HZ, sample_rate_hz * 0.49) / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * max_f64(q, MIN_Q_FACTOR));
        let amp = pow10_f64(gain_db * 0.025);
        let inv_a0 = 1.0 / (1.0 + alpha / amp);
        Self {
            b0: (1.0 + alpha * amp) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: (1.0 - alpha * amp) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha / amp) * inv_a0,
        }
    }

    pub fn high_pass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = TAU * clamp_f64(freq_hz, MIN_FREQ_HZ, sample_rate_hz * 0.49) / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * max_f64(q, MIN_Q_FACTOR));
        let inv_a0 = 1.0 / (1.0 + alpha);
        let c = 0.5 * (1.0 + cos_w);
        Self {
            b0: c * inv_a0,
            b1: -(1.0 + cos_w) * inv_a0,
            b2: c * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn low_pass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = TAU * clamp_f64(freq_hz, MIN_FREQ_HZ, sample_rate_hz * 0.49) / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * max_f64(q, MIN_Q_FACTOR));
        let inv_a0 = 1.0 / (1.0 + alpha);
        let c = 0.5 * (1.0 - cos_w);
        Self {
            b0: c * inv_a0,
            b1: (1.0 - cos_w) * inv_a0,
            b2: c * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn band_pass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = TAU * clamp_f64(freq_hz, MIN_FREQ_HZ, sample_rate_hz * 0.49) / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * max_f64(q, MIN_Q_FACTOR));
        let inv_a0 = 1.0 / (1.0 + alpha);
        Self {
            b0: alpha * inv_a0,
            b1: 0.0,
            b2: -alpha * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn sidechain_filter(
        mode: SidechainFilterMode,
        sample_rate_hz: f64,
        freq_hz: f64,
        q: f64,
    ) -> Self {
        match mode {
            SidechainFilterMode::Bypass => Self::identity(),
            SidechainFilterMode::HighPass => Self::high_pass(sample_rate_hz, freq_hz, q),
            SidechainFilterMode::LowPass => Self::low_pass(sample_rate_hz, freq_hz, q),
            SidechainFilterMode::BandPass => Self::band_pass(sample_rate_hz, freq_hz, q),
        }
    }

    pub fn magnitude_db(&self, sample_rate_hz: f64, freq_hz: f64) -> f64 {
        let omega = TAU * clamp_f64(freq_hz, 1.0, sample_rate_hz * 0.499) / sample_rate_hz;
        let (sin1, cos1) = sin_cos_f64(omega);
        let (sin2, cos2) = sin_cos_f64(2.0 * omega);
        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);
        let num_p = num_re * num_re + num_im * num_im;
        let den_p = max_f64(den_re * den_re + den_im * den_im, DENORMAL_FLOOR);
        power_to_db(num_p / den_p)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, c: &BiquadCoeffs) -> f64 {
        let out = c.b0 * input + self.z1;
        self.z1 = flush_denormal(c.b1 * input - c.a1 * out + self.z2);
        self.z2 = flush_denormal(c.b2 * input - c.a2 * out);
        flush_denormal(out)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct ChannelDetectorState {
    peak_env: f64,
    rms_power: f64,
    gain_env_db: f64,
    hold_counter: u32,
}

impl ChannelDetectorState {
    #[inline]
    fn reset(&mut self) {
        self.peak_env = 0.0;
        self.rms_power = 0.0;
        self.gain_env_db = 0.0;
        self.hold_counter = 0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DynamicEqBellTelemetry {
    pub detector_level_db: f64,
    pub sidechain_rms_db: f64,
    pub sidechain_peak_db: f64,
    pub dynamic_gain_db: f64,
    pub total_bell_gain_db: f64,
    pub peak_reduction_db: f64,
    pub is_active: bool,
    pub is_in_hold: bool,
}

impl Default for DynamicEqBellTelemetry {
    fn default() -> Self {
        Self {
            detector_level_db: FLOOR_DB,
            sidechain_rms_db: FLOOR_DB,
            sidechain_peak_db: FLOOR_DB,
            dynamic_gain_db: 0.0,
            total_bell_gain_db: 0.0,
            peak_reduction_db: 0.0,
            is_active: false,
            is_in_hold: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DynamicEqBellProcessor {
    config: DynamicEqBellConfig,
    attack_coeff: f64,
    release_coeff: f64,
    rms_coeff: f64,
    sidechain_gain_lin: f64,
    hold_samples: u32,
    sc_coeffs: BiquadCoeffs,
    bell_coeffs_l: BiquadCoeffs,
    bell_coeffs_r: BiquadCoeffs,
    sc_filter_l: BiquadState,
    sc_filter_r: BiquadState,
    eq_state_l: BiquadState,
    eq_state_r: BiquadState,
    det_l: ChannelDetectorState,
    det_r: ChannelDetectorState,
    telemetry: DynamicEqBellTelemetry,
}

impl DynamicEqBellProcessor {
    pub fn new(config: DynamicEqBellConfig) -> Result<Self, DynamicEqBellError> {
        config.validate()?;
        let mut proc = Self {
            config,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            rms_coeff: 0.0,
            sidechain_gain_lin: 1.0,
            hold_samples: 0,
            sc_coeffs: BiquadCoeffs::identity(),
            bell_coeffs_l: BiquadCoeffs::identity(),
            bell_coeffs_r: BiquadCoeffs::identity(),
            sc_filter_l: BiquadState::default(),
            sc_filter_r: BiquadState::default(),
            eq_state_l: BiquadState::default(),
            eq_state_r: BiquadState::default(),
            det_l: ChannelDetectorState::default(),
            det_r: ChannelDetectorState::default(),
            telemetry: DynamicEqBellTelemetry::default(),
        };
        proc.recompute_derived();
        Ok(proc)
    }

    pub fn update_config(&mut self, config: DynamicEqBellConfig) -> Result<(), DynamicEqBellError> {
        config.validate()?;
        self.config = config;
        self.recompute_derived();
        Ok(())
    }

    pub fn config(&self) -> DynamicEqBellConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.sc_filter_l.reset();
        self.sc_filter_r.reset();
        self.eq_state_l.reset();
        self.eq_state_r.reset();
        self.det_l.reset();
        self.det_r.reset();
        self.telemetry = DynamicEqBellTelemetry::default();
    }

    pub fn reset_telemetry_peaks(&mut self) {
        self.telemetry.peak_reduction_db = 0.0;
    }

    pub fn telemetry(&self) -> DynamicEqBellTelemetry {
        self.telemetry
    }

    pub fn sidechain_filter_coeffs(&self) -> BiquadCoeffs {
        self.sc_coeffs
    }

    pub fn current_bell_coeffs_left(&self) -> BiquadCoeffs {
        self.bell_coeffs_l
    }

    pub fn current_bell_coeffs_right(&self) -> BiquadCoeffs {
        self.bell_coeffs_r
    }

    fn recompute_derived(&mut self) {
        let fs = self.config.sample_rate_hz;
        self.attack_coeff = ms_to_coeff(self.config.attack_ms, fs);
        self.release_coeff = ms_to_coeff(self.config.release_ms, fs);
        self.rms_coeff = ms_to_coeff(self.config.rms_window_ms, fs);
        self.sidechain_gain_lin = db_to_linear(self.config.sidechain_gain_db);
        self.hold_samples = max_f64(self.config.hold_ms * 0.001 * fs, 0.0) as u32;
        self.sc_coeffs = BiquadCoeffs::sidechain_filter(
            self.config.sidechain_filter_mode,
            fs,
            self.config.sidechain_filter_freq_hz,
            self.config.sidechain_filter_q,
        );
        let static_bell = BiquadCoeffs::peaking_eq(
            fs,
            self.config.center_freq_hz,
            self.config.q_factor,
            self.config.static_gain_db,
        );
        self.bell_coeffs_l = static_bell;
        self.bell_coeffs_r = static_bell;
        self.telemetry.total_bell_gain_db = self.config.static_gain_db;
    }

    pub fn estimate_auto_makeup_db(&self) -> f64 {
        if !self.config.auto_makeup_enable {
            return 0.0;
        }
        match self.config.mode {
            DynamicEqMode::Compress | DynamicEqMode::DeEss | DynamicEqMode::Duck => {
                let target_drop = -self.config.max_dynamic_gain_db * 0.35;
                clamp_f64(target_drop, -12.0, 12.0)
            }
            DynamicEqMode::Expand => 0.0,
        }
    }

    pub fn compute_gain_computer_db(&self, level_db: f64) -> f64 {
        let thr = self.config.threshold_db;
        let ratio = self.config.ratio;
        let knee = self.config.knee_db;
        let half_knee = knee * 0.5;
        let diff = level_db - thr;
        let max_dyn = self.config.max_dynamic_gain_db;
        let slope = 1.0 - 1.0 / ratio;

        let raw_gain = match self.config.mode {
            DynamicEqMode::Compress | DynamicEqMode::DeEss | DynamicEqMode::Duck => {
                if max_dyn >= 0.0 {
                    if knee > 0.0 && abs_f64(diff) < half_knee {
                        let u = diff + half_knee;
                        slope * (u * u) / (2.0 * knee)
                    } else if diff > 0.0 {
                        slope * diff
                    } else {
                        0.0
                    }
                } else if knee > 0.0 && abs_f64(diff) < half_knee {
                    let u = diff + half_knee;
                    -slope * (u * u) / (2.0 * knee)
                } else if diff > 0.0 {
                    -slope * diff
                } else {
                    0.0
                }
            }
            DynamicEqMode::Expand => {
                let exp_slope = ratio - 1.0;
                if max_dyn <= 0.0 {
                    if knee > 0.0 && abs_f64(diff) < half_knee {
                        let u = half_knee - diff;
                        -exp_slope * (u * u) / (2.0 * knee)
                    } else if diff < 0.0 {
                        exp_slope * diff
                    } else {
                        0.0
                    }
                } else if knee > 0.0 && abs_f64(diff) < half_knee {
                    let u = diff + half_knee;
                    exp_slope * (u * u) / (2.0 * knee)
                } else if diff > 0.0 {
                    exp_slope * diff
                } else {
                    0.0
                }
            }
        };

        if max_dyn >= 0.0 {
            clamp_f64(raw_gain, 0.0, max_dyn)
        } else {
            clamp_f64(raw_gain, max_dyn, 0.0)
        }
    }

    pub fn compute_bell_magnitude_db(&self, freq_hz: f64, gain_db: f64) -> f64 {
        let coeffs = BiquadCoeffs::peaking_eq(
            self.config.sample_rate_hz,
            self.config.center_freq_hz,
            self.config.q_factor,
            gain_db,
        );
        coeffs.magnitude_db(self.config.sample_rate_hz, freq_hz)
    }

    fn update_detector_sample(
        det: &mut ChannelDetectorState,
        sample: f64,
        rms_coeff: f64,
        attack_coeff: f64,
        release_coeff: f64,
        topology: DetectorTopology,
    ) -> (f64, f64, f64) {
        let abs_s = abs_f64(sample);
        if abs_s > det.peak_env {
            det.peak_env = attack_coeff * det.peak_env + (1.0 - attack_coeff) * abs_s;
        } else {
            det.peak_env = release_coeff * det.peak_env + (1.0 - release_coeff) * abs_s;
        }
        det.peak_env = flush_denormal(det.peak_env);

        let power = sample * sample;
        det.rms_power = flush_denormal(rms_coeff * det.rms_power + (1.0 - rms_coeff) * power);
        let rms_lin = sqrt_f64(det.rms_power);

        let peak_db = linear_to_db(det.peak_env);
        let rms_db = linear_to_db(rms_lin);
        let det_db = match topology {
            DetectorTopology::Peak => peak_db,
            DetectorTopology::Rms => rms_db,
            DetectorTopology::HybridPeakRms => 0.45 * peak_db + 0.55 * rms_db,
        };
        (det_db, rms_db, peak_db)
    }

    fn smooth_gain_db(
        det: &mut ChannelDetectorState,
        target_db: f64,
        attack_coeff: f64,
        release_coeff: f64,
        hold_samples: u32,
    ) -> (f64, bool) {
        let moving_away_from_zero = abs_f64(target_db) > abs_f64(det.gain_env_db);
        let in_hold;
        if moving_away_from_zero {
            det.gain_env_db = attack_coeff * det.gain_env_db + (1.0 - attack_coeff) * target_db;
            det.hold_counter = hold_samples;
            in_hold = false;
        } else if det.hold_counter > 0 {
            det.hold_counter -= 1;
            in_hold = true;
        } else {
            det.gain_env_db = release_coeff * det.gain_env_db + (1.0 - release_coeff) * target_db;
            in_hold = false;
        }
        if abs_f64(det.gain_env_db) < 1.0e-6 {
            det.gain_env_db = 0.0;
        }
        (det.gain_env_db, in_hold)
    }

    pub fn process_mono_sample(
        &mut self,
        input: f64,
        ext_sidechain: Option<f64>,
    ) -> Result<f64, DynamicEqBellError> {
        let (left, _) = self.process_stereo_sample(input, input, ext_sidechain.map(|s| (s, s)))?;
        Ok(left)
    }

    pub fn process_stereo_sample(
        &mut self,
        in_l: f64,
        in_r: f64,
        ext_sidechain: Option<(f64, f64)>,
    ) -> Result<(f64, f64), DynamicEqBellError> {
        if !in_l.is_finite() || !in_r.is_finite() {
            return Err(DynamicEqBellError::NonFiniteSample);
        }
        let (raw_sc_l, raw_sc_r) = match self.config.sidechain_source {
            SidechainSource::Internal => (in_l, in_r),
            SidechainSource::External => {
                let (el, er) = ext_sidechain.unwrap_or((0.0, 0.0));
                if !el.is_finite() || !er.is_finite() {
                    return Err(DynamicEqBellError::NonFiniteSample);
                }
                (el, er)
            }
        };

        let sc_in_l = raw_sc_l * self.sidechain_gain_lin;
        let sc_in_r = raw_sc_r * self.sidechain_gain_lin;
        let sc_filt_l = self.sc_filter_l.process(sc_in_l, &self.sc_coeffs);
        let sc_filt_r = self.sc_filter_r.process(sc_in_r, &self.sc_coeffs);

        if self.config.listen_sidechain {
            return Ok((sc_filt_l, sc_filt_r));
        }

        if self.config.bypass {
            self.telemetry.dynamic_gain_db = 0.0;
            self.telemetry.total_bell_gain_db = self.config.static_gain_db;
            self.telemetry.is_active = false;
            self.telemetry.is_in_hold = false;
            return Ok((in_l, in_r));
        }

        let (det_in_l, det_in_r) = match self.config.stereo_link_mode {
            StereoLinkMode::MidSide => {
                let mid = 0.5 * (sc_filt_l + sc_filt_r);
                let side = 0.5 * (sc_filt_l - sc_filt_r);
                (mid, side)
            }
            _ => (sc_filt_l, sc_filt_r),
        };

        let (det_db_l, rms_db_l, peak_db_l) = Self::update_detector_sample(
            &mut self.det_l,
            det_in_l,
            self.rms_coeff,
            self.attack_coeff,
            self.release_coeff,
            self.config.detector_topology,
        );
        let (det_db_r, rms_db_r, peak_db_r) = Self::update_detector_sample(
            &mut self.det_r,
            det_in_r,
            self.rms_coeff,
            self.attack_coeff,
            self.release_coeff,
            self.config.detector_topology,
        );

        let (dyn_gain_l, dyn_gain_r, hold_active, rep_det_db, rep_rms_db, rep_peak_db) =
            match self.config.stereo_link_mode {
                StereoLinkMode::Unlinked => {
                    let target_l = self.compute_gain_computer_db(det_db_l);
                    let target_r = self.compute_gain_computer_db(det_db_r);
                    let (g_l, h_l) = Self::smooth_gain_db(
                        &mut self.det_l,
                        target_l,
                        self.attack_coeff,
                        self.release_coeff,
                        self.hold_samples,
                    );
                    let (g_r, h_r) = Self::smooth_gain_db(
                        &mut self.det_r,
                        target_r,
                        self.attack_coeff,
                        self.release_coeff,
                        self.hold_samples,
                    );
                    (
                        g_l,
                        g_r,
                        h_l || h_r,
                        max_f64(det_db_l, det_db_r),
                        max_f64(rms_db_l, rms_db_r),
                        max_f64(peak_db_l, peak_db_r),
                    )
                }
                StereoLinkMode::Max => {
                    let linked_db = max_f64(det_db_l, det_db_r);
                    let target = self.compute_gain_computer_db(linked_db);
                    let (g, h) = Self::smooth_gain_db(
                        &mut self.det_l,
                        target,
                        self.attack_coeff,
                        self.release_coeff,
                        self.hold_samples,
                    );
                    self.det_r.gain_env_db = g;
                    self.det_r.hold_counter = self.det_l.hold_counter;
                    (
                        g,
                        g,
                        h,
                        linked_db,
                        max_f64(rms_db_l, rms_db_r),
                        max_f64(peak_db_l, peak_db_r),
                    )
                }
                StereoLinkMode::Average => {
                    let linked_db =
                        linear_to_db(0.5 * (db_to_linear(det_db_l) + db_to_linear(det_db_r)));
                    let target = self.compute_gain_computer_db(linked_db);
                    let (g, h) = Self::smooth_gain_db(
                        &mut self.det_l,
                        target,
                        self.attack_coeff,
                        self.release_coeff,
                        self.hold_samples,
                    );
                    self.det_r.gain_env_db = g;
                    self.det_r.hold_counter = self.det_l.hold_counter;
                    (
                        g,
                        g,
                        h,
                        linked_db,
                        0.5 * (rms_db_l + rms_db_r),
                        0.5 * (peak_db_l + peak_db_r),
                    )
                }
                StereoLinkMode::MidSide => {
                    let target_m = self.compute_gain_computer_db(det_db_l);
                    let (g_m, h_m) = Self::smooth_gain_db(
                        &mut self.det_l,
                        target_m,
                        self.attack_coeff,
                        self.release_coeff,
                        self.hold_samples,
                    );
                    self.det_r.gain_env_db = g_m;
                    self.det_r.hold_counter = self.det_l.hold_counter;
                    (g_m, g_m, h_m, det_db_l, rms_db_l, peak_db_l)
                }
            };

        let makeup = self.estimate_auto_makeup_db();
        let total_l = clamp_f64(
            self.config.static_gain_db + dyn_gain_l + makeup,
            -MAX_ABS_GAIN_DB,
            MAX_ABS_GAIN_DB,
        );
        let total_r = clamp_f64(
            self.config.static_gain_db + dyn_gain_r + makeup,
            -MAX_ABS_GAIN_DB,
            MAX_ABS_GAIN_DB,
        );

        let fs = self.config.sample_rate_hz;
        self.bell_coeffs_l = BiquadCoeffs::peaking_eq(
            fs,
            self.config.center_freq_hz,
            self.config.q_factor,
            total_l,
        );
        self.bell_coeffs_r = if abs_f64(total_l - total_r) < 1.0e-6 {
            self.bell_coeffs_l
        } else {
            BiquadCoeffs::peaking_eq(
                fs,
                self.config.center_freq_hz,
                self.config.q_factor,
                total_r,
            )
        };

        let out_l = self.eq_state_l.process(in_l, &self.bell_coeffs_l);
        let out_r = self.eq_state_r.process(in_r, &self.bell_coeffs_r);

        let rep_dyn = if abs_f64(dyn_gain_l) >= abs_f64(dyn_gain_r) {
            dyn_gain_l
        } else {
            dyn_gain_r
        };
        let abs_dyn = abs_f64(rep_dyn);
        if abs_dyn > self.telemetry.peak_reduction_db {
            self.telemetry.peak_reduction_db = abs_dyn;
        }
        self.telemetry.detector_level_db = rep_det_db;
        self.telemetry.sidechain_rms_db = rep_rms_db;
        self.telemetry.sidechain_peak_db = rep_peak_db;
        self.telemetry.dynamic_gain_db = rep_dyn;
        self.telemetry.total_bell_gain_db = 0.5 * (total_l + total_r);
        self.telemetry.is_active = abs_dyn > 0.05;
        self.telemetry.is_in_hold = hold_active;

        Ok((out_l, out_r))
    }

    pub fn process_mono_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        ext_sidechain: Option<&[f32]>,
    ) -> Result<(), DynamicEqBellError> {
        if input.len() != output.len() {
            return Err(DynamicEqBellError::LengthMismatch);
        }
        if let Some(sc) = ext_sidechain
            && sc.len() != input.len()
        {
            return Err(DynamicEqBellError::LengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            let sc_sample = ext_sidechain.map(|sc| sc[i] as f64);
            let out = self.process_mono_sample(input[i] as f64, sc_sample)?;
            output[i] = out as f32;
            i += 1;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        ext_sidechain: Option<(&[f32], &[f32])>,
    ) -> Result<(), DynamicEqBellError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(DynamicEqBellError::LengthMismatch);
        }
        if let Some((sc_l, sc_r)) = ext_sidechain
            && (sc_l.len() != len || sc_r.len() != len)
        {
            return Err(DynamicEqBellError::LengthMismatch);
        }
        let mut i = 0;
        while i < len {
            let sc_pair = ext_sidechain.map(|(sl, sr)| (sl[i] as f64, sr[i] as f64));
            let (yl, yr) = self.process_stereo_sample(in_l[i] as f64, in_r[i] as f64, sc_pair)?;
            out_l[i] = yl as f32;
            out_r[i] = yr as f32;
            i += 1;
        }
        Ok(())
    }
}

pub fn synthesize_sine_sample(freq_hz: f64, sample_rate_hz: f64, index: usize) -> f64 {
    let phase = TAU * freq_hz * (index as f64) / sample_rate_hz;
    let (s, _) = sin_cos_f64(phase);
    s
}

#[cfg(test)]
mod tests;
