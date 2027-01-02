#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_CROSSOVER_HZ: f64 = 10.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_FREQ_RATIO: f64 = 1.05;
const DENORMAL_THRESHOLD: f64 = 1.0e-25;
const EPSILON_MAG: f64 = 1.0e-18;

fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn sqrt_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return 0.0;
    }
    let bits = value.to_bits();
    let mut guess = f64::from_bits((bits >> 1) + 0x1ff8_0000_0000_0000);
    let mut iter = 0_u8;
    while iter < 7 {
        guess = 0.5 * (guess + value / guess);
        iter += 1;
    }
    guess
}

fn wrap_pi(mut angle: f64) -> f64 {
    if !angle.is_finite() {
        return 0.0;
    }
    if angle > PI || angle < -PI {
        let turns = ((angle + PI) / TAU) as i64;
        angle -= (turns as f64) * TAU;
    }
    while angle > PI {
        angle -= TAU;
    }
    while angle < -PI {
        angle += TAU;
    }
    angle
}

fn sin_poly(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1_u32;
    while n <= 9 {
        let d1 = (2 * n) as f64;
        let d2 = (2 * n + 1) as f64;
        term *= -x2 / (d1 * d2);
        sum += term;
        n += 1;
    }
    sum
}

fn cos_poly(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1_u32;
    while n <= 9 {
        let d1 = (2 * n - 1) as f64;
        let d2 = (2 * n) as f64;
        term *= -x2 / (d1 * d2);
        sum += term;
        n += 1;
    }
    sum
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let half_pi = core::f64::consts::FRAC_PI_2;
    let x = wrap_pi(angle);
    if x > half_pi {
        let r = PI - x;
        (sin_poly(r), -cos_poly(r))
    } else if x < -half_pi {
        let r = -PI - x;
        (sin_poly(r), -cos_poly(r))
    } else {
        (sin_poly(x), cos_poly(x))
    }
}

fn ln_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return f64::NEG_INFINITY;
    }
    let bits = value.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let exp = raw_exp - 1023;
    let mut m = f64::from_bits(mant_bits);
    let mut k = exp as f64;
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        k += 1.0;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = 0.0;
    let mut n = 0_u32;
    while n < 14 {
        sum += power / ((2 * n + 1) as f64);
        power *= t2;
        n += 1;
    }
    2.0 * sum + k * LN_2
}

fn log10_f64(value: f64) -> f64 {
    ln_f64(value) / LN_10
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    let half_pi = core::f64::consts::FRAC_PI_2;
    if x == 0.0 {
        if y > 0.0 {
            return half_pi;
        } else if y < 0.0 {
            return -half_pi;
        }
        return 0.0;
    }
    let r = y / x;
    let base = atan_small_or_large(r);
    if x > 0.0 {
        base
    } else if y >= 0.0 {
        base + PI
    } else {
        base - PI
    }
}

fn atan_unit(u: f64) -> f64 {
    let abs_u = abs_f64(u);
    let sign = if u < 0.0 { -1.0 } else { 1.0 };
    let k = 0.414_213_562_373_095_03;
    let (shifted, offset) = if abs_u > k {
        ((abs_u - 1.0) / (abs_u + 1.0), core::f64::consts::FRAC_PI_4)
    } else {
        (abs_u, 0.0)
    };
    let s2 = shifted * shifted;
    let mut power = shifted;
    let mut sum = 0.0;
    let mut n = 0_u32;
    while n < 16 {
        let term = power / ((2 * n + 1) as f64);
        if n % 2 == 0 {
            sum += term;
        } else {
            sum -= term;
        }
        power *= s2;
        n += 1;
    }
    sign * (offset + sum)
}

fn atan_small_or_large(r: f64) -> f64 {
    let half_pi = core::f64::consts::FRAC_PI_2;
    if abs_f64(r) <= 1.0 {
        atan_unit(r)
    } else if r > 0.0 {
        half_pi - atan_unit(1.0 / r)
    } else {
        -half_pi - atan_unit(1.0 / r)
    }
}

