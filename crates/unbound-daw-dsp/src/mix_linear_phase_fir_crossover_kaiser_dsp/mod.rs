#![cfg_attr(not(test), no_std)]

use core::f64::consts::{LN_2, LN_10, PI};
use core::fmt;

const MIN_TAPS: usize = 15;
const MAX_TAPS: usize = 255;
const MAX_BANDS: usize = 4;
const MAX_CROSSOVERS: usize = 3;
const MAX_CHANNELS: usize = 2;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CUTOFF_HZ: f32 = 20.0;
const MIN_BETA: f32 = 0.0;
const MAX_BETA: f32 = 14.0;
const MIN_ATTENUATION_DB: f32 = 21.0;
const MAX_ATTENUATION_DB: f32 = 120.0;
const TWO_PI_F64: f64 = 2.0 * PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossoverError {
    InvalidSampleRate,
    InvalidTapCount,
    InvalidBandCount,
    InvalidChannelCount,
    InvalidCutoffFrequency,
    NonIncreasingCutoffs,
    InvalidBeta,
    InvalidAttenuation,
    InvalidTransitionWidth,
    InvalidBandIndex,
    InvalidChannelIndex,
    InvalidGain,
    BufferLengthMismatch,
    NonFiniteSample,
}

impl CrossoverError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 至 384000 Hz 之间且为有限值",
            Self::InvalidTapCount => "抽头数必须为 15 至 255 之间的奇数",
            Self::InvalidBandCount => "分频段数必须在 2 至 4 之间",
            Self::InvalidChannelCount => "声道数必须为 1 或 2",
            Self::InvalidCutoffFrequency => "分频频率必须为有限正数且低于奈奎斯特频率",
            Self::NonIncreasingCutoffs => "分频频率必须严格递增",
            Self::InvalidBeta => "凯泽窗 β 参数必须在 0 至 14 之间且为有限值",
            Self::InvalidAttenuation => "阻带衰减必须在 21 至 120 dB 之间且为有限值",
            Self::InvalidTransitionWidth => "过渡带宽度必须为有限正数且小于奈奎斯特频率",
            Self::InvalidBandIndex => "频段索引超出有效范围",
            Self::InvalidChannelIndex => "声道索引超出有效范围",
            Self::InvalidGain => "频段增益必须为有限值",
            Self::BufferLengthMismatch => "输入或输出缓冲区长度不一致",
            Self::NonFiniteSample => "音频样本包含非有限值",
        }
    }
}

impl fmt::Display for CrossoverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KaiserCrossoverConfig {
    pub sample_rate_hz: f32,
    pub tap_count: usize,
    pub band_count: usize,
    pub channel_count: usize,
    pub cutoffs_hz: [f32; MAX_CROSSOVERS],
    pub beta: f32,
}

