use std::f64::consts::{FRAC_1_SQRT_2, PI};

use crate::binaural_hrtf_dsp::error::{BinauralHrtfError, sanitize_sample, validate_sample_rate};
use crate::smoother::flush_denormal;

pub const DEFAULT_LFE_CUTOFF_HZ: f64 = 80.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfeCrossoverPreset {
    Hz60,
    Hz80,
    Hz100,
    Hz120,
}

impl LfeCrossoverPreset {
    pub const fn cutoff_hz(self) -> f64 {
        match self {
            Self::Hz60 => 60.0,
            Self::Hz80 => 80.0,
            Self::Hz100 => 100.0,
            Self::Hz120 => 120.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfeCrossoverConfig {
    pub cutoff_hz: f64,
    pub lfe_gain_db: f64,
    pub bypass: bool,
}

impl Default for LfeCrossoverConfig {
    fn default() -> Self {
        Self {
            cutoff_hz: DEFAULT_LFE_CUTOFF_HZ,
            lfe_gain_db: 0.0,
            bypass: false,
        }
    }
}

impl LfeCrossoverConfig {
    pub const fn from_preset(preset: LfeCrossoverPreset) -> Self {
        Self {
            cutoff_hz: preset.cutoff_hz(),
            lfe_gain_db: 0.0,
            bypass: false,
        }
    }

    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), BinauralHrtfError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        let max_cutoff = (sr * 0.4).min(500.0);
        if !self.cutoff_hz.is_finite() || !(20.0..=max_cutoff).contains(&self.cutoff_hz) {
            return Err(BinauralHrtfError::InvalidLfeCutoffHz {
                value: self.cutoff_hz,
            });
        }
        if !self.lfe_gain_db.is_finite() || !(-24.0..=12.0).contains(&self.lfe_gain_db) {
            return Err(BinauralHrtfError::InvalidLfeGainDb {
                value: self.lfe_gain_db,
            });
        }
        Ok(())
    }

    #[inline]
    pub fn lfe_gain_linear(&self) -> f64 {
        10.0_f64.powf(self.lfe_gain_db * 0.05)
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
    fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let fc = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let omega = 2.0 * PI * fc / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1 = (1.0 - cos_w) * inv_a0;
        Self {
            b0: b1 * 0.5,
            b1,
            b2: b1 * 0.5,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn butterworth_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let fc = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let omega = 2.0 * PI * fc / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1 = -(1.0 + cos_w) * inv_a0;
        Self {
            b0: -b1 * 0.5,
            b1,
            b2: -b1 * 0.5,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn complex_response(&self, freq_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
        let w = 2.0 * PI * freq_hz / sample_rate_hz;
        let c1 = w.cos();
        let s1 = -w.sin();
        let c2 = (2.0 * w).cos();
        let s2 = -(2.0 * w).sin();
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = self.b1 * s1 + self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = self.a1 * s1 + self.a2 * s2;
        let denom = den_re * den_re + den_im * den_im;
        if denom <= 1e-24 {
            return (0.0, 0.0);
        }
        (
            (num_re * den_re + num_im * den_im) / denom,
            (num_im * den_re - num_re * den_im) / denom,
        )
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    const fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, coeffs: &BiquadCoeffs) -> f64 {
        let x = sanitize_sample(input);
        let y = coeffs.b0 * x + self.z1;
        self.z1 = flush_denormal(coeffs.b1 * x - coeffs.a1 * y + self.z2);
        self.z2 = flush_denormal(coeffs.b2 * x - coeffs.a2 * y);
        flush_denormal(sanitize_sample(y))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Lr4CrossoverChannel {
    sample_rate_hz: f64,
    config: LfeCrossoverConfig,
    lp_coeffs: BiquadCoeffs,
    hp_coeffs: BiquadCoeffs,
    lp_s1: BiquadState,
    lp_s2: BiquadState,
    hp_s1: BiquadState,
    hp_s2: BiquadState,
}

impl Lr4CrossoverChannel {
    pub fn new(sample_rate_hz: f64, config: LfeCrossoverConfig) -> Result<Self, BinauralHrtfError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        config.validate(sr)?;
        Ok(Self {
            sample_rate_hz: sr,
            config,
            lp_coeffs: BiquadCoeffs::butterworth_lowpass(config.cutoff_hz, sr),
            hp_coeffs: BiquadCoeffs::butterworth_highpass(config.cutoff_hz, sr),
            lp_s1: BiquadState::zero(),
            lp_s2: BiquadState::zero(),
            hp_s1: BiquadState::zero(),
            hp_s2: BiquadState::zero(),
        })
    }

    pub fn set_config(&mut self, config: LfeCrossoverConfig) -> Result<(), BinauralHrtfError> {
        config.validate(self.sample_rate_hz)?;
        self.config = config;
        self.lp_coeffs = BiquadCoeffs::butterworth_lowpass(config.cutoff_hz, self.sample_rate_hz);
        self.hp_coeffs = BiquadCoeffs::butterworth_highpass(config.cutoff_hz, self.sample_rate_hz);
        Ok(())
    }

    pub fn config(&self) -> LfeCrossoverConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.lp_s1.reset();
        self.lp_s2.reset();
        self.hp_s1.reset();
        self.hp_s2.reset();
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> (f64, f64) {
        let x = sanitize_sample(input);
        if self.config.bypass {
            return (0.0, flush_denormal(x));
        }
        let lp1 = self.lp_s1.process(x, &self.lp_coeffs);
        let low = self.lp_s2.process(lp1, &self.lp_coeffs);
        let hp1 = self.hp_s1.process(x, &self.hp_coeffs);
        let high = self.hp_s2.process(hp1, &self.hp_coeffs);
        (low, high)
    }

    pub fn combined_magnitude_db(&self, freq_hz: f64) -> f64 {
        let (lp_re, lp_im) = self
            .lp_coeffs
            .complex_response(freq_hz, self.sample_rate_hz);
        let (hp_re, hp_im) = self
            .hp_coeffs
            .complex_response(freq_hz, self.sample_rate_hz);
        let lp2_re = lp_re * lp_re - lp_im * lp_im;
        let lp2_im = 2.0 * lp_re * lp_im;
        let hp2_re = hp_re * hp_re - hp_im * hp_im;
        let hp2_im = 2.0 * hp_re * hp_im;
        let sum_re = lp2_re + hp2_re;
        let sum_im = lp2_im + hp2_im;
        let mag = (sum_re * sum_re + sum_im * sum_im).sqrt().max(1e-12);
        20.0 * mag.log10()
    }
}
