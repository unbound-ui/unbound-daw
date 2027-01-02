#![cfg_attr(not(test), no_std)]

use core::f64::consts::PI;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 1.0;
const MIN_CUTOFF_HZ: f64 = 1.0;
const MAX_CUTOFF_NYQUIST_RATIO: f64 = 0.49;
const MIN_Q: f64 = 0.05;
const MAX_Q: f64 = 1000.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const HALF_PI: f64 = PI * 0.5;
const QUARTER_PI: f64 = PI * 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvfTptError {
    InvalidSampleRate,
    InvalidCutoff,
    InvalidQ,
    InvalidBufferLength,
    NonFiniteInput,
}

impl SvfTptError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限正数",
            Self::InvalidCutoff => "截止频率无效：必须为有限值且位于 (0, 0.49 * 采样率] 区间内",
            Self::InvalidQ => "品质因数 Q 无效：必须为有限值且位于 [0.05, 1000.0] 区间内",
            Self::InvalidBufferLength => "缓冲区长度不一致：输入与输出切片长度必须相等",
            Self::NonFiniteInput => "输入采样包含非有限数值（NaN 或 Inf）",
        }
    }
}

impl fmt::Display for SvfTptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvfOutputMode {
    Lowpass,
    Highpass,
    Bandpass,
    BandpassNormalized,
    Notch,
    Allpass,
    Peak,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvfTptConfig {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub q: f64,
    pub output_mode: SvfOutputMode,
}

impl Default for SvfTptConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            cutoff_hz: 1_000.0,
            q: 0.707_106_781_186_547_6,
            output_mode: SvfOutputMode::Lowpass,
        }
    }
}

