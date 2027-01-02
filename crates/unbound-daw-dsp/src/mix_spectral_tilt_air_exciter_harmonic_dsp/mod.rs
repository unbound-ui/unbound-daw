#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

#[cfg(test)]
mod tests;

const PI: f64 = core::f64::consts::PI;
const LN2: f64 = core::f64::consts::LN_2;
const SQRT2: f64 = core::f64::consts::SQRT_2;
const EPS_ADAA: f64 = 1.0e-5;
const EPS_DENOM: f64 = 1.0e-18;
const MAX_BLOCK_LEN: usize = 65_536;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    max_f64(lo, min_f64(hi, x))
}

#[inline]
fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return if x.is_nan() { x } else { 0.0 };
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 16 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

#[inline]
fn exp_f64(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x <= -745.0 {
        return 0.0;
    }
    if x >= 709.0 {
        return f64::INFINITY;
    }
    let scaled = x / LN2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = x - (k as f64) * LN2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 18 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    if k >= 0 {
        let mut p = 1.0;
        let mut left = k;
        while left > 0 {
            let chunk = if left > 60 { 60 } else { left };
            p *= (1u64 << chunk) as f64;
            left -= chunk;
        }
        sum * p
    } else {
        let mut p = 1.0;
        let mut left = -k;
        while left > 0 {
            let chunk = if left > 60 { 60 } else { left };
            p *= 1.0 / ((1u64 << chunk) as f64);
            left -= chunk;
        }
        sum * p
    }
}

#[inline]
fn ln_f64(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x.is_infinite() {
        return f64::INFINITY;
    }
    let mut m = x;
    let mut k: i64 = 0;
    while m >= 2.0 {
        m *= 0.5;
        k += 1;
    }
    while m < 1.0 {
        m *= 2.0;
        k -= 1;
    }
    if m > SQRT2 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut p = t;
    let mut sum = t;
    let mut n = 3;
    while n <= 23 {
        p *= t2;
        sum += p / (n as f64);
        n += 2;
    }
    2.0 * sum + (k as f64) * LN2
}

#[inline]
fn pow_f64(base: f64, exp: f64) -> f64 {
    if base <= 0.0 {
        return 0.0;
    }
    exp_f64(exp * ln_f64(base))
}

#[inline]
fn wrap_pi(x: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let turns = (x / two_pi) as i64;
    let mut y = x - (turns as f64) * two_pi;
    while y > PI {
        y -= two_pi;
    }
    while y < -PI {
        y += two_pi;
    }
    y
}

#[inline]
fn sin_cos_f64(x: f64) -> (f64, f64) {
    let r = wrap_pi(x);
    let r2 = r * r;
    let mut s_term = r;
    let mut s_sum = r;
    let mut c_term = 1.0;
    let mut c_sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        let f1 = (2 * n - 1) as f64;
        let f2 = (2 * n) as f64;
        c_term *= -r2 / (f1 * f2);
        c_sum += c_term;
        let f3 = (2 * n + 1) as f64;
        s_term *= -r2 / (f2 * f3);
        s_sum += s_term;
        n += 1;
    }
    (s_sum, c_sum)
}

#[inline]
fn tanh_f64(x: f64) -> f64 {
    if x >= 20.0 {
        return 1.0;
    }
    if x <= -20.0 {
        return -1.0;
    }
    let e2 = exp_f64(-2.0 * abs_f64(x));
    let mag = (1.0 - e2) / (1.0 + e2);
    if x < 0.0 { -mag } else { mag }
}

#[inline]
fn ln_cosh_f64(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax > 20.0 {
        return ax - LN2;
    }
    ax + ln_f64(1.0 + exp_f64(-2.0 * ax)) - LN2
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    pow_f64(10.0, db * 0.05)
}

#[inline]
fn linear_to_db(lin: f64) -> f64 {
    let safe = max_f64(abs_f64(lin), 1.0e-12);
    20.0 * (ln_f64(safe) / ln_f64(10.0))
}

