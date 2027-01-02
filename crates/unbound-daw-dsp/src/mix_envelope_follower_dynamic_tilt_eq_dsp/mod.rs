#![cfg_attr(not(test), no_std)]

use core::f64::consts::PI;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const MIN_PIVOT_HZ: f64 = 40.0;
const MAX_PIVOT_NYQUIST_RATIO: f64 = 0.45;
const MIN_BASE_TILT_DB: f64 = -18.0;
const MAX_BASE_TILT_DB: f64 = 18.0;
const MIN_DYNAMIC_TILT_DB: f64 = -24.0;
const MAX_DYNAMIC_TILT_DB: f64 = 24.0;
const MIN_ATTACK_MS: f64 = 0.1;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 2000.0;
const MIN_THRESHOLD_DB: f64 = -60.0;
const MAX_THRESHOLD_DB: f64 = 6.0;
const MIN_RANGE_DB: f64 = 1.0;
const MAX_RANGE_DB: f64 = 48.0;
const MIN_Q: f64 = 0.25;
const MAX_Q: f64 = 2.0;
const MIN_OUTPUT_TRIM_DB: f64 = -24.0;
const MAX_OUTPUT_TRIM_DB: f64 = 24.0;
const MIN_SIDECHAIN_HPF_HZ: f64 = 20.0;
const MAX_SIDECHAIN_HPF_HZ: f64 = 4000.0;
const DEFAULT_Q: f64 = 0.7071067811865476;
const FLOOR_LINEAR: f64 = 1.0e-12;
const FLOOR_DB: f64 = -240.0;
const LN2: f64 = 0.6931471805599453;
const LN10: f64 = 2.302585092994046;
const INV_LN10: f64 = 0.4342944819032518;
const INV_LN2: f64 = 1.4426950408889634;
const HALF_PI: f64 = 1.5707963267948966;
const TWO_PI: f64 = 6.283185307179586;

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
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
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[inline]
fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000 >> 1));
    let mut idx = 0;
    while idx < 8 {
        guess = 0.5 * (guess + x / guess);
        idx += 1;
    }
    guess
}

#[inline]
fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return FLOOR_DB * LN10 / 20.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let exp_unbiased = raw_exp - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut k = exp_unbiased;
    if m > 1.4142135623730951 {
        m *= 0.5;
        k += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut term = u;
    let mut sum = u;
    let mut n = 1;
    while n < 12 {
        term *= u2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    (k as f64) * LN2 + 2.0 * sum
}

#[inline]
fn exp_f64(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::from_bits(0x6b90_0000_0000_0000);
    }
    let scaled = x * INV_LN2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k as f64) * LN2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n < 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let pow2_exp = (k + 1023).clamp(1, 2046) as u64;
    let pow2 = f64::from_bits(pow2_exp << 52);
    sum * pow2
}

#[inline]
fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN10
}

#[inline]
fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN10)
}

