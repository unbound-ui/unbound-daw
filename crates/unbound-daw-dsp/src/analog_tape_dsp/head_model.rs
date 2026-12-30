use std::f64::consts::PI;

use crate::smoother::flush_denormal;

use super::config::{TapeEqStandard, TapeFormulaPhysics};
use super::error::sanitize_f64;

#[derive(Debug, Clone, Copy)]
pub struct BiquadFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Default for BiquadFilter {
    fn default() -> Self {
        Self::identity()
    }
}

impl BiquadFilter {
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn set_peaking(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) {
        if gain_db.abs() < 1e-6 {
            self.set_identity_coeffs();
            return;
        }
        let sr = sample_rate_hz.max(1.0);
        let fc = freq_hz.clamp(10.0, 0.45 * sr);
        let safe_q = q.max(0.1);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * safe_q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        self.set_normalized_coeffs(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_high_shelf(&mut self, sample_rate_hz: f64, freq_hz: f64, slope: f64, gain_db: f64) {
        if gain_db.abs() < 1e-6 {
            self.set_identity_coeffs();
            return;
        }
        let sr = sample_rate_hz.max(1.0);
        let fc = freq_hz.clamp(20.0, 0.45 * sr);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let safe_slope = slope.clamp(0.1, 2.0);
        let alpha = sin_w0
            * 0.5
            * ((a + 1.0 / a) * (1.0 / safe_slope - 1.0) + 2.0)
                .max(0.01)
                .sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        self.set_normalized_coeffs(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_low_pass(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64) {
        let sr = sample_rate_hz.max(1.0);
        if freq_hz >= 0.48 * sr {
            self.set_identity_coeffs();
            return;
        }
        let fc = freq_hz.clamp(20.0, 0.47 * sr);
        let safe_q = q.max(0.1);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * safe_q);

        let b0 = (1.0 - cos_w0) * 0.5;
        let b1 = 1.0 - cos_w0;
        let b2 = (1.0 - cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;

        self.set_normalized_coeffs(b0, b1, b2, a0, a1, a2);
    }

    fn set_identity_coeffs(&mut self) {
        self.b0 = 1.0;
        self.b1 = 0.0;
        self.b2 = 0.0;
        self.a1 = 0.0;
        self.a2 = 0.0;
    }

    fn set_normalized_coeffs(&mut self, b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) {
        let inv_a0 = if a0.abs() > 1e-12 { 1.0 / a0 } else { 1.0 };
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let out = self.b0 * x + self.z1;
        self.z1 = flush_denormal(self.b1 * x - self.a1 * out + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * out);
        flush_denormal(out)
    }

    pub fn magnitude_db(&self, sample_rate_hz: f64, freq_hz: f64) -> f64 {
        let w = 2.0 * PI * freq_hz / sample_rate_hz.max(1.0);
        let cos_w = w.cos();
        let sin_w = w.sin();
        let cos_2w = (2.0 * w).cos();
        let sin_2w = (2.0 * w).sin();

        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -self.b1 * sin_w - self.b2 * sin_2w;
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -self.a1 * sin_w - self.a2 * sin_2w;

        let num_mag2 = num_re * num_re + num_im * num_im;
        let den_mag2 = (den_re * den_re + den_im * den_im).max(1e-24);
        10.0 * (num_mag2 / den_mag2).max(1e-24).log10()
    }
}

pub fn emphasis_params(standard: TapeEqStandard) -> (f64, f64) {
    match standard {
        TapeEqStandard::Nab => (3_183.0, 5.5),
        TapeEqStandard::Ccir => (4_547.0, 4.0),
        TapeEqStandard::Aes => (9_095.0, 2.5),
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TapeEmphasisPair {
    pub pre: BiquadFilter,
    pub de: BiquadFilter,
}

impl TapeEmphasisPair {
    pub fn new(sample_rate_hz: f64, standard: TapeEqStandard) -> Self {
        let mut pair = Self {
            pre: BiquadFilter::identity(),
            de: BiquadFilter::identity(),
        };
        pair.update(sample_rate_hz, standard);
        pair
    }

    pub fn update(&mut self, sample_rate_hz: f64, standard: TapeEqStandard) {
        let (freq_hz, gain_db) = emphasis_params(standard);
        self.pre
            .set_high_shelf(sample_rate_hz, freq_hz, 0.75, gain_db);
        self.de
            .set_high_shelf(sample_rate_hz, freq_hz, 0.75, -gain_db);
    }

    pub fn reset(&mut self) {
        self.pre.reset();
        self.de.reset();
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HeadResponseModel {
    head_bump: BiquadFilter,
    gap_loss_lpf: BiquadFilter,
    gap_loss_shelf: BiquadFilter,
}

impl HeadResponseModel {
    pub fn new(sample_rate_hz: f64, physics: TapeFormulaPhysics, head_bump_db: f64) -> Self {
        let mut model = Self {
            head_bump: BiquadFilter::identity(),
            gap_loss_lpf: BiquadFilter::identity(),
            gap_loss_shelf: BiquadFilter::identity(),
        };
        model.update(sample_rate_hz, physics, head_bump_db);
        model
    }

    pub fn update(&mut self, sample_rate_hz: f64, physics: TapeFormulaPhysics, head_bump_db: f64) {
        self.head_bump.set_peaking(
            sample_rate_hz,
            physics.head_bump_freq_hz,
            physics.head_bump_q,
            head_bump_db,
        );
        self.gap_loss_lpf
            .set_low_pass(sample_rate_hz, physics.gap_loss_cutoff_hz, 0.62);
        let shelf_cut_db = if physics.gap_loss_cutoff_hz < 14_000.0 {
            -2.4
        } else if physics.gap_loss_cutoff_hz < 20_000.0 {
            -1.0
        } else {
            -0.25
        };
        self.gap_loss_shelf.set_high_shelf(
            sample_rate_hz,
            physics.gap_loss_cutoff_hz * 0.62,
            0.7,
            shelf_cut_db,
        );
    }

    pub fn reset(&mut self) {
        self.head_bump.reset();
        self.gap_loss_lpf.reset();
        self.gap_loss_shelf.reset();
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let bumped = self.head_bump.process(input);
        let shelved = self.gap_loss_shelf.process(bumped);
        self.gap_loss_lpf.process(shelved)
    }

    pub fn magnitude_db(&self, sample_rate_hz: f64, freq_hz: f64) -> f64 {
        self.head_bump.magnitude_db(sample_rate_hz, freq_hz)
            + self.gap_loss_shelf.magnitude_db(sample_rate_hz, freq_hz)
            + self.gap_loss_lpf.magnitude_db(sample_rate_hz, freq_hz)
    }
}