#[inline]
fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AirExciterError {
    InvalidSampleRate,
    InvalidHighPassFreq,
    InvalidAirShelfFreq,
    InvalidSibilanceBand,
    InvalidDrive,
    InvalidTilt,
    InvalidEvenOddMix,
    InvalidMix,
    InvalidCeiling,
    InvalidDeEsserThreshold,
    InvalidDeEsserRatio,
    InvalidDeEsserTimes,
    InvalidBufferLength,
}

impl AirExciterError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidHighPassFreq => "高通边带频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidAirShelfFreq => "空气搁架频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidSibilanceBand => "齿音检测频段必须满足下限低于上限且均低于奈奎斯特频率",
            Self::InvalidDrive => "谐波驱动增益必须为有限值且处于 0.0 dB 至 24.0 dB 之间",
            Self::InvalidTilt => "频谱倾斜补偿量必须为有限值且处于 -6.0 dB 至 12.0 dB 之间",
            Self::InvalidEvenOddMix => "偶次与奇次谐波比例必须为有限值且处于 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿混合比例必须为有限值且处于 0.0 至 1.0 之间",
            Self::InvalidCeiling => "软限幅输出天花板必须为有限值且处于 -24.0 dB 至 0.0 dB 之间",
            Self::InvalidDeEsserThreshold => {
                "齿音抑制阈值必须为有限值且处于 -60.0 dB 至 0.0 dB 之间"
            }
            Self::InvalidDeEsserRatio => "齿音抑制压缩比必须为有限值且处于 1.0 至 20.0 之间",
            Self::InvalidDeEsserTimes => "齿音检测启动与释放时间必须为有限正数",
            Self::InvalidBufferLength => "声道缓冲区长度不一致或超出处理上限",
        }
    }
}

impl fmt::Display for AirExciterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Error for AirExciterError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirExciterParams {
    pub highpass_hz: f64,
    pub air_shelf_hz: f64,
    pub air_tilt_db: f64,
    pub drive_db: f64,
    pub even_odd_mix: f64,
    pub sibilance_low_hz: f64,
    pub sibilance_high_hz: f64,
    pub deesser_threshold_db: f64,
    pub deesser_ratio: f64,
    pub deesser_attack_ms: f64,
    pub deesser_release_ms: f64,
    pub ceiling_db: f64,
    pub mix: f64,
}

impl Default for AirExciterParams {
    fn default() -> Self {
        Self {
            highpass_hz: 3_500.0,
            air_shelf_hz: 10_000.0,
            air_tilt_db: 2.5,
            drive_db: 6.0,
            even_odd_mix: 0.45,
            sibilance_low_hz: 5_000.0,
            sibilance_high_hz: 9_500.0,
            deesser_threshold_db: -22.0,
            deesser_ratio: 4.0,
            deesser_attack_ms: 1.5,
            deesser_release_ms: 45.0,
            ceiling_db: -0.5,
            mix: 0.35,
        }
    }
}

