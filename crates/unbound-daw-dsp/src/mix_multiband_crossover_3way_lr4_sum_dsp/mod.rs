#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const BUTTERWORTH_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;
const NYQUIST_MARGIN_RATIO: f64 = 0.49;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossoverError {
    InvalidSampleRate,
    InvalidLowMidFrequency,
    InvalidMidHighFrequency,
    InvalidFrequencyOrder,
    InvalidBandGain,
    InvalidInputSample,
    BufferLengthMismatch,
}

impl CrossoverError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且不低于 8000 Hz",
            Self::InvalidLowMidFrequency => "低中分频点必须为有限正数且低于奈奎斯特上限",
            Self::InvalidMidHighFrequency => "中高分频点必须为有限正数且低于奈奎斯特上限",
            Self::InvalidFrequencyOrder => "低中分频点必须严格低于中高分频点",
            Self::InvalidBandGain => "频段增益必须为有限数值",
            Self::InvalidInputSample => "输入采样包含非有限数值",
            Self::BufferLengthMismatch => "输出缓冲长度与输入缓冲长度不一致",
        }
    }
}

impl fmt::Display for CrossoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverConfig {
    pub sample_rate_hz: f64,
    pub low_mid_hz: f64,
    pub mid_high_hz: f64,
    pub low_gain: f64,
    pub mid_gain: f64,
    pub high_gain: f64,
    pub low_mute: bool,
    pub mid_mute: bool,
    pub high_mute: bool,
    pub low_solo: bool,
    pub mid_solo: bool,
    pub high_solo: bool,
}

impl CrossoverConfig {
    pub fn new(
        sample_rate_hz: f64,
        low_mid_hz: f64,
        mid_high_hz: f64,
    ) -> Result<Self, CrossoverError> {
        let cfg = Self {
            sample_rate_hz,
            low_mid_hz,
            mid_high_hz,
            low_gain: 1.0,
            mid_gain: 1.0,
            high_gain: 1.0,
            low_mute: false,
            mid_mute: false,
            high_mute: false,
            low_solo: false,
            mid_solo: false,
            high_solo: false,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), CrossoverError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ {
            return Err(CrossoverError::InvalidSampleRate);
        }
        let max_freq = self.sample_rate_hz * NYQUIST_MARGIN_RATIO;
        if !self.low_mid_hz.is_finite() || self.low_mid_hz <= 0.0 || self.low_mid_hz >= max_freq {
            return Err(CrossoverError::InvalidLowMidFrequency);
        }
        if !self.mid_high_hz.is_finite() || self.mid_high_hz <= 0.0 || self.mid_high_hz >= max_freq
        {
            return Err(CrossoverError::InvalidMidHighFrequency);
        }
        if self.low_mid_hz >= self.mid_high_hz {
            return Err(CrossoverError::InvalidFrequencyOrder);
        }
        if !self.low_gain.is_finite() || !self.mid_gain.is_finite() || !self.high_gain.is_finite() {
            return Err(CrossoverError::InvalidBandGain);
        }
        Ok(())
    }