fn flush_denormal(value: f64) -> (f64, bool) {
    if !value.is_finite() {
        return (0.0, true);
    }
    if value != 0.0 && abs_f64(value) < DENORMAL_THRESHOLD {
        return (0.0, true);
    }
    (value, false)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossoverBand {
    Low = 0,
    LowMid = 1,
    HighMid = 2,
    High = 3,
}

impl CrossoverBand {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低频段",
            Self::LowMid => "中低频段",
            Self::HighMid => "中高频段",
            Self::High => "高频段",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CrossoverError {
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    NonFiniteFrequency {
        band_index: usize,
    },
    FrequencyOutOfRange {
        band_index: usize,
        freq_hz: f64,
        nyquist_hz: f64,
    },
    UnorderedFrequencies {
        crossovers_hz: [f64; 3],
    },
    MinimumSpacingViolation {
        lower_hz: f64,
        upper_hz: f64,
    },
}

impl CrossoverError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate { .. } => {
                "采样率必须为有限正数且处于 8000 Hz 至 768000 Hz 之间"
            }
            Self::NonFiniteFrequency { .. } => "分频点频率必须为有限数值",
            Self::FrequencyOutOfRange { .. } => "分频点频率必须大于最低门限且低于奈奎斯特上限",
            Self::UnorderedFrequencies { .. } => "四频段分频点必须严格满足低频 < 中低频 < 中高频",
            Self::MinimumSpacingViolation { .. } => "相邻分频点间距过小，请保持至少 5% 频率间隔",
        }
    }
}