impl AirExciterParams {
    pub fn validate(&self, sample_rate: f64) -> Result<(), AirExciterError> {
        if !sample_rate.is_finite() || !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
            return Err(AirExciterError::InvalidSampleRate);
        }
        let nyquist = sample_rate * 0.49;
        if !self.highpass_hz.is_finite() || self.highpass_hz <= 20.0 || self.highpass_hz >= nyquist
        {
            return Err(AirExciterError::InvalidHighPassFreq);
        }
        if !self.air_shelf_hz.is_finite()
            || self.air_shelf_hz <= 100.0
            || self.air_shelf_hz >= nyquist
        {
            return Err(AirExciterError::InvalidAirShelfFreq);
        }
        if !self.sibilance_low_hz.is_finite()
            || !self.sibilance_high_hz.is_finite()
            || self.sibilance_low_hz <= 500.0
            || self.sibilance_high_hz <= self.sibilance_low_hz
            || self.sibilance_high_hz >= nyquist
        {
            return Err(AirExciterError::InvalidSibilanceBand);
        }
        if !self.drive_db.is_finite() || !(0.0..=24.0).contains(&self.drive_db) {
            return Err(AirExciterError::InvalidDrive);
        }
        if !self.air_tilt_db.is_finite() || !(-6.0..=12.0).contains(&self.air_tilt_db) {
            return Err(AirExciterError::InvalidTilt);
        }
        if !self.even_odd_mix.is_finite() || !(0.0..=1.0).contains(&self.even_odd_mix) {
            return Err(AirExciterError::InvalidEvenOddMix);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(AirExciterError::InvalidMix);
        }
        if !self.ceiling_db.is_finite() || !(-24.0..=0.0).contains(&self.ceiling_db) {
            return Err(AirExciterError::InvalidCeiling);
        }
        if !self.deesser_threshold_db.is_finite()
            || !(-60.0..=0.0).contains(&self.deesser_threshold_db)
        {
            return Err(AirExciterError::InvalidDeEsserThreshold);
        }
        if !self.deesser_ratio.is_finite() || !(1.0..=20.0).contains(&self.deesser_ratio) {
            return Err(AirExciterError::InvalidDeEsserRatio);
        }
        if !self.deesser_attack_ms.is_finite()
            || !self.deesser_release_ms.is_finite()
            || self.deesser_attack_ms <= 0.05
            || self.deesser_release_ms <= 0.5
        {
            return Err(AirExciterError::InvalidDeEsserTimes);
        }
        Ok(())
    }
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
    fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn highpass(sample_rate: f64, freq_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * clamp_f64(freq_hz, 10.0, sample_rate * 0.49) / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * max_f64(q, 0.05));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / max_f64(a0, EPS_DENOM);
        Self {
            b0: ((1.0 + cos_w0) * 0.5) * inv_a0,
            b1: (-(1.0 + cos_w0)) * inv_a0,
            b2: ((1.0 + cos_w0) * 0.5) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn bandpass(sample_rate: f64, center_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * clamp_f64(center_hz, 20.0, sample_rate * 0.49) / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * max_f64(q, 0.1));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / max_f64(a0, EPS_DENOM);
        Self {
            b0: alpha * inv_a0,
            b1: 0.0,
            b2: -alpha * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn high_shelf(sample_rate: f64, freq_hz: f64, gain_db: f64, slope: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-4 {
            return Self::bypass();
        }
        let a = pow_f64(10.0, gain_db * 0.025);
        let w0 = 2.0 * PI * clamp_f64(freq_hz, 20.0, sample_rate * 0.49) / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let term = (a + 1.0 / a) * (1.0 / max_f64(slope, 0.1) - 1.0) + 2.0;
        let alpha = sin_w0 * 0.5 * sqrt_f64(max_f64(term, 1.0e-6));
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / max_f64(a0, EPS_DENOM);
        Self {
            b0: (a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha)) * inv_a0,
            b1: (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0)) * inv_a0,
            b2: (a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha)) * inv_a0,
            a1: (2.0 * ((a - 1.0) - (a + 1.0) * cos_w0)) * inv_a0,
            a2: ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0,
        }
    }

    fn allpass(sample_rate: f64, freq_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * clamp_f64(freq_hz, 10.0, sample_rate * 0.49) / sample_rate;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * max_f64(q, 0.05));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / max_f64(a0, EPS_DENOM);
        Self {
            b0: (1.0 - alpha) * inv_a0,
            b1: (-2.0 * cos_w0) * inv_a0,
            b2: (1.0 + alpha) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let s = sanitize_sample(x);
        let y = self.coeffs.b0 * s + self.z1;
        self.z1 = self.coeffs.b1 * s - self.coeffs.a1 * y + self.z2;
        self.z2 = self.coeffs.b2 * s - self.coeffs.a2 * y;
        sanitize_sample(y)
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    r: f64,
    x_prev: f64,
    y_prev: f64,
}

impl DcBlocker {
    fn new(sample_rate: f64, cutoff_hz: f64) -> Self {
        let w = 2.0 * PI * clamp_f64(cutoff_hz, 1.0, sample_rate * 0.1) / sample_rate;
        let r = clamp_f64(exp_f64(-w), 0.9, 0.9999);
        Self {
            r,
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let s = sanitize_sample(x);
        let y = s - self.x_prev + self.r * self.y_prev;
        self.x_prev = s;
        self.y_prev = sanitize_sample(y);
        self.y_prev
    }
}

#[derive(Debug, Clone, Copy)]
struct AdaaHarmonicExciter {
    x_prev_odd: f64,
    x_prev_even: f64,
    bias: f64,
    tanh_bias: f64,
}

impl AdaaHarmonicExciter {
    fn new(bias: f64) -> Self {
        Self {
            x_prev_odd: 0.0,
            x_prev_even: 0.0,
            bias,
            tanh_bias: tanh_f64(bias),
        }
    }