    fn effective_gains(self) -> (f64, f64, f64) {
        let any_solo = self.low_solo || self.mid_solo || self.high_solo;
        let low_on = if any_solo {
            self.low_solo && !self.low_mute
        } else {
            !self.low_mute
        };
        let mid_on = if any_solo {
            self.mid_solo && !self.mid_mute
        } else {
            !self.mid_mute
        };
        let high_on = if any_solo {
            self.high_solo && !self.high_mute
        } else {
            !self.high_mute
        };
        (
            if low_on { self.low_gain } else { 0.0 },
            if mid_on { self.mid_gain } else { 0.0 },
            if high_on { self.high_gain } else { 0.0 },
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CrossoverBands {
    pub low: f64,
    pub mid: f64,
    pub high: f64,
}

impl CrossoverBands {
    pub fn sum(self) -> f64 {
        self.low + self.mid + self.high
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Complex {
    re: f64,
    im: f64,
}

impl Complex {
    fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }

    fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }

    fn div(self, rhs: Self) -> Self {
        let denom = rhs.re * rhs.re + rhs.im * rhs.im;
        if denom == 0.0 {
            return Self { re: 0.0, im: 0.0 };
        }
        Self {
            re: (self.re * rhs.re + self.im * rhs.im) / denom,
            im: (self.im * rhs.re - self.re * rhs.im) / denom,
        }
    }

    fn mag_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    fn mag(self) -> f64 {
        sqrt_f64(self.mag_sq())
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
    fn lowpass(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let w0 = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1 = (1.0 - cos_w) * inv_a0;
        let b0 = 0.5 * b1;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn highpass(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let w0 = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let neg_b1 = (1.0 + cos_w) * inv_a0;
        let b0 = 0.5 * neg_b1;
        Self {
            b0,
            b1: -neg_b1,
            b2: b0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn allpass(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let w0 = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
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

    fn response(self, omega: f64) -> Complex {
        let (s1, c1) = sin_cos_f64(-omega);
        let (s2, c2) = sin_cos_f64(-2.0 * omega);
        let num = Complex {
            re: self.b0 + self.b1 * c1 + self.b2 * c2,
            im: self.b1 * s1 + self.b2 * s2,
        };
        let den = Complex {
            re: 1.0 + self.a1 * c1 + self.a2 * c2,
            im: self.a1 * s1 + self.a2 * s2,
        };
        num.div(den)
    }
}

#[derive(Debug, Clone, Copy)]
struct Biquad {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl Biquad {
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

    fn process_sample(&mut self, input: f64) -> f64 {
        let out = self.coeffs.b0 * input + self.z1;
        self.z1 = self.coeffs.b1 * input - self.coeffs.a1 * out + self.z2;
        self.z2 = self.coeffs.b2 * input - self.coeffs.a2 * out;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4Filter {
    stage1: Biquad,
    stage2: Biquad,
}

impl Lr4Filter {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            stage1: Biquad::new(coeffs),
            stage2: Biquad::new(coeffs),
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.stage1.set_coeffs(coeffs);
        self.stage2.set_coeffs(coeffs);
    }

    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    fn process_sample(&mut self, input: f64) -> f64 {
        self.stage2
            .process_sample(self.stage1.process_sample(input))
    }

    fn response(&self, omega: f64) -> Complex {
        let r = self.stage1.coeffs.response(omega);
        r.mul(r)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Lr4Crossover3Way {
    config: CrossoverConfig,
    low_split_lp: Lr4Filter,
    low_split_hp: Lr4Filter,
    high_split_lp: Lr4Filter,
    high_split_hp: Lr4Filter,
    low_phase_ap: Biquad,
}

impl Lr4Crossover3Way {
    pub fn new(config: CrossoverConfig) -> Result<Self, CrossoverError> {
        config.validate()?;
        let lp1 = BiquadCoeffs::lowpass(config.low_mid_hz, config.sample_rate_hz);
        let hp1 = BiquadCoeffs::highpass(config.low_mid_hz, config.sample_rate_hz);
        let lp2 = BiquadCoeffs::lowpass(config.mid_high_hz, config.sample_rate_hz);
        let hp2 = BiquadCoeffs::highpass(config.mid_high_hz, config.sample_rate_hz);
        let ap2 = BiquadCoeffs::allpass(config.mid_high_hz, config.sample_rate_hz);
        Ok(Self {
            config,
            low_split_lp: Lr4Filter::new(lp1),
            low_split_hp: Lr4Filter::new(hp1),
            high_split_lp: Lr4Filter::new(lp2),
            high_split_hp: Lr4Filter::new(hp2),
            low_phase_ap: Biquad::new(ap2),
        })
    }

    pub fn config(&self) -> CrossoverConfig {
        self.config
    }

    fn update_coeffs(&mut self) {
        let lp1 = BiquadCoeffs::lowpass(self.config.low_mid_hz, self.config.sample_rate_hz);
        let hp1 = BiquadCoeffs::highpass(self.config.low_mid_hz, self.config.sample_rate_hz);
        let lp2 = BiquadCoeffs::lowpass(self.config.mid_high_hz, self.config.sample_rate_hz);
        let hp2 = BiquadCoeffs::highpass(self.config.mid_high_hz, self.config.sample_rate_hz);
        let ap2 = BiquadCoeffs::allpass(self.config.mid_high_hz, self.config.sample_rate_hz);
        self.low_split_lp.set_coeffs(lp1);
        self.low_split_hp.set_coeffs(hp1);
        self.high_split_lp.set_coeffs(lp2);
        self.high_split_hp.set_coeffs(hp2);
        self.low_phase_ap.set_coeffs(ap2);
    }

    pub fn set_frequencies(
        &mut self,
        low_mid_hz: f64,
        mid_high_hz: f64,
    ) -> Result<(), CrossoverError> {
        let mut next = self.config;
        next.low_mid_hz = low_mid_hz;
        next.mid_high_hz = mid_high_hz;
        next.validate()?;
        self.config = next;
        self.update_coeffs();
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), CrossoverError> {
        let mut next = self.config;
        next.sample_rate_hz = sample_rate_hz;
        next.validate()?;
        self.config = next;
        self.update_coeffs();
        Ok(())
    }

    pub fn set_band_gains(
        &mut self,
        low_gain: f64,
        mid_gain: f64,
        high_gain: f64,
    ) -> Result<(), CrossoverError> {
        let mut next = self.config;
        next.low_gain = low_gain;
        next.mid_gain = mid_gain;
        next.high_gain = high_gain;
        next.validate()?;
        self.config = next;
        Ok(())
    }

    pub fn set_band_mutes(&mut self, low_mute: bool, mid_mute: bool, high_mute: bool) {
        self.config.low_mute = low_mute;
        self.config.mid_mute = mid_mute;
        self.config.high_mute = high_mute;
    }

    pub fn set_band_solos(&mut self, low_solo: bool, mid_solo: bool, high_solo: bool) {
        self.config.low_solo = low_solo;
        self.config.mid_solo = mid_solo;
        self.config.high_solo = high_solo;
    }

    pub fn reset(&mut self) {
        self.low_split_lp.reset();
        self.low_split_hp.reset();
        self.high_split_lp.reset();
        self.high_split_hp.reset();
        self.low_phase_ap.reset();
    }

    pub fn process_sample(&mut self, input: f64) -> CrossoverBands {
        let (gl, gm, gh) = self.config.effective_gains();
        let low_raw = self.low_split_lp.process_sample(input);
        let low_aligned = self.low_phase_ap.process_sample(low_raw);
        let upper = self.low_split_hp.process_sample(input);
        let mid_raw = self.high_split_lp.process_sample(upper);
        let high_raw = self.high_split_hp.process_sample(upper);
        CrossoverBands {
            low: low_aligned * gl,
            mid: mid_raw * gm,
            high: high_raw * gh,
        }
    }

    pub fn process_sample_summed(&mut self, input: f64) -> f64 {
        self.process_sample(input).sum()
    }

    pub fn process_sample_checked(&mut self, input: f64) -> Result<CrossoverBands, CrossoverError> {
        if !input.is_finite() {
            return Err(CrossoverError::InvalidInputSample);
        }
        Ok(self.process_sample(input))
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
            return Err(CrossoverError::BufferLengthMismatch);
        }
        for i in 0..len {
            let bands = self.process_sample_checked(input[i])?;
            low_out[i] = bands.low;
            mid_out[i] = bands.mid;
            high_out[i] = bands.high;
        }
        Ok(())
    }

    pub fn process_block_summed(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), CrossoverError> {
        let len = input.len();
        if output.len() != len {
            return Err(CrossoverError::BufferLengthMismatch);
        }
        for i in 0..len {
            let bands = self.process_sample_checked(input[i])?;
            output[i] = bands.sum();
        }
        Ok(())
    }

    pub fn magnitude_response_sq(&self, freq_hz: f64) -> CrossoverBands {
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let (gl, gm, gh) = self.config.effective_gains();
        let lp1 = self.low_split_lp.response(omega);
        let hp1 = self.low_split_hp.response(omega);
        let lp2 = self.high_split_lp.response(omega);
        let hp2 = self.high_split_hp.response(omega);
        let ap2 = self.low_phase_ap.coeffs.response(omega);
        let low_r = lp1.mul(ap2);
        let mid_r = hp1.mul(lp2);
        let high_r = hp1.mul(hp2);
        CrossoverBands {
            low: low_r.mag_sq() * gl * gl,
            mid: mid_r.mag_sq() * gm * gm,
            high: high_r.mag_sq() * gh * gh,
        }
    }

    pub fn summed_magnitude_response(&self, freq_hz: f64) -> f64 {
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let (gl, gm, gh) = self.config.effective_gains();
        let lp1 = self.low_split_lp.response(omega);
        let hp1 = self.low_split_hp.response(omega);
        let lp2 = self.high_split_lp.response(omega);
        let hp2 = self.high_split_hp.response(omega);
        let ap2 = self.low_phase_ap.coeffs.response(omega);
        let low_r = lp1.mul(ap2);
        let mid_r = hp1.mul(lp2);
        let high_r = hp1.mul(hp2);
        let sum = Complex {
            re: low_r.re * gl,
            im: low_r.im * gl,
        }
        .add(Complex {
            re: mid_r.re * gm,
            im: mid_r.im * gm,
        })
        .add(Complex {
            re: high_r.re * gh,
            im: high_r.im * gh,
        });
        sum.mag()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Lr4Crossover3WayStereo {
    left: Lr4Crossover3Way,
    right: Lr4Crossover3Way,
}

impl Lr4Crossover3WayStereo {
    pub fn new(config: CrossoverConfig) -> Result<Self, CrossoverError> {
        let left = Lr4Crossover3Way::new(config)?;
        let right = Lr4Crossover3Way::new(config)?;
        Ok(Self { left, right })
    }

    pub fn set_frequencies(
        &mut self,
        low_mid_hz: f64,
        mid_high_hz: f64,
    ) -> Result<(), CrossoverError> {
        self.left.set_frequencies(low_mid_hz, mid_high_hz)?;
        self.right.set_frequencies(low_mid_hz, mid_high_hz)
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), CrossoverError> {
        self.left.set_sample_rate(sample_rate_hz)?;
        self.right.set_sample_rate(sample_rate_hz)
    }

    pub fn set_band_gains(
        &mut self,
        low_gain: f64,
        mid_gain: f64,
        high_gain: f64,
    ) -> Result<(), CrossoverError> {
        self.left.set_band_gains(low_gain, mid_gain, high_gain)?;
        self.right.set_band_gains(low_gain, mid_gain, high_gain)
    }

    pub fn set_band_mutes(&mut self, low_mute: bool, mid_mute: bool, high_mute: bool) {
        self.left.set_band_mutes(low_mute, mid_mute, high_mute);
        self.right.set_band_mutes(low_mute, mid_mute, high_mute);
    }

    pub fn set_band_solos(&mut self, low_solo: bool, mid_solo: bool, high_solo: bool) {
        self.left.set_band_solos(low_solo, mid_solo, high_solo);
        self.right.set_band_solos(low_solo, mid_solo, high_solo);
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (CrossoverBands, CrossoverBands) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_frame_summed(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (lb, rb) = self.process_frame(left, right);
        (lb.sum(), rb.sum())
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(), CrossoverError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(CrossoverError::BufferLengthMismatch);
        }
        for i in 0..len {
            let lb = self.left.process_sample_checked(left_in[i])?;
            let rb = self.right.process_sample_checked(right_in[i])?;
            left_out[i] = lb.sum();
            right_out[i] = rb.sum();
        }
        Ok(())
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return x;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    for _ in 0..6 {
        y = 0.5 * (y + x / y);
    }
    y
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    if (i as f64) > x {
        (i - 1) as f64
    } else {
        i as f64
    }
}

fn sin_poly(x: f64) -> f64 {
    let x2 = x * x;
    x * (1.0
        + x2 * (-1.0 / 6.0
            + x2 * (1.0 / 120.0
                + x2 * (-1.0 / 5_040.0
                    + x2 * (1.0 / 362_880.0
                        + x2 * (-1.0 / 39_916_800.0 + x2 * (1.0 / 6_227_020_800.0)))))))
}

fn cos_poly(x: f64) -> f64 {
    let x2 = x * x;
    1.0 + x2
        * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0
                        + x2 * (-1.0 / 3_628_800.0 + x2 * (1.0 / 479_001_600.0))))))
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = angle - TAU * floor_f64((angle + PI) / TAU);
    let mut negate_cos = false;
    if x > FRAC_PI_2 {
        x = PI - x;
        negate_cos = true;
    } else if x < -FRAC_PI_2 {
        x = -PI - x;
        negate_cos = true;
    }
    let (s, c) = if abs_f64(x) <= FRAC_PI_4 {
        (sin_poly(x), cos_poly(x))
    } else if x > 0.0 {
        let r = FRAC_PI_2 - x;
        (cos_poly(r), sin_poly(r))
    } else {
        let r = FRAC_PI_2 + x;
        (-cos_poly(r), sin_poly(r))
    };
    let c_out = if negate_cos { -c } else { c };
    (s, c_out)
}

#[cfg(test)]
mod tests;
