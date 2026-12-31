use core::f32::consts::TAU;

use super::config::{OAE_DENORMAL_FLOOR, sanitize_alpha};

const TEOAE_FRAME_LEN: usize = 64;

pub fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample != 0.0 && (sample.is_subnormal() || sample.abs() < OAE_DENORMAL_FLOOR) {
        return (0.0, true);
    }
    (sample, false)
}

fn linear_to_dbfs(amplitude: f32) -> f32 {
    let clamped = amplitude.max(OAE_DENORMAL_FLOOR);
    20.0 * clamped.log10()
}

#[derive(Debug, Clone, Copy)]
pub struct OaeDemodulator {
    dp_freq_hz: f32,
    phase_dp: f32,
    inc_dp: f32,
    alpha: f32,
    iq_real_1: f32,
    iq_imag_1: f32,
    iq_real_2: f32,
    iq_imag_2: f32,
    noise_ema: f32,
    frame_a: [f32; TEOAE_FRAME_LEN],
    frame_b: [f32; TEOAE_FRAME_LEN],
    frame_idx: usize,
    filling_b: bool,
    frame_a_ready: bool,
    teoae_repro: f32,
}

impl OaeDemodulator {
    pub fn new(sample_rate_hz: f32, f1_hz: f32, f2_hz: f32, alpha: f32) -> Self {
        let dp_freq_hz = (2.0 * f1_hz - f2_hz).max(0.0);
        Self {
            dp_freq_hz,
            phase_dp: 0.0,
            inc_dp: TAU * dp_freq_hz / sample_rate_hz,
            alpha: sanitize_alpha(alpha),
            iq_real_1: 0.0,
            iq_imag_1: 0.0,
            iq_real_2: 0.0,
            iq_imag_2: 0.0,
            noise_ema: 0.0,
            frame_a: [0.0; TEOAE_FRAME_LEN],
            frame_b: [0.0; TEOAE_FRAME_LEN],
            frame_idx: 0,
            filling_b: false,
            frame_a_ready: false,
            teoae_repro: 0.0,
        }
    }

    pub fn dp_freq_hz(&self) -> f32 {
        self.dp_freq_hz
    }

    pub fn reset(&mut self) {
        self.phase_dp = 0.0;
        self.iq_real_1 = 0.0;
        self.iq_imag_1 = 0.0;
        self.iq_real_2 = 0.0;
        self.iq_imag_2 = 0.0;
        self.noise_ema = 0.0;
        self.frame_a = [0.0; TEOAE_FRAME_LEN];
        self.frame_b = [0.0; TEOAE_FRAME_LEN];
        self.frame_idx = 0;
        self.filling_b = false;
        self.frame_a_ready = false;
        self.teoae_repro = 0.0;
    }

    pub fn process_sample(&mut self, clean_input: f32) {
        let ref_cos = self.phase_dp.cos();
        let ref_sin = self.phase_dp.sin();

        let mix_real = 2.0 * clean_input * ref_cos;
        let mix_imag = -2.0 * clean_input * ref_sin;

        let one_minus_alpha = 1.0 - self.alpha;
        self.iq_real_1 = one_minus_alpha * self.iq_real_1 + self.alpha * mix_real;
        self.iq_imag_1 = one_minus_alpha * self.iq_imag_1 + self.alpha * mix_imag;
        self.iq_real_2 = one_minus_alpha * self.iq_real_2 + self.alpha * self.iq_real_1;
        self.iq_imag_2 = one_minus_alpha * self.iq_imag_2 + self.alpha * self.iq_imag_1;

        let (r2, _) = sanitize_sample(self.iq_real_2);
        let (i2, _) = sanitize_sample(self.iq_imag_2);
        self.iq_real_2 = r2;
        self.iq_imag_2 = i2;

        let reconstructed = self.iq_real_2 * ref_cos - self.iq_imag_2 * ref_sin;
        let residual = clean_input - reconstructed;
        let (clean_res, _) = sanitize_sample(residual * residual);
        self.noise_ema = one_minus_alpha * self.noise_ema + self.alpha * clean_res;
        let (clean_noise, _) = sanitize_sample(self.noise_ema);
        self.noise_ema = clean_noise;

        self.phase_dp += self.inc_dp;
        if self.phase_dp >= TAU {
            self.phase_dp -= TAU;
        }

        if self.filling_b {
            self.frame_b[self.frame_idx] = clean_input;
        } else {
            self.frame_a[self.frame_idx] = clean_input;
        }
        self.frame_idx += 1;
        if self.frame_idx == TEOAE_FRAME_LEN {
            self.frame_idx = 0;
            if self.filling_b {
                if self.frame_a_ready {
                    self.update_reproducibility();
                }
                self.filling_b = false;
            } else {
                self.frame_a_ready = true;
                self.filling_b = true;
            }
        }
    }

    fn update_reproducibility(&mut self) {
        let mut dot = 0.0_f32;
        let mut energy_a = 0.0_f32;
        let mut energy_b = 0.0_f32;
        let mut i = 0usize;
        while i < TEOAE_FRAME_LEN {
            let a = self.frame_a[i];
            let b = self.frame_b[i];
            dot += a * b;
            energy_a += a * a;
            energy_b += b * b;
            i += 1;
        }
        let denom = (energy_a * energy_b).sqrt();
        let raw_corr = if denom > OAE_DENORMAL_FLOOR {
            (dot / denom).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.teoae_repro = 0.5 * self.teoae_repro + 0.5 * raw_corr;
    }

    pub fn dp_level_dbfs(&self) -> f32 {
        let amp = (self.iq_real_2 * self.iq_real_2 + self.iq_imag_2 * self.iq_imag_2).sqrt();
        linear_to_dbfs(amp)
    }

    pub fn noise_floor_dbfs(&self) -> f32 {
        let rms = self.noise_ema.max(0.0).sqrt();
        linear_to_dbfs(rms)
    }

    pub fn teoae_reproducibility(&self) -> f32 {
        self.teoae_repro.clamp(0.0, 1.0)
    }
}