    fn reset(&mut self) {
        self.x_prev_odd = 0.0;
        self.x_prev_even = 0.0;
    }

    #[inline]
    fn f_odd_adaa(&mut self, x: f64) -> f64 {
        let dx = x - self.x_prev_odd;
        let y = if abs_f64(dx) < EPS_ADAA {
            tanh_f64(0.5 * (x + self.x_prev_odd))
        } else {
            (ln_cosh_f64(x) - ln_cosh_f64(self.x_prev_odd)) / dx
        };
        self.x_prev_odd = x;
        y
    }

    #[inline]
    fn f_even_adaa(&mut self, x: f64) -> f64 {
        let b = self.bias;
        let tb = self.tanh_bias;
        let dx = x - self.x_prev_even;
        let y = if abs_f64(dx) < EPS_ADAA {
            tanh_f64(0.5 * (x + self.x_prev_even) + b) - tb
        } else {
            let f1_curr = ln_cosh_f64(x + b) - x * tb;
            let f1_prev = ln_cosh_f64(self.x_prev_even + b) - self.x_prev_even * tb;
            (f1_curr - f1_prev) / dx
        };
        self.x_prev_even = x;
        y
    }

    #[inline]
    fn process(&mut self, x: f64, drive_gain: f64, even_odd_mix: f64) -> f64 {
        let driven = clamp_f64(sanitize_sample(x) * drive_gain, -16.0, 16.0);
        let odd = self.f_odd_adaa(driven);
        let even = self.f_even_adaa(driven);
        let blend = odd * (1.0 - even_odd_mix) + even * even_odd_mix;
        let norm = 1.0 / max_f64(sqrt_f64(drive_gain), 1.0);
        sanitize_sample(blend * norm)
    }
}

#[derive(Debug, Clone, Copy)]
struct AdaaSoftLimiter {
    ceiling: f64,
    x_prev: f64,
}

impl AdaaSoftLimiter {
    fn new(ceiling_db: f64) -> Self {
        Self {
            ceiling: clamp_f64(db_to_linear(ceiling_db), 0.0625, 1.0),
            x_prev: 0.0,
        }
    }

    fn set_ceiling_db(&mut self, ceiling_db: f64) {
        self.ceiling = clamp_f64(db_to_linear(ceiling_db), 0.0625, 1.0);
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> (f64, bool) {
        let s = sanitize_sample(x);
        let c = self.ceiling;
        let inv_c = 1.0 / c;
        let dx = s - self.x_prev;
        let y = if abs_f64(dx) < EPS_ADAA {
            c * tanh_f64(0.5 * (s + self.x_prev) * inv_c)
        } else {
            let f1_curr = c * c * ln_cosh_f64(s * inv_c);
            let f1_prev = c * c * ln_cosh_f64(self.x_prev * inv_c);
            (f1_curr - f1_prev) / dx
        };
        self.x_prev = s;
        let bounded = clamp_f64(sanitize_sample(y), -c, c);
        let limited = abs_f64(s) > c * 0.92;
        (bounded, limited)
    }
}

#[derive(Debug, Clone, Copy)]
struct SibilanceProtector {
    detector_l: BiquadState,
    detector_r: BiquadState,
    env: f64,
    attack_coeff: f64,
    release_coeff: f64,
    threshold_db: f64,
    ratio: f64,
}

impl SibilanceProtector {
    fn new(sample_rate: f64, params: &AirExciterParams) -> Self {
        let center = sqrt_f64(params.sibilance_low_hz * params.sibilance_high_hz);
        let bw = max_f64(params.sibilance_high_hz - params.sibilance_low_hz, 200.0);
        let q = clamp_f64(center / bw, 0.5, 8.0);
        let bp = BiquadCoeffs::bandpass(sample_rate, center, q);
        Self {
            detector_l: BiquadState::new(bp),
            detector_r: BiquadState::new(bp),
            env: 0.0,
            attack_coeff: exp_f64(
                -1.0 / max_f64(sample_rate * params.deesser_attack_ms * 0.001, 1.0),
            ),
            release_coeff: exp_f64(
                -1.0 / max_f64(sample_rate * params.deesser_release_ms * 0.001, 1.0),
            ),
            threshold_db: params.deesser_threshold_db,
            ratio: params.deesser_ratio,
        }
    }