impl fmt::Display for CrossoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效（{} Hz）：{}",
                    sample_rate_hz,
                    self.message_zh()
                )
            }
            Self::NonFiniteFrequency { band_index } => {
                write!(
                    f,
                    "第 {} 个分频点无效：{}",
                    band_index + 1,
                    self.message_zh()
                )
            }
            Self::FrequencyOutOfRange {
                band_index,
                freq_hz,
                nyquist_hz,
            } => {
                write!(
                    f,
                    "第 {} 个分频点越界（{} Hz，奈奎斯特 {} Hz）：{}",
                    band_index + 1,
                    freq_hz,
                    nyquist_hz,
                    self.message_zh()
                )
            }
            Self::UnorderedFrequencies { crossovers_hz } => {
                write!(
                    f,
                    "分频点顺序错误（[{}, {}, {}] Hz）：{}",
                    crossovers_hz[0],
                    crossovers_hz[1],
                    crossovers_hz[2],
                    self.message_zh()
                )
            }
            Self::MinimumSpacingViolation { lower_hz, upper_hz } => {
                write!(
                    f,
                    "相邻分频点过近（{} Hz 与 {} Hz）：{}",
                    lower_hz,
                    upper_hz,
                    self.message_zh()
                )
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverConfig {
    sample_rate_hz: f64,
    crossovers_hz: [f64; 3],
}

impl CrossoverConfig {
    pub fn new(
        sample_rate_hz: f64,
        low_hz: f64,
        mid_hz: f64,
        high_hz: f64,
    ) -> Result<Self, CrossoverError> {
        let cfg = Self {
            sample_rate_hz,
            crossovers_hz: [low_hz, mid_hz, high_hz],
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn default_mastering(sample_rate_hz: f64) -> Result<Self, CrossoverError> {
        Self::new(sample_rate_hz, 120.0, 800.0, 4_500.0)
    }

    pub fn validate(&self) -> Result<(), CrossoverError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CrossoverError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        let nyquist = 0.5 * self.sample_rate_hz;
        let max_freq = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        let mut idx = 0_usize;
        while idx < 3 {
            let freq = self.crossovers_hz[idx];
            if !freq.is_finite() {
                return Err(CrossoverError::NonFiniteFrequency { band_index: idx });
            }
            if freq < MIN_CROSSOVER_HZ || freq > max_freq {
                return Err(CrossoverError::FrequencyOutOfRange {
                    band_index: idx,
                    freq_hz: freq,
                    nyquist_hz: nyquist,
                });
            }
            idx += 1;
        }
        let f0 = self.crossovers_hz[0];
        let f1 = self.crossovers_hz[1];
        let f2 = self.crossovers_hz[2];
        if !(f0 < f1 && f1 < f2) {
            return Err(CrossoverError::UnorderedFrequencies {
                crossovers_hz: self.crossovers_hz,
            });
        }
        if f1 < f0 * MIN_FREQ_RATIO {
            return Err(CrossoverError::MinimumSpacingViolation {
                lower_hz: f0,
                upper_hz: f1,
            });
        }
        if f2 < f1 * MIN_FREQ_RATIO {
            return Err(CrossoverError::MinimumSpacingViolation {
                lower_hz: f1,
                upper_hz: f2,
            });
        }
        Ok(())
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn crossovers_hz(&self) -> [f64; 3] {
        self.crossovers_hz
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    fn add(self, other: Self) -> Self {
        Self {
            re: self.re + other.re,
            im: self.im + other.im,
        }
    }

    fn mul(self, other: Self) -> Self {
        Self {
            re: self.re * other.re - self.im * other.im,
            im: self.re * other.im + self.im * other.re,
        }
    }

    fn div(self, other: Self) -> Self {
        let denom = other.re * other.re + other.im * other.im;
        if denom <= EPSILON_MAG {
            return Self::new(0.0, 0.0);
        }
        Self {
            re: (self.re * other.re + self.im * other.im) / denom,
            im: (self.im * other.re - self.re * other.im) / denom,
        }
    }

    fn mag(self) -> f64 {
        sqrt_f64(self.re * self.re + self.im * self.im)
    }

    fn phase_rad(self) -> f64 {
        atan2_f64(self.im, self.re)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn lowpass_butterworth_2nd(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let clamped_sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let clamped_f = clamp_f64(freq_hz, MIN_CROSSOVER_HZ, clamped_sr * MAX_NYQUIST_RATIO);
        let omega = TAU * clamped_f / clamped_sr;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w * INV_SQRT_2;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (0.5 * one_minus_cos) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (0.5 * one_minus_cos) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn highpass_butterworth_2nd(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let clamped_sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let clamped_f = clamp_f64(freq_hz, MIN_CROSSOVER_HZ, clamped_sr * MAX_NYQUIST_RATIO);
        let omega = TAU * clamped_f / clamped_sr;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w * INV_SQRT_2;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (0.5 * one_plus_cos) * inv_a0,
            b1: -one_plus_cos * inv_a0,
            b2: (0.5 * one_plus_cos) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn allpass_butterworth_2nd(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let clamped_sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let clamped_f = clamp_f64(freq_hz, MIN_CROSSOVER_HZ, clamped_sr * MAX_NYQUIST_RATIO);
        let omega = TAU * clamped_f / clamped_sr;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w * INV_SQRT_2;
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 - alpha) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: (1.0 + alpha) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn eval_response(self, omega: f64) -> Complex {
        let (sin1, cos1) = sin_cos_f64(-omega);
        let (sin2, cos2) = sin_cos_f64(-2.0 * omega);
        let z1 = Complex::new(cos1, sin1);
        let z2 = Complex::new(cos2, sin2);
        let num = Complex::new(self.b0, 0.0)
            .add(Complex::new(self.b1 * z1.re, self.b1 * z1.im))
            .add(Complex::new(self.b2 * z2.re, self.b2 * z2.im));
        let den = Complex::new(1.0, 0.0)
            .add(Complex::new(self.a1 * z1.re, self.a1 * z1.im))
            .add(Complex::new(self.a2 * z2.re, self.a2 * z2.im));
        num.div(den)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, coeffs: BiquadCoeffs, flush_count: &mut u64) -> f64 {
        let (x, x_flushed) = flush_denormal(input);
        if x_flushed {
            *flush_count = flush_count.saturating_add(1);
        }
        let y_raw = coeffs.b0 * x + self.z1;
        let z1_raw = coeffs.b1 * x - coeffs.a1 * y_raw + self.z2;
        let z2_raw = coeffs.b2 * x - coeffs.a2 * y_raw;
        let (y, y_flushed) = flush_denormal(y_raw);
        let (z1, z1_flushed) = flush_denormal(z1_raw);
        let (z2, z2_flushed) = flush_denormal(z2_raw);
        if y_flushed {
            *flush_count = flush_count.saturating_add(1);
        }
        if z1_flushed {
            *flush_count = flush_count.saturating_add(1);
        }
        if z2_flushed {
            *flush_count = flush_count.saturating_add(1);
        }
        self.z1 = z1;
        self.z2 = z2;
        y
    }

    fn is_clean(&self) -> bool {
        let z1_ok =
            self.z1.is_finite() && (self.z1 == 0.0 || abs_f64(self.z1) >= DENORMAL_THRESHOLD);
        let z2_ok =
            self.z2.is_finite() && (self.z2 == 0.0 || abs_f64(self.z2) >= DENORMAL_THRESHOLD);
        z1_ok && z2_ok
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Lr4State {
    stage1: BiquadState,
    stage2: BiquadState,
}

impl Lr4State {
    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    fn process(&mut self, input: f64, coeffs: BiquadCoeffs, flush_count: &mut u64) -> f64 {
        let mid = self.stage1.process(input, coeffs, flush_count);
        self.stage2.process(mid, coeffs, flush_count)
    }

    fn is_clean(&self) -> bool {
        self.stage1.is_clean() && self.stage2.is_clean()
    }
}

#[derive(Debug, Clone, Copy)]
struct CrossoverCoeffs {
    lp_f0: BiquadCoeffs,
    hp_f0: BiquadCoeffs,
    ap_f0: BiquadCoeffs,
    lp_f1: BiquadCoeffs,
    hp_f1: BiquadCoeffs,
    ap_f1: BiquadCoeffs,
    lp_f2: BiquadCoeffs,
    hp_f2: BiquadCoeffs,
    ap_f2: BiquadCoeffs,
}

impl CrossoverCoeffs {
    fn from_config(config: CrossoverConfig) -> Self {
        let sr = config.sample_rate_hz();
        let [f0, f1, f2] = config.crossovers_hz();
        Self {
            lp_f0: BiquadCoeffs::lowpass_butterworth_2nd(f0, sr),
            hp_f0: BiquadCoeffs::highpass_butterworth_2nd(f0, sr),
            ap_f0: BiquadCoeffs::allpass_butterworth_2nd(f0, sr),
            lp_f1: BiquadCoeffs::lowpass_butterworth_2nd(f1, sr),
            hp_f1: BiquadCoeffs::highpass_butterworth_2nd(f1, sr),
            ap_f1: BiquadCoeffs::allpass_butterworth_2nd(f1, sr),
            lp_f2: BiquadCoeffs::lowpass_butterworth_2nd(f2, sr),
            hp_f2: BiquadCoeffs::highpass_butterworth_2nd(f2, sr),
            ap_f2: BiquadCoeffs::allpass_butterworth_2nd(f2, sr),
        }
    }

    fn band_response(&self, band: CrossoverBand, omega: f64) -> Complex {
        let lp1 = self.lp_f1.eval_response(omega);
        let lp1_4 = lp1.mul(lp1);
        let hp1 = self.hp_f1.eval_response(omega);
        let hp1_4 = hp1.mul(hp1);
        let ap0 = self.ap_f0.eval_response(omega);
        let ap2 = self.ap_f2.eval_response(omega);
        match band {
            CrossoverBand::Low => {
                let lp0 = self.lp_f0.eval_response(omega);
                let lp0_4 = lp0.mul(lp0);
                lp1_4.mul(ap2).mul(lp0_4)
            }
            CrossoverBand::LowMid => {
                let hp0 = self.hp_f0.eval_response(omega);
                let hp0_4 = hp0.mul(hp0);
                lp1_4.mul(ap2).mul(hp0_4)
            }
            CrossoverBand::HighMid => {
                let lp2 = self.lp_f2.eval_response(omega);
                let lp2_4 = lp2.mul(lp2);
                hp1_4.mul(ap0).mul(lp2_4)
            }
            CrossoverBand::High => {
                let hp2 = self.hp_f2.eval_response(omega);
                let hp2_4 = hp2.mul(hp2);
                hp1_4.mul(ap0).mul(hp2_4)
            }
        }
    }

    fn reference_allpass_response(&self, omega: f64) -> Complex {
        self.ap_f0
            .eval_response(omega)
            .mul(self.ap_f1.eval_response(omega))
            .mul(self.ap_f2.eval_response(omega))
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct FourWayBands {
    pub low: f64,
    pub low_mid: f64,
    pub high_mid: f64,
    pub high: f64,
}

impl FourWayBands {
    pub fn sum(self) -> f64 {
        self.low + self.low_mid + self.high_mid + self.high
    }

    pub fn as_array(self) -> [f64; 4] {
        [self.low, self.low_mid, self.high_mid, self.high]
    }

    pub fn as_f32_array(self) -> [f32; 4] {
        [
            self.low as f32,
            self.low_mid as f32,
            self.high_mid as f32,
            self.high as f32,
        ]
    }

    pub fn band(self, band: CrossoverBand) -> f64 {
        match band {
            CrossoverBand::Low => self.low,
            CrossoverBand::LowMid => self.low_mid,
            CrossoverBand::HighMid => self.high_mid,
            CrossoverBand::High => self.high,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct StereoFourWayBands {
    pub left: FourWayBands,
    pub right: FourWayBands,
}

#[derive(Debug, Clone, Copy, Default)]
struct ChannelState {
    lp_f1: Lr4State,
    hp_f1: Lr4State,
    ap_f2_low: BiquadState,
    ap_f0_high: BiquadState,
    lp_f0: Lr4State,
    hp_f0: Lr4State,
    lp_f2: Lr4State,
    hp_f2: Lr4State,
}

impl ChannelState {
    fn reset(&mut self) {
        self.lp_f1.reset();
        self.hp_f1.reset();
        self.ap_f2_low.reset();
        self.ap_f0_high.reset();
        self.lp_f0.reset();
        self.hp_f0.reset();
        self.lp_f2.reset();
        self.hp_f2.reset();
    }

    fn process(
        &mut self,
        input: f64,
        coeffs: &CrossoverCoeffs,
        flush_count: &mut u64,
    ) -> FourWayBands {
        let low_split = self.lp_f1.process(input, coeffs.lp_f1, flush_count);
        let high_split = self.hp_f1.process(input, coeffs.hp_f1, flush_count);
        let low_aligned = self.ap_f2_low.process(low_split, coeffs.ap_f2, flush_count);
        let high_aligned = self
            .ap_f0_high
            .process(high_split, coeffs.ap_f0, flush_count);
        let low = self.lp_f0.process(low_aligned, coeffs.lp_f0, flush_count);
        let low_mid = self.hp_f0.process(low_aligned, coeffs.hp_f0, flush_count);
        let high_mid = self.lp_f2.process(high_aligned, coeffs.lp_f2, flush_count);
        let high = self.hp_f2.process(high_aligned, coeffs.hp_f2, flush_count);
        FourWayBands {
            low,
            low_mid,
            high_mid,
            high,
        }
    }

    fn is_clean(&self) -> bool {
        self.lp_f1.is_clean()
            && self.hp_f1.is_clean()
            && self.ap_f2_low.is_clean()
            && self.ap_f0_high.is_clean()
            && self.lp_f0.is_clean()
            && self.hp_f0.is_clean()
            && self.lp_f2.is_clean()
            && self.hp_f2.is_clean()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MultibandLr4Crossover {
    config: CrossoverConfig,
    coeffs: CrossoverCoeffs,
    channels: [ChannelState; 2],
    flush_count: u64,
}

impl MultibandLr4Crossover {
    pub fn new(config: CrossoverConfig) -> Result<Self, CrossoverError> {
        config.validate()?;
        Ok(Self {
            config,
            coeffs: CrossoverCoeffs::from_config(config),
            channels: [ChannelState::default(), ChannelState::default()],
            flush_count: 0,
        })
    }

    pub fn config(&self) -> CrossoverConfig {
        self.config
    }

    pub fn update_config(&mut self, config: CrossoverConfig) -> Result<(), CrossoverError> {
        config.validate()?;
        self.config = config;
        self.coeffs = CrossoverCoeffs::from_config(config);
        Ok(())
    }

    pub fn set_crossovers(
        &mut self,
        low_hz: f64,
        mid_hz: f64,
        high_hz: f64,
    ) -> Result<(), CrossoverError> {
        let updated = CrossoverConfig::new(self.config.sample_rate_hz(), low_hz, mid_hz, high_hz)?;
        self.config = updated;
        self.coeffs = CrossoverCoeffs::from_config(updated);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.channels[0].reset();
        self.channels[1].reset();
        self.flush_count = 0;
    }

    pub fn process_sample_mono(&mut self, input: f64) -> FourWayBands {
        self.channels[0].process(input, &self.coeffs, &mut self.flush_count)
    }

    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> StereoFourWayBands {
        let left_bands = self.channels[0].process(left, &self.coeffs, &mut self.flush_count);
        let right_bands = self.channels[1].process(right, &self.coeffs, &mut self.flush_count);
        StereoFourWayBands {
            left: left_bands,
            right: right_bands,
        }
    }

    pub fn process_sample_f32_stereo(&mut self, left: f32, right: f32) -> [[f32; 4]; 2] {
        let bands = self.process_sample_stereo(left as f64, right as f64);
        [bands.left.as_f32_array(), bands.right.as_f32_array()]
    }

    pub fn process_block_stereo_sum(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> usize {
        let count = left_in
            .len()
            .min(right_in.len())
            .min(left_out.len())
            .min(right_out.len());
        let mut idx = 0_usize;
        while idx < count {
            let bands = self.process_sample_stereo(left_in[idx], right_in[idx]);
            left_out[idx] = bands.left.sum();
            right_out[idx] = bands.right.sum();
            idx += 1;
        }
        count
    }

    pub fn process_block_stereo_bands(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        out_left: &mut [&mut [f64]; 4],
        out_right: &mut [&mut [f64]; 4],
    ) -> usize {
        let mut count = left_in.len().min(right_in.len());
        let mut b = 0_usize;
        while b < 4 {
            count = count.min(out_left[b].len()).min(out_right[b].len());
            b += 1;
        }
        let mut idx = 0_usize;
        while idx < count {
            let bands = self.process_sample_stereo(left_in[idx], right_in[idx]);
            out_left[0][idx] = bands.left.low;
            out_left[1][idx] = bands.left.low_mid;
            out_left[2][idx] = bands.left.high_mid;
            out_left[3][idx] = bands.left.high;
            out_right[0][idx] = bands.right.low;
            out_right[1][idx] = bands.right.low_mid;
            out_right[2][idx] = bands.right.high_mid;
            out_right[3][idx] = bands.right.high;
            idx += 1;
        }
        count
    }

    pub fn process_block_f32_stereo_bands(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        out_left: &mut [[f32; 4]],
        out_right: &mut [[f32; 4]],
    ) -> usize {
        let count = left_in
            .len()
            .min(right_in.len())
            .min(out_left.len())
            .min(out_right.len());
        let mut idx = 0_usize;
        while idx < count {
            let bands = self.process_sample_f32_stereo(left_in[idx], right_in[idx]);
            out_left[idx] = bands[0];
            out_right[idx] = bands[1];
            idx += 1;
        }
        count
    }

    pub fn band_magnitude_db(&self, band: CrossoverBand, freq_hz: f64) -> f64 {
        let omega = TAU * clamp_f64(freq_hz, 0.0, 0.5 * self.config.sample_rate_hz())
            / self.config.sample_rate_hz();
        let mag = self.coeffs.band_response(band, omega).mag();
        20.0 * log10_f64(mag.max(EPSILON_MAG))
    }

    pub fn sum_magnitude_db(&self, freq_hz: f64) -> f64 {
        let omega = TAU * clamp_f64(freq_hz, 0.0, 0.5 * self.config.sample_rate_hz())
            / self.config.sample_rate_hz();
        let total = self
            .coeffs
            .band_response(CrossoverBand::Low, omega)
            .add(self.coeffs.band_response(CrossoverBand::LowMid, omega))
            .add(self.coeffs.band_response(CrossoverBand::HighMid, omega))
            .add(self.coeffs.band_response(CrossoverBand::High, omega));
        20.0 * log10_f64(total.mag().max(EPSILON_MAG))
    }

    pub fn phase_alignment_error_rad(&self, freq_hz: f64) -> f64 {
        let omega = TAU * clamp_f64(freq_hz, 0.0, 0.5 * self.config.sample_rate_hz())
            / self.config.sample_rate_hz();
        let low_pair = self
            .coeffs
            .band_response(CrossoverBand::Low, omega)
            .add(self.coeffs.band_response(CrossoverBand::LowMid, omega));
        let high_pair = self
            .coeffs
            .band_response(CrossoverBand::HighMid, omega)
            .add(self.coeffs.band_response(CrossoverBand::High, omega));
        let total = low_pair.add(high_pair);
        let reference = self.coeffs.reference_allpass_response(omega);
        abs_f64(wrap_pi(total.phase_rad() - reference.phase_rad()))
    }

    pub fn denormal_flush_count(&self) -> u64 {
        self.flush_count
    }

    pub fn is_state_clean(&self) -> bool {
        self.channels[0].is_clean() && self.channels[1].is_clean()
    }
}

#[cfg(test)]
mod tests;
