use std::f64::consts::PI;

use super::crossover_lr4::BiquadF64;
use super::params::{FOH_PEQ_BANDS_PER_WAY, FohPeqBandConfig, PeqFilterKind};

#[derive(Debug, Clone, Copy)]
pub struct PeqBandFilter {
    biquad: BiquadF64,
    active: bool,
}

impl PeqBandFilter {
    pub const fn bypassed() -> Self {
        Self {
            biquad: BiquadF64::identity(),
            active: false,
        }
    }

    pub fn reset(&mut self) {
        self.biquad.reset();
    }

    pub fn configure(&mut self, sample_rate_hz: f64, cfg: &FohPeqBandConfig) {
        match cfg.kind {
            PeqFilterKind::Bypass => {
                self.active = false;
                self.biquad = BiquadF64::identity();
            }
            PeqFilterKind::Bell => {
                if cfg.gain_db.abs() <= 1.0e-5 {
                    self.active = false;
                    self.biquad = BiquadF64::identity();
                    return;
                }
                self.active = true;
                configure_bell(&mut self.biquad, sample_rate_hz, cfg);
            }
            PeqFilterKind::LowShelf => {
                if cfg.gain_db.abs() <= 1.0e-5 {
                    self.active = false;
                    self.biquad = BiquadF64::identity();
                    return;
                }
                self.active = true;
                configure_low_shelf(&mut self.biquad, sample_rate_hz, cfg);
            }
            PeqFilterKind::HighShelf => {
                if cfg.gain_db.abs() <= 1.0e-5 {
                    self.active = false;
                    self.biquad = BiquadF64::identity();
                    return;
                }
                self.active = true;
                configure_high_shelf(&mut self.biquad, sample_rate_hz, cfg);
            }
            PeqFilterKind::AllPassSecondOrder => {
                self.active = true;
                self.biquad.set_allpass_second_order(
                    sample_rate_hz,
                    cfg.freq_hz as f64,
                    cfg.q as f64,
                );
            }
        }
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        if !self.active {
            return input;
        }
        self.biquad.process_sample(input)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PeqChain {
    bands: [PeqBandFilter; FOH_PEQ_BANDS_PER_WAY],
}

impl PeqChain {
    pub const fn bypassed() -> Self {
        Self {
            bands: [PeqBandFilter::bypassed(); FOH_PEQ_BANDS_PER_WAY],
        }
    }

    pub fn reset(&mut self) {
        for band in &mut self.bands {
            band.reset();
        }
    }

    pub fn update(
        &mut self,
        sample_rate_hz: u32,
        configs: &[FohPeqBandConfig; FOH_PEQ_BANDS_PER_WAY],
    ) {
        let sr = sample_rate_hz as f64;
        for (filter, cfg) in self.bands.iter_mut().zip(configs.iter()) {
            filter.configure(sr, cfg);
        }
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let mut x = input;
        for band in &mut self.bands {
            x = band.process_sample(x);
        }
        x
    }
}

fn configure_bell(biquad: &mut BiquadF64, sample_rate_hz: f64, cfg: &FohPeqBandConfig) {
    let fc = (cfg.freq_hz as f64).clamp(10.0, sample_rate_hz * 0.475);
    let q = (cfg.q as f64).clamp(0.1, 20.0);
    let gain_db = (cfg.gain_db as f64).clamp(-24.0, 24.0);
    let a = 10.0_f64.powf(gain_db / 40.0);
    let w0 = 2.0 * PI * fc / sample_rate_hz;
    let cos_w0 = w0.cos();
    let sin_w0 = w0.sin();
    let alpha = sin_w0 / (2.0 * q);
    let b0 = 1.0 + alpha * a;
    let b1 = -2.0 * cos_w0;
    let b2 = 1.0 - alpha * a;
    let a0 = 1.0 + alpha / a;
    let a1 = -2.0 * cos_w0;
    let a2 = 1.0 - alpha / a;
    biquad.set_coeffs(b0, b1, b2, a0, a1, a2);
}

fn configure_low_shelf(biquad: &mut BiquadF64, sample_rate_hz: f64, cfg: &FohPeqBandConfig) {
    let fc = (cfg.freq_hz as f64).clamp(10.0, sample_rate_hz * 0.475);
    let q = (cfg.q as f64).clamp(0.1, 10.0);
    let gain_db = (cfg.gain_db as f64).clamp(-24.0, 24.0);
    let a = 10.0_f64.powf(gain_db / 40.0);
    let w0 = 2.0 * PI * fc / sample_rate_hz;
    let cos_w0 = w0.cos();
    let sin_w0 = w0.sin();
    let alpha = sin_w0 / (2.0 * q);
    let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
    let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
    let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
    let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
    let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
    let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
    let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
    biquad.set_coeffs(b0, b1, b2, a0, a1, a2);
}

fn configure_high_shelf(biquad: &mut BiquadF64, sample_rate_hz: f64, cfg: &FohPeqBandConfig) {
    let fc = (cfg.freq_hz as f64).clamp(10.0, sample_rate_hz * 0.475);
    let q = (cfg.q as f64).clamp(0.1, 10.0);
    let gain_db = (cfg.gain_db as f64).clamp(-24.0, 24.0);
    let a = 10.0_f64.powf(gain_db / 40.0);
    let w0 = 2.0 * PI * fc / sample_rate_hz;
    let cos_w0 = w0.cos();
    let sin_w0 = w0.sin();
    let alpha = sin_w0 / (2.0 * q);
    let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
    let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
    let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
    let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
    let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
    let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
    let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
    biquad.set_coeffs(b0, b1, b2, a0, a1, a2);
}