impl SvfTptConfig {
    pub fn validate(&self) -> Result<(), SvfTptError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ {
            return Err(SvfTptError::InvalidSampleRate);
        }
        let max_cutoff = self.sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO;
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > max_cutoff
        {
            return Err(SvfTptError::InvalidCutoff);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(SvfTptError::InvalidQ);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SvfMultiOutput {
    pub lowpass: f64,
    pub highpass: f64,
    pub bandpass: f64,
    pub bandpass_unit_peak: f64,
    pub notch: f64,
    pub allpass: f64,
    pub peak: f64,
}

impl SvfMultiOutput {
    pub fn select(self, mode: SvfOutputMode) -> f64 {
        match mode {
            SvfOutputMode::Lowpass => self.lowpass,
            SvfOutputMode::Highpass => self.highpass,
            SvfOutputMode::Bandpass => self.bandpass,
            SvfOutputMode::BandpassNormalized => self.bandpass_unit_peak,
            SvfOutputMode::Notch => self.notch,
            SvfOutputMode::Allpass => self.allpass,
            SvfOutputMode::Peak => self.peak,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SvfTptCoeffs {
    g: f64,
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
}

impl SvfTptCoeffs {
    pub fn from_params(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Result<Self, SvfTptError> {
        let cfg = SvfTptConfig {
            sample_rate_hz,
            cutoff_hz,
            q,
            output_mode: SvfOutputMode::Lowpass,
        };
        cfg.validate()?;
        let g = tan_core(PI * cutoff_hz / sample_rate_hz);
        let k = 1.0 / q;
        let denom = 1.0 + g * (g + k);
        let a1 = 1.0 / denom;
        let a2 = g * a1;
        let a3 = g * a2;
        Ok(Self { g, k, a1, a2, a3 })
    }

    pub fn g(self) -> f64 {
        self.g
    }

    pub fn k(self) -> f64 {
        self.k
    }

    pub fn a1(self) -> f64 {
        self.a1
    }

    pub fn a2(self) -> f64 {
        self.a2
    }

    pub fn a3(self) -> f64 {
        self.a3
    }
}

#[derive(Debug, Clone)]
pub struct SvfTptFilter {
    config: SvfTptConfig,
    coeffs: SvfTptCoeffs,
    ic1eq: f64,
    ic2eq: f64,
    processed_samples: u64,
}

impl SvfTptFilter {
    pub fn new(config: SvfTptConfig) -> Result<Self, SvfTptError> {
        let coeffs = SvfTptCoeffs::from_params(config.sample_rate_hz, config.cutoff_hz, config.q)?;
        Ok(Self {
            config,
            coeffs,
            ic1eq: 0.0,
            ic2eq: 0.0,
            processed_samples: 0,
        })
    }

    pub fn set_params(&mut self, cutoff_hz: f64, q: f64) -> Result<(), SvfTptError> {
        let coeffs = SvfTptCoeffs::from_params(self.config.sample_rate_hz, cutoff_hz, q)?;
        self.config.cutoff_hz = cutoff_hz;
        self.config.q = q;
        self.coeffs = coeffs;
        Ok(())
    }

    pub fn set_output_mode(&mut self, mode: SvfOutputMode) {
        self.config.output_mode = mode;
    }

    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
        self.processed_samples = 0;
    }

    pub fn config(&self) -> SvfTptConfig {
        self.config
    }

    pub fn coeffs(&self) -> SvfTptCoeffs {
        self.coeffs
    }

    pub fn state(&self) -> (f64, f64) {
        (self.ic1eq, self.ic2eq)
    }

    pub fn processed_samples(&self) -> u64 {
        self.processed_samples
    }

    pub fn process_sample_multi(&mut self, input: f64) -> Result<SvfMultiOutput, SvfTptError> {
        if !input.is_finite() {
            return Err(SvfTptError::NonFiniteInput);
        }
        let v3 = input - self.ic2eq;
        let v1 = self.coeffs.a1 * self.ic1eq + self.coeffs.a2 * v3;
        let v2 = self.ic2eq + self.coeffs.a2 * self.ic1eq + self.coeffs.a3 * v3;
        let next_ic1 = flush_denormal(2.0 * v1 - self.ic1eq);
        let next_ic2 = flush_denormal(2.0 * v2 - self.ic2eq);
        self.ic1eq = next_ic1;
        self.ic2eq = next_ic2;
        self.processed_samples = self.processed_samples.saturating_add(1);

        let k_v1 = self.coeffs.k * v1;
        let lowpass = v2;
        let bandpass = v1;
        let bandpass_unit_peak = k_v1;
        let notch = input - k_v1;
        let highpass = notch - lowpass;
        let allpass = notch - k_v1;
        let peak = lowpass - highpass;

        Ok(SvfMultiOutput {
            lowpass,
            highpass,
            bandpass,
            bandpass_unit_peak,
            notch,
            allpass,
            peak,
        })
    }

    pub fn process_sample(&mut self, input: f64) -> Result<f64, SvfTptError> {
        let out = self.process_sample_multi(input)?;
        Ok(out.select(self.config.output_mode))
    }

    pub fn process_block(&mut self, input: &[f64], output: &mut [f64]) -> Result<(), SvfTptError> {
        if input.len() != output.len() {
            return Err(SvfTptError::InvalidBufferLength);
        }
        let mode = self.config.output_mode;
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample_multi(*src)?.select(mode);
        }
        Ok(())
    }

    pub fn process_block_multi(
        &mut self,
        input: &[f64],
        lowpass: &mut [f64],
        highpass: &mut [f64],
        bandpass: &mut [f64],
        notch: &mut [f64],
    ) -> Result<(), SvfTptError> {
        let len = input.len();
        if lowpass.len() != len
            || highpass.len() != len
            || bandpass.len() != len
            || notch.len() != len
        {
            return Err(SvfTptError::InvalidBufferLength);
        }
        for i in 0..len {
            let out = self.process_sample_multi(input[i])?;
            lowpass[i] = out.lowpass;
            highpass[i] = out.highpass;
            bandpass[i] = out.bandpass;
            notch[i] = out.notch;
        }
        Ok(())
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) -> Result<(), SvfTptError> {
        let mode = self.config.output_mode;
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_multi(*sample)?.select(mode);
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), SvfTptError> {
        if input.len() != output.len() {
            return Err(SvfTptError::InvalidBufferLength);
        }
        let mode = self.config.output_mode;
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample_multi(f64::from(*src))?.select(mode) as f32;
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct StereoSvfTptFilter {
    left: SvfTptFilter,
    right: SvfTptFilter,
}

impl StereoSvfTptFilter {
    pub fn new(config: SvfTptConfig) -> Result<Self, SvfTptError> {
        let left = SvfTptFilter::new(config)?;
        let right = SvfTptFilter::new(config)?;
        Ok(Self { left, right })
    }

    pub fn set_params(&mut self, cutoff_hz: f64, q: f64) -> Result<(), SvfTptError> {
        let coeffs = SvfTptCoeffs::from_params(self.left.config.sample_rate_hz, cutoff_hz, q)?;
        self.left.config.cutoff_hz = cutoff_hz;
        self.left.config.q = q;
        self.left.coeffs = coeffs;
        self.right.config.cutoff_hz = cutoff_hz;
        self.right.config.q = q;
        self.right.coeffs = coeffs;
        Ok(())
    }

    pub fn set_output_mode(&mut self, mode: SvfOutputMode) {
        self.left.set_output_mode(mode);
        self.right.set_output_mode(mode);
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame_multi(
        &mut self,
        left: f64,
        right: f64,
    ) -> Result<(SvfMultiOutput, SvfMultiOutput), SvfTptError> {
        let l = self.left.process_sample_multi(left)?;
        let r = self.right.process_sample_multi(right)?;
        Ok((l, r))
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(), SvfTptError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(SvfTptError::InvalidBufferLength);
        }
        for i in 0..len {
            left_out[i] = self.left.process_sample(left_in[i])?;
            right_out[i] = self.right.process_sample(right_in[i])?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SvfBlockMetrics {
    pub peak_abs: f64,
    pub rms: f64,
    pub sample_count: usize,
}

pub fn compute_block_metrics(samples: &[f64]) -> Result<SvfBlockMetrics, SvfTptError> {
    if samples.is_empty() {
        return Ok(SvfBlockMetrics::default());
    }
    let mut peak_abs = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for &sample in samples {
        if !sample.is_finite() {
            return Err(SvfTptError::NonFiniteInput);
        }
        let mag = abs_f64(sample);
        if mag > peak_abs {
            peak_abs = mag;
        }
        sum_sq += sample * sample;
    }
    let rms = sqrt_core(sum_sq / (samples.len() as f64));
    Ok(SvfBlockMetrics {
        peak_abs,
        rms,
        sample_count: samples.len(),
    })
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn sin_cos_small(x: f64) -> (f64, f64) {
    let x2 = x * x;
    let mut sin_term = x;
    let mut cos_term = 1.0_f64;
    let mut sin_sum = sin_term;
    let mut cos_sum = cos_term;
    let mut n = 1_u32;
    while n <= 12 {
        let two_n = (2 * n) as f64;
        cos_term *= -x2 / ((two_n - 1.0) * two_n);
        cos_sum += cos_term;
        sin_term *= -x2 / (two_n * (two_n + 1.0));
        sin_sum += sin_term;
        n += 1;
    }
    (sin_sum, cos_sum)
}

fn tan_core(x: f64) -> f64 {
    if x > QUARTER_PI {
        let (s, c) = sin_cos_small(HALF_PI - x);
        c / s
    } else {
        let (s, c) = sin_cos_small(x);
        s / c
    }
}

fn sqrt_core(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x } else { 1.0 };
    let mut i = 0_u32;
    while i < 48 {
        let next = 0.5 * (guess + x / guess);
        if abs_f64(next - guess) <= 1.0e-15 * next {
            return next;
        }
        guess = next;
        i += 1;
    }
    guess
}

#[cfg(test)]
mod tests;