    fn update(&mut self, sample_rate: f64, params: &AirExciterParams) {
        let center = sqrt_f64(params.sibilance_low_hz * params.sibilance_high_hz);
        let bw = max_f64(params.sibilance_high_hz - params.sibilance_low_hz, 200.0);
        let q = clamp_f64(center / bw, 0.5, 8.0);
        let bp = BiquadCoeffs::bandpass(sample_rate, center, q);
        self.detector_l.set_coeffs(bp);
        self.detector_r.set_coeffs(bp);
        self.attack_coeff =
            exp_f64(-1.0 / max_f64(sample_rate * params.deesser_attack_ms * 0.001, 1.0));
        self.release_coeff =
            exp_f64(-1.0 / max_f64(sample_rate * params.deesser_release_ms * 0.001, 1.0));
        self.threshold_db = params.deesser_threshold_db;
        self.ratio = params.deesser_ratio;
    }

    fn reset(&mut self) {
        self.detector_l.reset();
        self.detector_r.reset();
        self.env = 0.0;
    }

    #[inline]
    fn process_gain(&mut self, left: f64, right: f64) -> (f64, f64) {
        let sl = abs_f64(self.detector_l.process(left));
        let sr = abs_f64(self.detector_r.process(right));
        let peak = max_f64(sl, sr);
        let coeff = if peak > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env = coeff * self.env + (1.0 - coeff) * peak;
        let level_db = linear_to_db(self.env);
        let over = level_db - self.threshold_db;
        if over <= 0.0 {
            return (1.0, 0.0);
        }
        let slope = 1.0 - 1.0 / max_f64(self.ratio, 1.0);
        let reduction_db = clamp_f64(over * slope, 0.0, 24.0);
        (db_to_linear(-reduction_db), reduction_db)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AirExciterFrameOutput {
    pub left: f64,
    pub right: f64,
    pub sibilance_reduction_db: f64,
    pub harmonic_energy: f64,
    pub soft_limited: bool,
}

#[derive(Debug, Clone)]
pub struct SpectralTiltAirExciter {
    sample_rate: f64,
    params: AirExciterParams,
    drive_gain: f64,
    hp_l: BiquadState,
    hp_r: BiquadState,
    shelf_l: BiquadState,
    shelf_r: BiquadState,
    dry_ap_l: BiquadState,
    dry_ap_r: BiquadState,
    dc_l: DcBlocker,
    dc_r: DcBlocker,
    exciter_l: AdaaHarmonicExciter,
    exciter_r: AdaaHarmonicExciter,
    limiter_l: AdaaSoftLimiter,
    limiter_r: AdaaSoftLimiter,
    sibilance: SibilanceProtector,
}

impl SpectralTiltAirExciter {
    pub fn new(sample_rate: f64, params: AirExciterParams) -> Result<Self, AirExciterError> {
        params.validate(sample_rate)?;
        let lr_q = 1.0 / SQRT2;
        let hp = BiquadCoeffs::highpass(sample_rate, params.highpass_hz, lr_q);
        let shelf =
            BiquadCoeffs::high_shelf(sample_rate, params.air_shelf_hz, params.air_tilt_db, 0.85);
        let ap = BiquadCoeffs::allpass(sample_rate, params.highpass_hz, lr_q);
        Ok(Self {
            sample_rate,
            params,
            drive_gain: db_to_linear(params.drive_db),
            hp_l: BiquadState::new(hp),
            hp_r: BiquadState::new(hp),
            shelf_l: BiquadState::new(shelf),
            shelf_r: BiquadState::new(shelf),
            dry_ap_l: BiquadState::new(ap),
            dry_ap_r: BiquadState::new(ap),
            dc_l: DcBlocker::new(sample_rate, 25.0),
            dc_r: DcBlocker::new(sample_rate, 25.0),
            exciter_l: AdaaHarmonicExciter::new(0.65),
            exciter_r: AdaaHarmonicExciter::new(0.65),
            limiter_l: AdaaSoftLimiter::new(params.ceiling_db),
            limiter_r: AdaaSoftLimiter::new(params.ceiling_db),
            sibilance: SibilanceProtector::new(sample_rate, &params),
        })
    }

    pub fn set_params(&mut self, params: AirExciterParams) -> Result<(), AirExciterError> {
        params.validate(self.sample_rate)?;
        let lr_q = 1.0 / SQRT2;
        let hp = BiquadCoeffs::highpass(self.sample_rate, params.highpass_hz, lr_q);
        let shelf = BiquadCoeffs::high_shelf(
            self.sample_rate,
            params.air_shelf_hz,
            params.air_tilt_db,
            0.85,
        );
        let ap = BiquadCoeffs::allpass(self.sample_rate, params.highpass_hz, lr_q);
        self.hp_l.set_coeffs(hp);
        self.hp_r.set_coeffs(hp);
        self.shelf_l.set_coeffs(shelf);
        self.shelf_r.set_coeffs(shelf);
        self.dry_ap_l.set_coeffs(ap);
        self.dry_ap_r.set_coeffs(ap);
        self.limiter_l.set_ceiling_db(params.ceiling_db);
        self.limiter_r.set_ceiling_db(params.ceiling_db);
        self.sibilance.update(self.sample_rate, &params);
        self.drive_gain = db_to_linear(params.drive_db);
        self.params = params;
        Ok(())
    }

    pub fn params(&self) -> AirExciterParams {
        self.params
    }

    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    pub fn reset(&mut self) {
        self.hp_l.reset();
        self.hp_r.reset();
        self.shelf_l.reset();
        self.shelf_r.reset();
        self.dry_ap_l.reset();
        self.dry_ap_r.reset();
        self.dc_l.reset();
        self.dc_r.reset();
        self.exciter_l.reset();
        self.exciter_r.reset();
        self.limiter_l.reset();
        self.limiter_r.reset();
        self.sibilance.reset();
    }

    #[inline]
    pub fn process_frame_metrics(&mut self, left: f64, right: f64) -> AirExciterFrameOutput {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);

        let dry_l = self.dry_ap_l.process(in_l);
        let dry_r = self.dry_ap_r.process(in_r);

        let side_l = self.hp_l.process(in_l);
        let side_r = self.hp_r.process(in_r);

        let (deess_gain, reduction_db) = self.sibilance.process_gain(in_l, in_r);

        let exc_l = self.dc_l.process(self.exciter_l.process(
            side_l,
            self.drive_gain,
            self.params.even_odd_mix,
        ));
        let exc_r = self.dc_r.process(self.exciter_r.process(
            side_r,
            self.drive_gain,
            self.params.even_odd_mix,
        ));

        let wet_l = self.shelf_l.process(exc_l * deess_gain);
        let wet_r = self.shelf_r.process(exc_r * deess_gain);

        let harmonic_energy = 0.5 * (abs_f64(wet_l) + abs_f64(wet_r));

        let sum_l = dry_l + wet_l * self.params.mix;
        let sum_r = dry_r + wet_r * self.params.mix;

        let (out_l, lim_l) = self.limiter_l.process(sum_l);
        let (out_r, lim_r) = self.limiter_r.process(sum_r);

        AirExciterFrameOutput {
            left: out_l,
            right: out_r,
            sibilance_reduction_db: reduction_db,
            harmonic_energy,
            soft_limited: lim_l || lim_r,
        }
    }

    #[inline]
    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let frame = self.process_frame_metrics(left, right);
        (frame.left, frame.right)
    }

    #[inline]
    pub fn process_mono_sample(&mut self, input: f64) -> f64 {
        self.process_sample(input, input).0
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), AirExciterError> {
        if left.len() != right.len() || left.len() > MAX_BLOCK_LEN {
            return Err(AirExciterError::InvalidBufferLength);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }
}