#[inline]
fn db_to_lin(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

#[inline]
fn lin_to_db(lin: f64) -> f64 {
    let clamped = max_f64(abs_f64(lin), FLOOR_LINEAR);
    20.0 * log10_f64(clamped)
}

#[inline]
fn reduce_angle(mut x: f64) -> f64 {
    let wraps = (x / TWO_PI) as i64;
    x -= (wraps as f64) * TWO_PI;
    if x > PI {
        x -= TWO_PI;
    } else if x < -PI {
        x += TWO_PI;
    }
    x
}

#[inline]
fn sin_cos_f64(theta: f64) -> (f64, f64) {
    let mut x = reduce_angle(theta);
    let mut sign_cos = 1.0;
    if x > HALF_PI {
        x = PI - x;
        sign_cos = -1.0;
    } else if x < -HALF_PI {
        x = -PI - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let mut sin_term = x;
    let mut sin_sum = x;
    let mut cos_term = 1.0;
    let mut cos_sum = 1.0;
    let mut n = 1;
    while n < 10 {
        let f1 = (2 * n - 1) as f64;
        let f2 = (2 * n) as f64;
        let f3 = (2 * n + 1) as f64;
        cos_term *= -x2 / (f1 * f2);
        cos_sum += cos_term;
        sin_term *= -x2 / (f2 * f3);
        sin_sum += sin_term;
        n += 1;
    }
    (sin_sum, cos_sum * sign_cos)
}

#[inline]
fn coeff_from_ms(ms: f64, sample_rate_hz: f64) -> f64 {
    let tau_sec = max_f64(ms * 0.001, 1.0e-5);
    exp_f64(-1.0 / (tau_sec * sample_rate_hz))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltEqError {
    InvalidSampleRate,
    InvalidPivotFrequency,
    InvalidBaseTiltDb,
    InvalidDynamicTiltDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidThresholdDb,
    InvalidRangeDb,
    InvalidQ,
    InvalidOutputTrimDb,
    InvalidSidechainHpfHz,
    InvalidDetectorMix,
    InvalidWetMix,
    InvalidStereoLink,
    ChannelBufferMismatch,
    NonFiniteSample,
}

impl TiltEqError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 8000 至 384000 Hz 范围内",
            Self::InvalidPivotFrequency => {
                "支点频率必须为有限正数且处于 40 Hz 至 0.45 倍采样率范围内"
            }
            Self::InvalidBaseTiltDb => "基础倾斜增益必须为有限数值且位于 -18 至 18 dB 范围内",
            Self::InvalidDynamicTiltDb => "动态倾斜范围必须为有限数值且位于 -24 至 24 dB 范围内",
            Self::InvalidAttackMs => "启动时间必须为有限数值且位于 0.1 至 500 ms 范围内",
            Self::InvalidReleaseMs => "释放时间必须为有限数值且位于 1 至 2000 ms 范围内",
            Self::InvalidThresholdDb => "触发阈值必须为有限数值且位于 -60 至 6 dB 范围内",
            Self::InvalidRangeDb => "包络响应范围必须为有限正数且位于 1 至 48 dB 范围内",
            Self::InvalidQ => "品质因数必须为有限正数且位于 0.25 至 2.0 范围内",
            Self::InvalidOutputTrimDb => "输出补偿增益必须为有限数值且位于 -24 至 24 dB 范围内",
            Self::InvalidSidechainHpfHz => "侧链高通频率必须为 0 或位于 20 至 4000 Hz 范围内",
            Self::InvalidDetectorMix => "检波混合权重必须为有限数值且位于 0 至 1 范围内",
            Self::InvalidWetMix => "干湿比必须为有限数值且位于 0 至 1 范围内",
            Self::InvalidStereoLink => "立体声联动系数必须为有限数值且位于 0 至 1 范围内",
            Self::ChannelBufferMismatch => "左右声道缓冲区长度不一致",
            Self::NonFiniteSample => "输入音频采样包含非有限数值",
        }
    }
}

impl fmt::Display for TiltEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for TiltEqError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltPolarity {
    BrightenOnPeak,
    DarkenOnPeak,
    Bipolar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkMode {
    DualMono,
    StereoLinkMax,
    StereoLinkEnergy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltEqParams {
    pub sample_rate_hz: f64,
    pub pivot_hz: f64,
    pub base_tilt_db: f64,
    pub dynamic_tilt_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub threshold_db: f64,
    pub range_db: f64,
    pub q: f64,
    pub output_trim_db: f64,
    pub sidechain_hpf_hz: f64,
    pub detector_mode: DetectorMode,
    pub detector_mix: f64,
    pub polarity: TiltPolarity,
    pub link_mode: LinkMode,
    pub stereo_link: f64,
    pub wet_mix: f64,
    pub bypass: bool,
}

impl Default for TiltEqParams {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            pivot_hz: 1000.0,
            base_tilt_db: 0.0,
            dynamic_tilt_db: 4.0,
            attack_ms: 5.0,
            release_ms: 80.0,
            threshold_db: -18.0,
            range_db: 18.0,
            q: DEFAULT_Q,
            output_trim_db: 0.0,
            sidechain_hpf_hz: 80.0,
            detector_mode: DetectorMode::Hybrid,
            detector_mix: 0.5,
            polarity: TiltPolarity::BrightenOnPeak,
            link_mode: LinkMode::StereoLinkMax,
            stereo_link: 1.0,
            wet_mix: 1.0,
            bypass: false,
        }
    }
}