impl KaiserCrossoverConfig {
    pub fn new_two_way(
        sample_rate_hz: f32,
        tap_count: usize,
        cutoff_hz: f32,
        beta: f32,
        channel_count: usize,
    ) -> Result<Self, CrossoverError> {
        let cfg = Self {
            sample_rate_hz,
            tap_count,
            band_count: 2,
            channel_count,
            cutoffs_hz: [cutoff_hz, 0.0, 0.0],
            beta,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn new_three_way(
        sample_rate_hz: f32,
        tap_count: usize,
        low_mid_hz: f32,
        mid_high_hz: f32,
        beta: f32,
        channel_count: usize,
    ) -> Result<Self, CrossoverError> {
        let cfg = Self {
            sample_rate_hz,
            tap_count,
            band_count: 3,
            channel_count,
            cutoffs_hz: [low_mid_hz, mid_high_hz, 0.0],
            beta,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn new_four_way(
        sample_rate_hz: f32,
        tap_count: usize,
        low_mid_hz: f32,
        mid_hz: f32,
        mid_high_hz: f32,
        beta: f32,
        channel_count: usize,
    ) -> Result<Self, CrossoverError> {
        let cfg = Self {
            sample_rate_hz,
            tap_count,
            band_count: 4,
            channel_count,
            cutoffs_hz: [low_mid_hz, mid_hz, mid_high_hz],
            beta,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn from_attenuation(
        sample_rate_hz: f32,
        band_count: usize,
        cutoffs_hz: &[f32],
        transition_hz: f32,
        attenuation_db: f32,
        channel_count: usize,
    ) -> Result<Self, CrossoverError> {
        if !(2..=MAX_BANDS).contains(&band_count) {
            return Err(CrossoverError::InvalidBandCount);
        }
        if cutoffs_hz.len() != band_count - 1 {
            return Err(CrossoverError::BufferLengthMismatch);
        }
        let beta = kaiser_beta_from_attenuation(attenuation_db)?;
        let tap_count = estimate_taps(sample_rate_hz, transition_hz, attenuation_db)?;
        let mut stored = [0.0f32; MAX_CROSSOVERS];
        let mut i = 0;
        while i < cutoffs_hz.len() {
            stored[i] = cutoffs_hz[i];
            i += 1;
        }
        let cfg = Self {
            sample_rate_hz,
            tap_count,
            band_count,
            channel_count,
            cutoffs_hz: stored,
            beta,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), CrossoverError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(CrossoverError::InvalidSampleRate);
        }
        if self.tap_count < MIN_TAPS || self.tap_count > MAX_TAPS || self.tap_count % 2 == 0 {
            return Err(CrossoverError::InvalidTapCount);
        }
        if !(2..=MAX_BANDS).contains(&self.band_count) {
            return Err(CrossoverError::InvalidBandCount);
        }
        if !(1..=MAX_CHANNELS).contains(&self.channel_count) {
            return Err(CrossoverError::InvalidChannelCount);
        }
        if !self.beta.is_finite() || self.beta < MIN_BETA || self.beta > MAX_BETA {
            return Err(CrossoverError::InvalidBeta);
        }
        let nyquist = 0.5 * self.sample_rate_hz;
        let active = self.band_count - 1;
        let mut prev = 0.0f32;
        let mut i = 0;
        while i < active {
            let fc = self.cutoffs_hz[i];
            if !fc.is_finite() || fc < MIN_CUTOFF_HZ || fc >= nyquist {
                return Err(CrossoverError::InvalidCutoffFrequency);
            }
            if i > 0 && fc <= prev {
                return Err(CrossoverError::NonIncreasingCutoffs);
            }
            prev = fc;
            i += 1;
        }
        Ok(())
    }

    pub fn group_delay_samples(&self) -> usize {
        (self.tap_count - 1) / 2
    }

    pub fn group_delay_ms(&self) -> f32 {
        (self.group_delay_samples() as f32) * 1_000.0 / self.sample_rate_hz
    }
}

pub fn kaiser_beta_from_attenuation(attenuation_db: f32) -> Result<f32, CrossoverError> {
    if !attenuation_db.is_finite()
        || attenuation_db < MIN_ATTENUATION_DB
        || attenuation_db > MAX_ATTENUATION_DB
    {
        return Err(CrossoverError::InvalidAttenuation);
    }
    let a = attenuation_db as f64;
    let beta = if a > 50.0 {
        0.1102 * (a - 8.7)
    } else if a >= 21.0 {
        let diff = a - 21.0;
        let term = if diff > 0.0 {
            exp_f64(0.4 * ln_f64(diff))
        } else {
            0.0
        };
        0.5842 * term + 0.07886 * diff
    } else {
        0.0
    };
    Ok((beta as f32).clamp(MIN_BETA, MAX_BETA))
}

pub fn estimate_taps(
    sample_rate_hz: f32,
    transition_hz: f32,
    attenuation_db: f32,
) -> Result<usize, CrossoverError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(CrossoverError::InvalidSampleRate);
    }
    if !attenuation_db.is_finite()
        || attenuation_db < MIN_ATTENUATION_DB
        || attenuation_db > MAX_ATTENUATION_DB
    {
        return Err(CrossoverError::InvalidAttenuation);
    }
    let nyquist = 0.5 * sample_rate_hz;
    if !transition_hz.is_finite() || transition_hz <= 0.0 || transition_hz >= nyquist {
        return Err(CrossoverError::InvalidTransitionWidth);
    }
    let dw = TWO_PI_F64 * (transition_hz as f64) / (sample_rate_hz as f64);
    let raw = ((attenuation_db as f64) - 8.0) / (2.285 * dw);
    let mut order = ceil_non_negative(raw);
    if order < MIN_TAPS - 1 {
        order = MIN_TAPS - 1;
    }
    if order % 2 != 0 {
        order += 1;
    }
    let mut taps = order + 1;
    if taps > MAX_TAPS {
        taps = MAX_TAPS;
    }
    Ok(taps)
}

#[derive(Clone, Debug)]
pub struct KaiserLinearPhaseCrossover {
    config: KaiserCrossoverConfig,
    coeffs: [[f32; MAX_TAPS]; MAX_BANDS],
    delay_lines: [[f32; MAX_TAPS]; MAX_CHANNELS],
    write_pos: [usize; MAX_CHANNELS],
    band_gains: [f32; MAX_BANDS],
    band_muted: [bool; MAX_BANDS],
    band_solo: [bool; MAX_BANDS],
}

impl KaiserLinearPhaseCrossover {
    pub fn new(config: KaiserCrossoverConfig) -> Result<Self, CrossoverError> {
        config.validate()?;
        let mut inst = Self {
            config,
            coeffs: [[0.0f32; MAX_TAPS]; MAX_BANDS],
            delay_lines: [[0.0f32; MAX_TAPS]; MAX_CHANNELS],
            write_pos: [0usize; MAX_CHANNELS],
            band_gains: [1.0f32; MAX_BANDS],
            band_muted: [false; MAX_BANDS],
            band_solo: [false; MAX_BANDS],
        };
        inst.rebuild_kernels();
        Ok(inst)
    }

    pub fn reconfigure(&mut self, config: KaiserCrossoverConfig) -> Result<(), CrossoverError> {
        config.validate()?;
        self.config = config;
        self.rebuild_kernels();
        self.reset();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.delay_lines = [[0.0f32; MAX_TAPS]; MAX_CHANNELS];
        self.write_pos = [0usize; MAX_CHANNELS];
    }

    pub fn config(&self) -> &KaiserCrossoverConfig {
        &self.config
    }

    pub fn group_delay_samples(&self) -> usize {
        self.config.group_delay_samples()
    }

    pub fn band_coeffs(&self, band: usize) -> Result<&[f32], CrossoverError> {
        if band >= self.config.band_count {
            return Err(CrossoverError::InvalidBandIndex);
        }
        Ok(&self.coeffs[band][..self.config.tap_count])
    }

    pub fn set_band_gain(&mut self, band: usize, linear_gain: f32) -> Result<(), CrossoverError> {
        if band >= self.config.band_count {
            return Err(CrossoverError::InvalidBandIndex);
        }
        if !linear_gain.is_finite() {
            return Err(CrossoverError::InvalidGain);
        }
        self.band_gains[band] = linear_gain;
        Ok(())
    }

    pub fn band_gain(&self, band: usize) -> Result<f32, CrossoverError> {
        if band >= self.config.band_count {
            return Err(CrossoverError::InvalidBandIndex);
        }
        Ok(self.band_gains[band])
    }

    pub fn set_band_muted(&mut self, band: usize, muted: bool) -> Result<(), CrossoverError> {
        if band >= self.config.band_count {
            return Err(CrossoverError::InvalidBandIndex);
        }
        self.band_muted[band] = muted;
        Ok(())
    }

    pub fn is_band_muted(&self, band: usize) -> Result<bool, CrossoverError> {
        if band >= self.config.band_count {
            return Err(CrossoverError::InvalidBandIndex);
        }
        Ok(self.band_muted[band])
    }

    pub fn set_band_solo(&mut self, band: usize, solo: bool) -> Result<(), CrossoverError> {
        if band >= self.config.band_count {
            return Err(CrossoverError::InvalidBandIndex);
        }
        self.band_solo[band] = solo;
        Ok(())
    }

    pub fn is_band_solo(&self, band: usize) -> Result<bool, CrossoverError> {
        if band >= self.config.band_count {
            return Err(CrossoverError::InvalidBandIndex);
        }
        Ok(self.band_solo[band])
    }

    pub fn effective_band_gain(&self, band: usize) -> Result<f32, CrossoverError> {
        if band >= self.config.band_count {
            return Err(CrossoverError::InvalidBandIndex);
        }
        let mut any_solo = false;
        let mut b = 0;
        while b < self.config.band_count {
            if self.band_solo[b] {
                any_solo = true;
                break;
            }
            b += 1;
        }
        if any_solo && !self.band_solo[band] {
            return Ok(0.0);
        }
        if self.band_muted[band] {
            return Ok(0.0);
        }
        Ok(self.band_gains[band])
    }

    pub fn process_sample_split(
        &mut self,
        channel: usize,
        sample: f32,
        out_bands: &mut [f32],
    ) -> Result<(), CrossoverError> {
        if channel >= self.config.channel_count {
            return Err(CrossoverError::InvalidChannelIndex);
        }
        if !sample.is_finite() {
            return Err(CrossoverError::NonFiniteSample);
        }
        let band_count = self.config.band_count;
        if out_bands.len() != band_count {
            return Err(CrossoverError::BufferLengthMismatch);
        }
        let taps = self.config.tap_count;
        let wp = self.write_pos[channel];
        self.delay_lines[channel][wp] = sample;

        let mut b = 0;
        while b < band_count {
            let mut acc = 0.0f64;
            let mut k = 0;
            let mut idx = wp;
            while k < taps {
                acc += (self.coeffs[b][k] as f64) * (self.delay_lines[channel][idx] as f64);
                if idx == 0 {
                    idx = taps - 1;
                } else {
                    idx -= 1;
                }
                k += 1;
            }
            let gain = self.effective_band_gain(b)?;
            out_bands[b] = (acc as f32) * gain;
            b += 1;
        }

        self.write_pos[channel] = if wp + 1 == taps { 0 } else { wp + 1 };
        Ok(())
    }

    pub fn process_sample_sum(
        &mut self,
        channel: usize,
        sample: f32,
    ) -> Result<f32, CrossoverError> {
        let mut bands = [0.0f32; MAX_BANDS];
        let count = self.config.band_count;
        self.process_sample_split(channel, sample, &mut bands[..count])?;
        let mut total = 0.0f64;
        let mut b = 0;
        while b < count {
            total += bands[b] as f64;
            b += 1;
        }
        Ok(total as f32)
    }

    pub fn process_block_split(
        &mut self,
        channel: usize,
        input: &[f32],
        outputs: &mut [&mut [f32]],
    ) -> Result<(), CrossoverError> {
        if channel >= self.config.channel_count {
            return Err(CrossoverError::InvalidChannelIndex);
        }
        let band_count = self.config.band_count;
        if outputs.len() != band_count {
            return Err(CrossoverError::BufferLengthMismatch);
        }
        let len = input.len();
        let mut b = 0;
        while b < band_count {
            if outputs[b].len() != len {
                return Err(CrossoverError::BufferLengthMismatch);
            }
            b += 1;
        }
        let mut bands = [0.0f32; MAX_BANDS];
        let mut i = 0;
        while i < len {
            self.process_sample_split(channel, input[i], &mut bands[..band_count])?;
            let mut bb = 0;
            while bb < band_count {
                outputs[bb][i] = bands[bb];
                bb += 1;
            }
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_sum(
        &mut self,
        channel: usize,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), CrossoverError> {
        if channel >= self.config.channel_count {
            return Err(CrossoverError::InvalidChannelIndex);
        }
        if input.len() != output.len() {
            return Err(CrossoverError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            output[i] = self.process_sample_sum(channel, input[i])?;
            i += 1;
        }
        Ok(())
    }

    pub fn magnitude_response(&self, band: usize, freq_hz: f32) -> Result<f32, CrossoverError> {
        if band >= self.config.band_count {
            return Err(CrossoverError::InvalidBandIndex);
        }
        let nyquist = 0.5 * self.config.sample_rate_hz;
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > nyquist {
            return Err(CrossoverError::InvalidCutoffFrequency);
        }
        let (re, im) = self.eval_band_dtft(band, freq_hz);
        Ok(sqrt_f64(re * re + im * im) as f32)
    }

    pub fn magnitude_response_db(&self, band: usize, freq_hz: f32) -> Result<f32, CrossoverError> {
        let mag = self.magnitude_response(band, freq_hz)? as f64;
        let floored = if mag < 1e-6 { 1e-6 } else { mag };
        Ok((20.0 * ln_f64(floored) / LN_10) as f32)
    }

    pub fn sum_magnitude_response(&self, freq_hz: f32) -> Result<f32, CrossoverError> {
        let nyquist = 0.5 * self.config.sample_rate_hz;
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > nyquist {
            return Err(CrossoverError::InvalidCutoffFrequency);
        }
        let mut re = 0.0f64;
        let mut im = 0.0f64;
        let mut b = 0;
        while b < self.config.band_count {
            let gain = self.effective_band_gain(b)? as f64;
            let (bre, bim) = self.eval_band_dtft(b, freq_hz);
            re += gain * bre;
            im += gain * bim;
            b += 1;
        }
        Ok(sqrt_f64(re * re + im * im) as f32)
    }

    pub fn kernel_sum_peak_error(&self) -> f32 {
        let taps = self.config.tap_count;
        let center = (taps - 1) / 2;
        let mut peak = 0.0f64;
        let mut n = 0;
        while n < taps {
            let mut sum = 0.0f64;
            let mut b = 0;
            while b < self.config.band_count {
                sum += self.coeffs[b][n] as f64;
                b += 1;
            }
            let target = if n == center { 1.0 } else { 0.0 };
            let err = (sum - target).abs();
            if err > peak {
                peak = err;
            }
            n += 1;
        }
        peak as f32
    }

    pub fn kernel_symmetry_peak_error(&self, band: usize) -> Result<f32, CrossoverError> {
        if band >= self.config.band_count {
            return Err(CrossoverError::InvalidBandIndex);
        }
        let taps = self.config.tap_count;
        let mut peak = 0.0f32;
        let mut n = 0;
        while n < taps / 2 {
            let err = (self.coeffs[band][n] - self.coeffs[band][taps - 1 - n]).abs();
            if err > peak {
                peak = err;
            }
            n += 1;
        }
        Ok(peak)
    }

    pub fn kaiser_window_sample(&self, index: usize) -> Result<f32, CrossoverError> {
        let taps = self.config.tap_count;
        if index >= taps {
            return Err(CrossoverError::BufferLengthMismatch);
        }
        let beta = self.config.beta as f64;
        let denom = bessel_i0(beta);
        let m = (taps - 1) as f64;
        let ratio = (2.0 * (index as f64) / m) - 1.0;
        let inner = 1.0 - ratio * ratio;
        let arg = beta * sqrt_f64(if inner > 0.0 { inner } else { 0.0 });
        Ok((bessel_i0(arg) / denom) as f32)
    }

    fn eval_band_dtft(&self, band: usize, freq_hz: f32) -> (f64, f64) {
        let omega = TWO_PI_F64 * (freq_hz as f64) / (self.config.sample_rate_hz as f64);
        let taps = self.config.tap_count;
        let mut re = 0.0f64;
        let mut im = 0.0f64;
        let mut n = 0;
        while n < taps {
            let h = self.coeffs[band][n] as f64;
            let angle = omega * (n as f64);
            re += h * cos_f64(angle);
            im -= h * sin_f64(angle);
            n += 1;
        }
        (re, im)
    }

    fn rebuild_kernels(&mut self) {
        self.coeffs = [[0.0f32; MAX_TAPS]; MAX_BANDS];
        let taps = self.config.tap_count;
        let band_count = self.config.band_count;
        let num_cutoffs = band_count - 1;
        let center = (taps - 1) / 2;
        let sr = self.config.sample_rate_hz as f64;
        let beta = self.config.beta as f64;
        let mut lp_kernels = [[0.0f64; MAX_TAPS]; MAX_CROSSOVERS];

        let mut c = 0;
        while c < num_cutoffs {
            let fc = self.config.cutoffs_hz[c] as f64;
            design_lowpass_kaiser(taps, fc / sr, beta, &mut lp_kernels[c][..taps]);
            c += 1;
        }

        let mut n = 0;
        while n < taps {
            self.coeffs[0][n] = lp_kernels[0][n] as f32;
            let mut b = 1;
            while b < num_cutoffs {
                self.coeffs[b][n] = (lp_kernels[b][n] - lp_kernels[b - 1][n]) as f32;
                b += 1;
            }
            let delta = if n == center { 1.0 } else { 0.0 };
            self.coeffs[band_count - 1][n] = (delta - lp_kernels[num_cutoffs - 1][n]) as f32;
            n += 1;
        }
    }
}

fn design_lowpass_kaiser(taps: usize, norm_cutoff: f64, beta: f64, out: &mut [f64]) {
    let center = (taps - 1) as f64 * 0.5;
    let m = (taps - 1) as f64;
    let i0_beta = bessel_i0(beta);
    let mut sum = 0.0f64;
    let mut n = 0;
    while n < taps {
        let nf = n as f64;
        let shifted = nf - center;
        let ideal = 2.0 * norm_cutoff * sinc_norm(2.0 * norm_cutoff * shifted);
        let ratio = (2.0 * nf / m) - 1.0;
        let inner = 1.0 - ratio * ratio;
        let win = bessel_i0(beta * sqrt_f64(if inner > 0.0 { inner } else { 0.0 })) / i0_beta;
        let val = ideal * win;
        out[n] = val;
        sum += val;
        n += 1;
    }
    if sum.abs() > 1e-12 {
        let inv = 1.0 / sum;
        let mut n = 0;
        while n < taps {
            out[n] *= inv;
            n += 1;
        }
    }
}

fn sinc_norm(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0
    } else {
        let px = PI * x;
        sin_f64(px) / px
    }
}

fn bessel_i0(x: f64) -> f64 {
    let half_x = 0.5 * x.abs();
    let half_x_sq = half_x * half_x;
    let mut term = 1.0f64;
    let mut sum = 1.0f64;
    let mut k = 1u32;
    while k <= 64 {
        let kf = k as f64;
        term *= half_x_sq / (kf * kf);
        sum += term;
        if term < sum * 1e-15 {
            break;
        }
        k += 1;
    }
    sum
}

fn sin_f64(x: f64) -> f64 {
    let mut r = x % TWO_PI_F64;
    if r > PI {
        r -= TWO_PI_F64;
    } else if r < -PI {
        r += TWO_PI_F64;
    }
    let half_pi = 0.5 * PI;
    if r > half_pi {
        r = PI - r;
    } else if r < -half_pi {
        r = -PI - r;
    }
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut k = 1u32;
    while k <= 10 {
        let d1 = (2 * k) as f64;
        let d2 = (2 * k + 1) as f64;
        term *= -r2 / (d1 * d2);
        sum += term;
        k += 1;
    }
    sum
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + 0.5 * PI)
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = if x >= 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 40 {
        let next = 0.5 * (g + x / g);
        if (next - g).abs() <= g * 1e-15 {
            return next;
        }
        g = next;
        i += 1;
    }
    g
}

fn exp_f64(x: f64) -> f64 {
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -709.0 {
        return 0.0;
    }
    let k = round_to_i64(x / LN_2);
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0f64;
    let mut sum = 1.0f64;
    let mut i = 1u32;
    while i <= 24 {
        term *= r / (i as f64);
        sum += term;
        if term.abs() < 1e-16 * sum.abs() {
            break;
        }
        i += 1;
    }
    let mut scale = 1.0f64;
    let mut steps = if k >= 0 { k } else { -k };
    let base = if k >= 0 { 2.0f64 } else { 0.5f64 };
    while steps > 0 {
        scale *= base;
        steps -= 1;
    }
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp_biased = ((bits >> 52) & 0x7ff) as i64;
    let exp = exp_biased - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp;
    let sqrt2 = 1.414_213_562_373_095_1f64;
    if m > sqrt2 {
        m *= 0.5;
        e += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut k = 1u32;
    while k <= 20 {
        term *= y2;
        sum += term / ((2 * k + 1) as f64);
        k += 1;
    }
    2.0 * sum + (e as f64) * LN_2
}

fn round_to_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn ceil_non_negative(x: f64) -> usize {
    if x <= 0.0 {
        return 0;
    }
    let t = x as usize;
    if (t as f64) < x { t + 1 } else { t }
}

#[cfg(test)]
mod tests;
