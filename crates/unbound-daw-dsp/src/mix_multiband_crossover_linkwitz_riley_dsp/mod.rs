#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, FRAC_PI_4, PI};
use core::fmt;

const SQRT_2_VAL: f64 = 1.4142135623730951;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MIN_CROSSOVER_HZ: f64 = 10.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_BAND_SEPARATION_HZ: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossoverError {
    InvalidSampleRate,
    InvalidLowCrossover,
    InvalidHighCrossover,
    InvalidCrossoverOrder,
    InvalidBufferLength,
}

impl fmt::Display for CrossoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效，须为有限数且不低于 8000 Hz",
            Self::InvalidLowCrossover => "低中分频点无效，须位于 10 Hz 与 0.45 倍采样率之间",
            Self::InvalidHighCrossover => "中高分频点无效，须位于 10 Hz 与 0.45 倍采样率之间",
            Self::InvalidCrossoverOrder => "分频点顺序无效，中高分频点须高于低中分频点",
            Self::InvalidBufferLength => "输入与输出缓冲区长度不一致",
        };
        f.write_str(msg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverConfig {
    pub sample_rate: f64,
    pub low_hz: f64,
    pub high_hz: f64,
    pub align_low_phase: bool,
}

impl CrossoverConfig {
    pub fn new(sample_rate: f64, low_hz: f64, high_hz: f64) -> Result<Self, CrossoverError> {
        let cfg = Self {
            sample_rate,
            low_hz,
            high_hz,
            align_low_phase: true,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn with_phase_alignment(mut self, enabled: bool) -> Self {
        self.align_low_phase = enabled;
        self
    }

    pub fn validate(&self) -> Result<(), CrossoverError> {
        if !self.sample_rate.is_finite() || self.sample_rate < MIN_SAMPLE_RATE_HZ {
            return Err(CrossoverError::InvalidSampleRate);
        }
        let max_hz = self.sample_rate * MAX_NYQUIST_RATIO;
        if !self.low_hz.is_finite() || self.low_hz < MIN_CROSSOVER_HZ || self.low_hz > max_hz {
            return Err(CrossoverError::InvalidLowCrossover);
        }
        if !self.high_hz.is_finite() || self.high_hz < MIN_CROSSOVER_HZ || self.high_hz > max_hz {
            return Err(CrossoverError::InvalidHighCrossover);
        }
        if self.high_hz <= self.low_hz + MIN_BAND_SEPARATION_HZ {
            return Err(CrossoverError::InvalidCrossoverOrder);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandFrame {
    pub low: f64,
    pub mid: f64,
    pub high: f64,
}

impl BandFrame {
    pub fn sum(self) -> f64 {
        self.low + self.mid + self.high
    }
}

#[derive(Debug, Clone, Copy)]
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
        if denom == 0.0 {
            return Self::new(0.0, 0.0);
        }
        Self {
            re: (self.re * other.re + self.im * other.im) / denom,
            im: (self.im * other.re - self.re * other.im) / denom,
        }
    }

    fn mag(self) -> f64 {
        sqrt_core(self.re * self.re + self.im * self.im)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn butterworth_lowpass(sample_rate: f64, cutoff_hz: f64) -> Self {
        let k = tan_core(PI * cutoff_hz / sample_rate);
        let k2 = k * k;
        let denom = 1.0 + SQRT_2_VAL * k + k2;
        let inv = 1.0 / denom;
        Self {
            b0: k2 * inv,
            b1: 2.0 * k2 * inv,
            b2: k2 * inv,
            a1: 2.0 * (k2 - 1.0) * inv,
            a2: (1.0 - SQRT_2_VAL * k + k2) * inv,
        }
    }

    fn butterworth_highpass(sample_rate: f64, cutoff_hz: f64) -> Self {
        let k = tan_core(PI * cutoff_hz / sample_rate);
        let k2 = k * k;
        let denom = 1.0 + SQRT_2_VAL * k + k2;
        let inv = 1.0 / denom;
        Self {
            b0: inv,
            b1: -2.0 * inv,
            b2: inv,
            a1: 2.0 * (k2 - 1.0) * inv,
            a2: (1.0 - SQRT_2_VAL * k + k2) * inv,
        }
    }

    fn allpass_second_order(sample_rate: f64, cutoff_hz: f64) -> Self {
        let k = tan_core(PI * cutoff_hz / sample_rate);
        let k2 = k * k;
        let denom = 1.0 + SQRT_2_VAL * k + k2;
        let inv = 1.0 / denom;
        let a1 = 2.0 * (k2 - 1.0) * inv;
        let a2 = (1.0 - SQRT_2_VAL * k + k2) * inv;
        Self {
            b0: a2,
            b1: a1,
            b2: 1.0,
            a1,
            a2,
        }
    }

    fn eval_z(&self, omega: f64) -> Complex {
        let (s1, c1) = sin_cos_core(omega);
        let (s2, c2) = sin_cos_core(2.0 * omega);
        let z1 = Complex::new(c1, -s1);
        let z2 = Complex::new(c2, -s2);
        let num = Complex::new(self.b0, 0.0)
            .add(Complex::new(self.b1, 0.0).mul(z1))
            .add(Complex::new(self.b2, 0.0).mul(z2));
        let den = Complex::new(1.0, 0.0)
            .add(Complex::new(self.a1, 0.0).mul(z1))
            .add(Complex::new(self.a2, 0.0).mul(z2));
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

    fn process(&mut self, coeffs: &BiquadCoeffs, input: f64) -> f64 {
        let output = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * output + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * output;
        self.z1 = if next_z1.is_finite() { next_z1 } else { 0.0 };
        self.z2 = if next_z2.is_finite() { next_z2 } else { 0.0 };
        if output.is_finite() { output } else { 0.0 }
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

    fn process(&mut self, coeffs: &BiquadCoeffs, input: f64) -> f64 {
        let mid = self.stage1.process(coeffs, input);
        self.stage2.process(coeffs, mid)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Lr4Crossover3Band {
    config: CrossoverConfig,
    low_lp_coeffs: BiquadCoeffs,
    low_hp_coeffs: BiquadCoeffs,
    high_lp_coeffs: BiquadCoeffs,
    high_hp_coeffs: BiquadCoeffs,
    high_ap_coeffs: BiquadCoeffs,
    low_lp_state: Lr4State,
    low_hp_state: Lr4State,
    high_lp_state: Lr4State,
    high_hp_state: Lr4State,
    low_align_state: BiquadState,
}

impl Lr4Crossover3Band {
    pub fn new(config: CrossoverConfig) -> Result<Self, CrossoverError> {
        config.validate()?;
        let low_lp_coeffs = BiquadCoeffs::butterworth_lowpass(config.sample_rate, config.low_hz);
        let low_hp_coeffs = BiquadCoeffs::butterworth_highpass(config.sample_rate, config.low_hz);
        let high_lp_coeffs = BiquadCoeffs::butterworth_lowpass(config.sample_rate, config.high_hz);
        let high_hp_coeffs = BiquadCoeffs::butterworth_highpass(config.sample_rate, config.high_hz);
        let high_ap_coeffs = BiquadCoeffs::allpass_second_order(config.sample_rate, config.high_hz);
        Ok(Self {
            config,
            low_lp_coeffs,
            low_hp_coeffs,
            high_lp_coeffs,
            high_hp_coeffs,
            high_ap_coeffs,
            low_lp_state: Lr4State::default(),
            low_hp_state: Lr4State::default(),
            high_lp_state: Lr4State::default(),
            high_hp_state: Lr4State::default(),
            low_align_state: BiquadState::default(),
        })
    }

    pub fn config(&self) -> CrossoverConfig {
        self.config
    }

    pub fn set_frequencies(&mut self, low_hz: f64, high_hz: f64) -> Result<(), CrossoverError> {
        let next = CrossoverConfig {
            sample_rate: self.config.sample_rate,
            low_hz,
            high_hz,
            align_low_phase: self.config.align_low_phase,
        };
        next.validate()?;
        self.config = next;
        self.low_lp_coeffs = BiquadCoeffs::butterworth_lowpass(next.sample_rate, next.low_hz);
        self.low_hp_coeffs = BiquadCoeffs::butterworth_highpass(next.sample_rate, next.low_hz);
        self.high_lp_coeffs = BiquadCoeffs::butterworth_lowpass(next.sample_rate, next.high_hz);
        self.high_hp_coeffs = BiquadCoeffs::butterworth_highpass(next.sample_rate, next.high_hz);
        self.high_ap_coeffs = BiquadCoeffs::allpass_second_order(next.sample_rate, next.high_hz);
        Ok(())
    }

    pub fn set_phase_alignment(&mut self, enabled: bool) {
        self.config.align_low_phase = enabled;
    }

    pub fn reset(&mut self) {
        self.low_lp_state.reset();
        self.low_hp_state.reset();
        self.high_lp_state.reset();
        self.high_hp_state.reset();
        self.low_align_state.reset();
    }

    pub fn process_sample(&mut self, input: f64) -> BandFrame {
        let safe_input = if input.is_finite() { input } else { 0.0 };
        let low_raw = self.low_lp_state.process(&self.low_lp_coeffs, safe_input);
        let low = if self.config.align_low_phase {
            self.low_align_state.process(&self.high_ap_coeffs, low_raw)
        } else {
            low_raw
        };
        let mid_high = self.low_hp_state.process(&self.low_hp_coeffs, safe_input);
        let mid = self.high_lp_state.process(&self.high_lp_coeffs, mid_high);
        let high = self.high_hp_state.process(&self.high_hp_coeffs, mid_high);
        BandFrame { low, mid, high }
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        low_out: &mut [f64],
        mid_out: &mut [f64],
        high_out: &mut [f64],
    ) -> Result<(), CrossoverError> {
        let len = input.len();
        if low_out.len() != len || mid_out.len() != len || high_out.len() != len {
            return Err(CrossoverError::InvalidBufferLength);
        }
        let mut idx = 0;
        while idx < len {
            let frame = self.process_sample(input[idx]);
            low_out[idx] = frame.low;
            mid_out[idx] = frame.mid;
            high_out[idx] = frame.high;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_sum_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), CrossoverError> {
        if output.len() != input.len() {
            return Err(CrossoverError::InvalidBufferLength);
        }
        let mut idx = 0;
        while idx < input.len() {
            output[idx] = self.process_sample(input[idx]).sum();
            idx += 1;
        }
        Ok(())
    }

    fn band_responses_complex(&self, freq_hz: f64) -> (Complex, Complex, Complex) {
        let omega = 2.0 * PI * freq_hz / self.config.sample_rate;
        let h_low_lp = self.low_lp_coeffs.eval_z(omega);
        let h_low_lp2 = h_low_lp.mul(h_low_lp);
        let h_low = if self.config.align_low_phase {
            h_low_lp2.mul(self.high_ap_coeffs.eval_z(omega))
        } else {
            h_low_lp2
        };
        let h_low_hp = self.low_hp_coeffs.eval_z(omega);
        let h_low_hp2 = h_low_hp.mul(h_low_hp);
        let h_high_lp = self.high_lp_coeffs.eval_z(omega);
        let h_high_hp = self.high_hp_coeffs.eval_z(omega);
        let h_mid = h_low_hp2.mul(h_high_lp.mul(h_high_lp));
        let h_high = h_low_hp2.mul(h_high_hp.mul(h_high_hp));
        (h_low, h_mid, h_high)
    }

    pub fn band_magnitude_responses(&self, freq_hz: f64) -> BandFrame {
        let (h_low, h_mid, h_high) = self.band_responses_complex(freq_hz);
        BandFrame {
            low: h_low.mag(),
            mid: h_mid.mag(),
            high: h_high.mag(),
        }
    }

    pub fn sum_magnitude_response(&self, freq_hz: f64) -> f64 {
        let (h_low, h_mid, h_high) = self.band_responses_complex(freq_hz);
        h_low.add(h_mid).add(h_high).mag()
    }

    pub fn max_sum_ripple_db(&self, num_points: usize) -> f64 {
        if num_points == 0 {
            return 0.0;
        }
        let min_f = 20.0;
        let max_f = self.config.sample_rate * 0.45;
        let mut max_dev = 0.0;
        let mut idx = 0;
        while idx < num_points {
            let ratio = if num_points > 1 {
                idx as f64 / (num_points - 1) as f64
            } else {
                0.0
            };
            let freq = min_f + (max_f - min_f) * ratio;
            let mag = self.sum_magnitude_response(freq);
            let db = linear_to_db_approx(mag);
            let dev = abs_core(db);
            if dev > max_dev {
                max_dev = dev;
            }
            idx += 1;
        }
        max_dev
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Lr4Crossover3BandStereo {
    left: Lr4Crossover3Band,
    right: Lr4Crossover3Band,
}

impl Lr4Crossover3BandStereo {
    pub fn new(config: CrossoverConfig) -> Result<Self, CrossoverError> {
        let left = Lr4Crossover3Band::new(config)?;
        let right = Lr4Crossover3Band::new(config)?;
        Ok(Self { left, right })
    }

    pub fn set_frequencies(&mut self, low_hz: f64, high_hz: f64) -> Result<(), CrossoverError> {
        self.left.set_frequencies(low_hz, high_hz)?;
        self.right.set_frequencies(low_hz, high_hz)?;
        Ok(())
    }

    pub fn set_phase_alignment(&mut self, enabled: bool) {
        self.left.set_phase_alignment(enabled);
        self.right.set_phase_alignment(enabled);
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (BandFrame, BandFrame) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }
}

fn abs_core(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn sqrt_core(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 24 {
        let next = 0.5 * (g + x / g);
        if abs_core(next - g) <= 1.0e-15 * next {
            return next;
        }
        g = next;
        i += 1;
    }
    g
}

fn sin_poly(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1;
    while n <= 9 {
        let denom = ((2 * n) * (2 * n + 1)) as f64;
        term = -term * x2 / denom;
        sum += term;
        n += 1;
    }
    sum
}

fn cos_poly(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 9 {
        let denom = ((2 * n - 1) * (2 * n)) as f64;
        term = -term * x2 / denom;
        sum += term;
        n += 1;
    }
    sum
}

fn sin_cos_core(angle: f64) -> (f64, f64) {
    let two_pi = 2.0 * PI;
    let turns = (angle / two_pi) as i64;
    let mut x = angle - (turns as f64) * two_pi;
    while x > PI {
        x -= two_pi;
    }
    while x < -PI {
        x += two_pi;
    }
    let mut sign_s = 1.0;
    let mut sign_c = 1.0;
    if x < 0.0 {
        sign_s = -1.0;
        x = -x;
    }
    if x > FRAC_PI_2 {
        x = PI - x;
        sign_c = -1.0;
    }
    if x > FRAC_PI_4 {
        let y = FRAC_PI_2 - x;
        (sign_s * cos_poly(y), sign_c * sin_poly(y))
    } else {
        (sign_s * sin_poly(x), sign_c * cos_poly(x))
    }
}

fn tan_core(angle: f64) -> f64 {
    let (s, c) = sin_cos_core(angle);
    if abs_core(c) < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

fn ln_core(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -120.0;
    }
    let mut v = x;
    let mut exp = 0.0;
    while v > SQRT_2_VAL {
        v *= FRAC_1_SQRT_2;
        exp += 0.5;
    }
    while v < FRAC_1_SQRT_2 {
        v *= SQRT_2_VAL;
        exp -= 0.5;
    }
    let t = (v - 1.0) / (v + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut k = 3.0;
    let mut i = 0;
    while i < 12 {
        term *= t2;
        sum += term / k;
        k += 2.0;
        i += 1;
    }
    2.0 * sum + exp * 0.6931471805599453
}

fn linear_to_db_approx(mag: f64) -> f64 {
    if mag <= 1.0e-6 {
        return -120.0;
    }
    8.685889638065035 * ln_core(mag)
}

#[cfg(test)]
mod tests;