impl TiltEqParams {
    pub fn validate(&self) -> Result<(), TiltEqError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TiltEqError::InvalidSampleRate);
        }
        let max_pivot = self.sample_rate_hz * MAX_PIVOT_NYQUIST_RATIO;
        if !self.pivot_hz.is_finite() || self.pivot_hz < MIN_PIVOT_HZ || self.pivot_hz > max_pivot {
            return Err(TiltEqError::InvalidPivotFrequency);
        }
        if !self.base_tilt_db.is_finite()
            || self.base_tilt_db < MIN_BASE_TILT_DB
            || self.base_tilt_db > MAX_BASE_TILT_DB
        {
            return Err(TiltEqError::InvalidBaseTiltDb);
        }
        if !self.dynamic_tilt_db.is_finite()
            || self.dynamic_tilt_db < MIN_DYNAMIC_TILT_DB
            || self.dynamic_tilt_db > MAX_DYNAMIC_TILT_DB
        {
            return Err(TiltEqError::InvalidDynamicTiltDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(TiltEqError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(TiltEqError::InvalidReleaseMs);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(TiltEqError::InvalidThresholdDb);
        }
        if !self.range_db.is_finite()
            || self.range_db < MIN_RANGE_DB
            || self.range_db > MAX_RANGE_DB
        {
            return Err(TiltEqError::InvalidRangeDb);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(TiltEqError::InvalidQ);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(TiltEqError::InvalidOutputTrimDb);
        }
        if !self.sidechain_hpf_hz.is_finite() {
            return Err(TiltEqError::InvalidSidechainHpfHz);
        }
        if self.sidechain_hpf_hz != 0.0
            && (self.sidechain_hpf_hz < MIN_SIDECHAIN_HPF_HZ
                || self.sidechain_hpf_hz > MAX_SIDECHAIN_HPF_HZ
                || self.sidechain_hpf_hz > max_pivot)
        {
            return Err(TiltEqError::InvalidSidechainHpfHz);
        }
        if !self.detector_mix.is_finite() || self.detector_mix < 0.0 || self.detector_mix > 1.0 {
            return Err(TiltEqError::InvalidDetectorMix);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(TiltEqError::InvalidWetMix);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(TiltEqError::InvalidStereoLink);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TiltEqMeter {
    pub detector_level_db_left: f64,
    pub detector_level_db_right: f64,
    pub control_left: f64,
    pub control_right: f64,
    pub dynamic_delta_db_left: f64,
    pub dynamic_delta_db_right: f64,
    pub active_tilt_db_left: f64,
    pub active_tilt_db_right: f64,
    pub peak_output_db: f64,
    pub clipped_samples: u64,
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn unity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn low_shelf(sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-6 {
            return Self::unity();
        }
        let a_lin = pow10_f64(gain_db * 0.025);
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a_lin) * alpha;
        let a0 = (a_lin + 1.0) + (a_lin - 1.0) * cos_w + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * cos_w + two_sqrt_a_alpha) * inv_a0;
        let b1 = 2.0 * a_lin * ((a_lin - 1.0) - (a_lin + 1.0) * cos_w) * inv_a0;
        let b2 = a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0;
        let a1 = -2.0 * ((a_lin - 1.0) + (a_lin + 1.0) * cos_w) * inv_a0;
        let a2 = ((a_lin + 1.0) + (a_lin - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0;
        Self { b0, b1, b2, a1, a2 }
    }

    fn high_shelf(sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-6 {
            return Self::unity();
        }
        let a_lin = pow10_f64(gain_db * 0.025);
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a_lin) * alpha;
        let a0 = (a_lin + 1.0) - (a_lin - 1.0) * cos_w + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w + two_sqrt_a_alpha) * inv_a0;
        let b1 = -2.0 * a_lin * ((a_lin - 1.0) + (a_lin + 1.0) * cos_w) * inv_a0;
        let b2 = a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0;
        let a1 = 2.0 * ((a_lin - 1.0) - (a_lin + 1.0) * cos_w) * inv_a0;
        let a2 = ((a_lin + 1.0) - (a_lin - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0;
        Self { b0, b1, b2, a1, a2 }
    }

    fn magnitude_sq_at(&self, sample_rate_hz: f64, freq_hz: f64) -> f64 {
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let (sin1, cos1) = sin_cos_f64(omega);
        let (sin2, cos2) = sin_cos_f64(2.0 * omega);
        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -self.b1 * sin1 - self.b2 * sin2;
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -self.a1 * sin1 - self.a2 * sin2;
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = max_f64(
            den_re * den_re + den_im * den_im,
            FLOOR_LINEAR * FLOOR_LINEAR,
        );
        num_sq / den_sq
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, c: BiquadCoeffs) -> f64 {
        let out = c.b0 * input + self.z1;
        self.z1 = c.b1 * input - c.a1 * out + self.z2;
        self.z2 = c.b2 * input - c.a2 * out;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHpf {
    alpha: f64,
    enabled: bool,
    prev_in: f64,
    prev_out: f64,
}

impl OnePoleHpf {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        if cutoff_hz <= 0.0 {
            return Self {
                alpha: 0.0,
                enabled: false,
                prev_in: 0.0,
                prev_out: 0.0,
            };
        }
        let rc = 1.0 / (TWO_PI * cutoff_hz);
        let dt = 1.0 / sample_rate_hz;
        let alpha = rc / (rc + dt);
        Self {
            alpha,
            enabled: true,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        if !self.enabled {
            return input;
        }
        let out = self.alpha * (self.prev_out + input - self.prev_in);
        self.prev_in = input;
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeDetector {
    hpf: OnePoleHpf,
    attack_coeff: f64,
    release_coeff: f64,
    peak_env: f64,
    rms_sq_env: f64,
}

impl EnvelopeDetector {
    fn new(sample_rate_hz: f64, hpf_hz: f64, attack_ms: f64, release_ms: f64) -> Self {
        Self {
            hpf: OnePoleHpf::new(sample_rate_hz, hpf_hz),
            attack_coeff: coeff_from_ms(attack_ms, sample_rate_hz),
            release_coeff: coeff_from_ms(release_ms, sample_rate_hz),
            peak_env: 0.0,
            rms_sq_env: 0.0,
        }
    }

    fn update_params(&mut self, sample_rate_hz: f64, hpf_hz: f64, attack_ms: f64, release_ms: f64) {
        let prev_in = self.hpf.prev_in;
        let prev_out = self.hpf.prev_out;
        self.hpf = OnePoleHpf::new(sample_rate_hz, hpf_hz);
        self.hpf.prev_in = prev_in;
        self.hpf.prev_out = prev_out;
        self.attack_coeff = coeff_from_ms(attack_ms, sample_rate_hz);
        self.release_coeff = coeff_from_ms(release_ms, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.hpf.reset();
        self.peak_env = 0.0;
        self.rms_sq_env = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, mode: DetectorMode, mix: f64) -> f64 {
        let filtered = self.hpf.process(input);
        let mag = abs_f64(filtered);
        let coeff_p = if mag > self.peak_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.peak_env = coeff_p * self.peak_env + (1.0 - coeff_p) * mag;

        let sq = filtered * filtered;
        let coeff_r = if sq > self.rms_sq_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.rms_sq_env = coeff_r * self.rms_sq_env + (1.0 - coeff_r) * sq;
        let rms = sqrt_f64(self.rms_sq_env);

        match mode {
            DetectorMode::Peak => self.peak_env,
            DetectorMode::Rms => rms,
            DetectorMode::Hybrid => self.peak_env * mix + rms * (1.0 - mix),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct TiltChannel {
    low_state: BiquadState,
    high_state: BiquadState,
    low_coeffs: BiquadCoeffs,
    high_coeffs: BiquadCoeffs,
    smoothed_tilt_db: f64,
}

impl TiltChannel {
    fn new(params: &TiltEqParams) -> Self {
        let half = params.base_tilt_db * 0.5;
        Self {
            low_state: BiquadState::new(),
            high_state: BiquadState::new(),
            low_coeffs: BiquadCoeffs::low_shelf(
                params.sample_rate_hz,
                params.pivot_hz,
                params.q,
                -half,
            ),
            high_coeffs: BiquadCoeffs::high_shelf(
                params.sample_rate_hz,
                params.pivot_hz,
                params.q,
                half,
            ),
            smoothed_tilt_db: params.base_tilt_db,
        }
    }

    fn reset(&mut self, base_tilt_db: f64, params: &TiltEqParams) {
        self.low_state.reset();
        self.high_state.reset();
        self.smoothed_tilt_db = base_tilt_db;
        let half = base_tilt_db * 0.5;
        self.low_coeffs =
            BiquadCoeffs::low_shelf(params.sample_rate_hz, params.pivot_hz, params.q, -half);
        self.high_coeffs =
            BiquadCoeffs::high_shelf(params.sample_rate_hz, params.pivot_hz, params.q, half);
    }

    #[inline]
    fn apply_tilt(
        &mut self,
        input: f64,
        target_tilt_db: f64,
        smooth_coeff: f64,
        params: &TiltEqParams,
    ) -> f64 {
        let prev = self.smoothed_tilt_db;
        self.smoothed_tilt_db = smooth_coeff * prev + (1.0 - smooth_coeff) * target_tilt_db;
        if abs_f64(self.smoothed_tilt_db - prev) > 1.0e-4 {
            let half = self.smoothed_tilt_db * 0.5;
            self.low_coeffs =
                BiquadCoeffs::low_shelf(params.sample_rate_hz, params.pivot_hz, params.q, -half);
            self.high_coeffs =
                BiquadCoeffs::high_shelf(params.sample_rate_hz, params.pivot_hz, params.q, half);
        }
        let mid = self.low_state.process(input, self.low_coeffs);
        self.high_state.process(mid, self.high_coeffs)
    }

    fn force_update_coeffs(&mut self, params: &TiltEqParams) {
        let half = self.smoothed_tilt_db * 0.5;
        self.low_coeffs =
            BiquadCoeffs::low_shelf(params.sample_rate_hz, params.pivot_hz, params.q, -half);
        self.high_coeffs =
            BiquadCoeffs::high_shelf(params.sample_rate_hz, params.pivot_hz, params.q, half);
    }
}

#[derive(Debug, Clone)]
pub struct DynamicTiltEqProcessor {
    params: TiltEqParams,
    det_left: EnvelopeDetector,
    det_right: EnvelopeDetector,
    ch_left: TiltChannel,
    ch_right: TiltChannel,
    trim_lin: f64,
    smooth_coeff: f64,
    meter: TiltEqMeter,
}

impl DynamicTiltEqProcessor {
    pub fn new(params: TiltEqParams) -> Result<Self, TiltEqError> {
        params.validate()?;
        let det_left = EnvelopeDetector::new(
            params.sample_rate_hz,
            params.sidechain_hpf_hz,
            params.attack_ms,
            params.release_ms,
        );
        let det_right = det_left;
        let ch_left = TiltChannel::new(&params);
        let ch_right = ch_left;
        let trim_lin = db_to_lin(params.output_trim_db);
        let smooth_coeff = coeff_from_ms(2.0, params.sample_rate_hz);
        Ok(Self {
            params,
            det_left,
            det_right,
            ch_left,
            ch_right,
            trim_lin,
            smooth_coeff,
            meter: TiltEqMeter {
                detector_level_db_left: FLOOR_DB,
                detector_level_db_right: FLOOR_DB,
                active_tilt_db_left: params.base_tilt_db,
                active_tilt_db_right: params.base_tilt_db,
                peak_output_db: FLOOR_DB,
                ..TiltEqMeter::default()
            },
        })
    }

    pub fn params(&self) -> &TiltEqParams {
        &self.params
    }

    pub fn set_params(&mut self, params: TiltEqParams) -> Result<(), TiltEqError> {
        params.validate()?;
        self.params = params;
        self.det_left.update_params(
            params.sample_rate_hz,
            params.sidechain_hpf_hz,
            params.attack_ms,
            params.release_ms,
        );
        self.det_right.update_params(
            params.sample_rate_hz,
            params.sidechain_hpf_hz,
            params.attack_ms,
            params.release_ms,
        );
        self.trim_lin = db_to_lin(params.output_trim_db);
        self.smooth_coeff = coeff_from_ms(2.0, params.sample_rate_hz);
        self.ch_left.force_update_coeffs(&self.params);
        self.ch_right.force_update_coeffs(&self.params);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.det_left.reset();
        self.det_right.reset();
        self.ch_left.reset(self.params.base_tilt_db, &self.params);
        self.ch_right.reset(self.params.base_tilt_db, &self.params);
        self.meter = TiltEqMeter {
            detector_level_db_left: FLOOR_DB,
            detector_level_db_right: FLOOR_DB,
            active_tilt_db_left: self.params.base_tilt_db,
            active_tilt_db_right: self.params.base_tilt_db,
            peak_output_db: FLOOR_DB,
            ..TiltEqMeter::default()
        };
    }

    pub fn meter(&self) -> TiltEqMeter {
        self.meter
    }

    pub fn theoretical_tilt_db_at(&self, freq_hz: f64, tilt_db: f64) -> Result<f64, TiltEqError> {
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= self.params.sample_rate_hz * 0.5 {
            return Err(TiltEqError::InvalidPivotFrequency);
        }
        if !tilt_db.is_finite() {
            return Err(TiltEqError::InvalidBaseTiltDb);
        }
        let half = tilt_db * 0.5;
        let low = BiquadCoeffs::low_shelf(
            self.params.sample_rate_hz,
            self.params.pivot_hz,
            self.params.q,
            -half,
        );
        let high = BiquadCoeffs::high_shelf(
            self.params.sample_rate_hz,
            self.params.pivot_hz,
            self.params.q,
            half,
        );
        let mag_sq = low.magnitude_sq_at(self.params.sample_rate_hz, freq_hz)
            * high.magnitude_sq_at(self.params.sample_rate_hz, freq_hz);
        Ok(10.0 * log10_f64(max_f64(mag_sq, FLOOR_LINEAR * FLOOR_LINEAR)))
    }

    #[inline]
    fn compute_control_and_delta(&self, level_db: f64) -> (f64, f64) {
        let diff = level_db - self.params.threshold_db;
        let control = match self.params.polarity {
            TiltPolarity::BrightenOnPeak | TiltPolarity::DarkenOnPeak => {
                clamp_f64(diff / self.params.range_db, 0.0, 1.0)
            }
            TiltPolarity::Bipolar => clamp_f64(diff / (self.params.range_db * 0.5), -1.0, 1.0),
        };
        let delta = match self.params.polarity {
            TiltPolarity::BrightenOnPeak => control * self.params.dynamic_tilt_db,
            TiltPolarity::DarkenOnPeak => -control * self.params.dynamic_tilt_db,
            TiltPolarity::Bipolar => control * self.params.dynamic_tilt_db,
        };
        (control, delta)
    }

    pub fn process_sample_mono(&mut self, input: f32) -> Result<f32, TiltEqError> {
        if !input.is_finite() {
            return Err(TiltEqError::NonFiniteSample);
        }
        let x = input as f64;
        if self.params.bypass {
            let db = lin_to_db(x);
            self.meter.peak_output_db = max_f64(self.meter.peak_output_db, db);
            return Ok(input);
        }
        let env = self
            .det_left
            .process(x, self.params.detector_mode, self.params.detector_mix);
        let level_db = lin_to_db(env);
        let (control, delta) = self.compute_control_and_delta(level_db);
        let target = clamp_f64(self.params.base_tilt_db + delta, -30.0, 30.0);
        let wet = self
            .ch_left
            .apply_tilt(x, target, self.smooth_coeff, &self.params)
            * self.trim_lin;
        let out = x * (1.0 - self.params.wet_mix) + wet * self.params.wet_mix;
        let out_db = lin_to_db(out);
        if abs_f64(out) > 1.0 {
            self.meter.clipped_samples = self.meter.clipped_samples.saturating_add(1);
        }
        self.meter.detector_level_db_left = level_db;
        self.meter.detector_level_db_right = level_db;
        self.meter.control_left = control;
        self.meter.control_right = control;
        self.meter.dynamic_delta_db_left = delta;
        self.meter.dynamic_delta_db_right = delta;
        self.meter.active_tilt_db_left = self.ch_left.smoothed_tilt_db;
        self.meter.active_tilt_db_right = self.ch_left.smoothed_tilt_db;
        self.meter.peak_output_db = max_f64(self.meter.peak_output_db, out_db);
        Ok(out as f32)
    }

    pub fn process_sample_stereo(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), TiltEqError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(TiltEqError::NonFiniteSample);
        }
        let xl = left as f64;
        let xr = right as f64;
        if self.params.bypass {
            let db = max_f64(lin_to_db(xl), lin_to_db(xr));
            self.meter.peak_output_db = max_f64(self.meter.peak_output_db, db);
            return Ok((left, right));
        }
        let raw_l = self
            .det_left
            .process(xl, self.params.detector_mode, self.params.detector_mix);
        let raw_r = self
            .det_right
            .process(xr, self.params.detector_mode, self.params.detector_mix);

        let (eff_l, eff_r) = match self.params.link_mode {
            LinkMode::DualMono => (raw_l, raw_r),
            LinkMode::StereoLinkMax => {
                let common = max_f64(raw_l, raw_r);
                let k = self.params.stereo_link;
                (
                    raw_l * (1.0 - k) + common * k,
                    raw_r * (1.0 - k) + common * k,
                )
            }
            LinkMode::StereoLinkEnergy => {
                let common = sqrt_f64(0.5 * (raw_l * raw_l + raw_r * raw_r));
                let k = self.params.stereo_link;
                (
                    raw_l * (1.0 - k) + common * k,
                    raw_r * (1.0 - k) + common * k,
                )
            }
        };

        let level_l = lin_to_db(eff_l);
        let level_r = lin_to_db(eff_r);
        let (ctrl_l, delta_l) = self.compute_control_and_delta(level_l);
        let (ctrl_r, delta_r) = self.compute_control_and_delta(level_r);
        let target_l = clamp_f64(self.params.base_tilt_db + delta_l, -30.0, 30.0);
        let target_r = clamp_f64(self.params.base_tilt_db + delta_r, -30.0, 30.0);

        let wet_l = self
            .ch_left
            .apply_tilt(xl, target_l, self.smooth_coeff, &self.params)
            * self.trim_lin;
        let wet_r = self
            .ch_right
            .apply_tilt(xr, target_r, self.smooth_coeff, &self.params)
            * self.trim_lin;
        let out_l = xl * (1.0 - self.params.wet_mix) + wet_l * self.params.wet_mix;
        let out_r = xr * (1.0 - self.params.wet_mix) + wet_r * self.params.wet_mix;

        if abs_f64(out_l) > 1.0 {
            self.meter.clipped_samples = self.meter.clipped_samples.saturating_add(1);
        }
        if abs_f64(out_r) > 1.0 {
            self.meter.clipped_samples = self.meter.clipped_samples.saturating_add(1);
        }
        let peak_db = max_f64(lin_to_db(out_l), lin_to_db(out_r));
        self.meter.detector_level_db_left = level_l;
        self.meter.detector_level_db_right = level_r;
        self.meter.control_left = ctrl_l;
        self.meter.control_right = ctrl_r;
        self.meter.dynamic_delta_db_left = delta_l;
        self.meter.dynamic_delta_db_right = delta_r;
        self.meter.active_tilt_db_left = self.ch_left.smoothed_tilt_db;
        self.meter.active_tilt_db_right = self.ch_right.smoothed_tilt_db;
        self.meter.peak_output_db = max_f64(self.meter.peak_output_db, peak_db);

        Ok((out_l as f32, out_r as f32))
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f32]) -> Result<(), TiltEqError> {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample)?;
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TiltEqError> {
        if left.len() != right.len() {
            return Err(TiltEqError::ChannelBufferMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_stereo(*l, *r)?;
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
