use crate::smoother::flush_denormal;

use super::config::{MAX_LPC_ORDER, TELEMETRY_ENV_BINS};
use super::fft::{FFT_SIZE, FftPlan, SPECTRUM_BINS};

#[derive(Debug, Clone)]
pub struct FormantShaper {
    lpc_order: usize,
    autocorr: Vec<f64>,
    lpc_a: Vec<f64>,
    lpc_prev: Vec<f64>,
    fft_re: Vec<f64>,
    fft_im: Vec<f64>,
    dry_env: Vec<f64>,
    smooth_scratch: Vec<f64>,
    warped_env: Vec<f64>,
}

impl FormantShaper {
    pub fn new(lpc_order: usize) -> Self {
        let clamped_order = lpc_order.clamp(16, MAX_LPC_ORDER);
        Self {
            lpc_order: clamped_order,
            autocorr: vec![0.0; MAX_LPC_ORDER + 1],
            lpc_a: vec![0.0; MAX_LPC_ORDER + 1],
            lpc_prev: vec![0.0; MAX_LPC_ORDER + 1],
            fft_re: vec![0.0; FFT_SIZE],
            fft_im: vec![0.0; FFT_SIZE],
            dry_env: vec![1.0; SPECTRUM_BINS],
            smooth_scratch: vec![1.0; SPECTRUM_BINS],
            warped_env: vec![1.0; SPECTRUM_BINS],
        }
    }

    pub fn reset(&mut self) {
        self.autocorr.fill(0.0);
        self.lpc_a.fill(0.0);
        self.lpc_prev.fill(0.0);
        self.fft_re.fill(0.0);
        self.fft_im.fill(0.0);
        self.dry_env.fill(1.0);
        self.smooth_scratch.fill(1.0);
        self.warped_env.fill(1.0);
    }

    pub fn extract_dry_envelope(&mut self, windowed_frame: &[f64], fft: &FftPlan) {
        let n = windowed_frame.len().min(FFT_SIZE);
        let p = self.lpc_order;

        for lag in 0..=p {
            let mut sum = 0.0;
            let limit = n.saturating_sub(lag);
            for i in 0..limit {
                sum += windowed_frame[i] * windowed_frame[i + lag];
            }
            self.autocorr[lag] = flush_denormal(sum);
        }

        let r0 = self.autocorr[0];
        if !r0.is_finite() || r0 <= 1e-12 {
            self.dry_env.fill(1e-4);
            return;
        }

        self.autocorr[0] = r0 * (1.0 + 1e-4) + 1e-12;
        self.lpc_a.fill(0.0);
        self.lpc_prev.fill(0.0);
        self.lpc_a[0] = 1.0;
        self.lpc_prev[0] = 1.0;

        let mut err = self.autocorr[0];
        for m in 1..=p {
            let mut acc = self.autocorr[m];
            for j in 1..m {
                acc += self.lpc_prev[j] * self.autocorr[m - j];
            }
            let k = if err > 1e-12 {
                (-acc / err).clamp(-0.985, 0.985)
            } else {
                0.0
            };

            self.lpc_a[m] = k;
            for j in 1..m {
                self.lpc_a[j] = flush_denormal(self.lpc_prev[j] + k * self.lpc_prev[m - j]);
            }
            err = flush_denormal(err * (1.0 - k * k));
            for j in 0..=m {
                self.lpc_prev[j] = self.lpc_a[j];
            }
            if err <= 1e-12 {
                break;
            }
        }

        for i in 0..FFT_SIZE {
            self.fft_re[i] = 0.0;
            self.fft_im[i] = 0.0;
        }
        for j in 0..=p {
            self.fft_re[j] = self.lpc_a[j];
        }
        fft.forward(&mut self.fft_re, &mut self.fft_im);

        let gain = err.max(1e-12).sqrt();
        for k in 0..SPECTRUM_BINS {
            let denom = (self.fft_re[k] * self.fft_re[k] + self.fft_im[k] * self.fft_im[k])
                .sqrt()
                .max(1e-3);
            let env = (gain / denom).clamp(1e-5, 1e3);
            self.smooth_scratch[k] = env;
        }

        self.dry_env[0] = self.smooth_scratch[0];
        self.dry_env[SPECTRUM_BINS - 1] = self.smooth_scratch[SPECTRUM_BINS - 1];
        for k in 1..(SPECTRUM_BINS - 1) {
            self.dry_env[k] = flush_denormal(
                0.25 * self.smooth_scratch[k - 1]
                    + 0.50 * self.smooth_scratch[k]
                    + 0.25 * self.smooth_scratch[k + 1],
            );
        }
    }

    pub fn dry_envelope(&self) -> &[f64] {
        &self.dry_env
    }

    #[inline]
    pub fn sample_dry_envelope(&self, bin_pos: f64) -> f64 {
        let max_idx = (SPECTRUM_BINS - 1) as f64;
        let clamped = if bin_pos.is_finite() {
            bin_pos.clamp(0.0, max_idx)
        } else {
            0.0
        };
        let lo = clamped.floor() as usize;
        let hi = (lo + 1).min(SPECTRUM_BINS - 1);
        let frac = clamped - (lo as f64);
        self.dry_env[lo] + (self.dry_env[hi] - self.dry_env[lo]) * frac
    }

    pub fn warped_envelope(&self) -> &[f64] {
        &self.warped_env
    }

    pub fn compute_warped_envelope(
        &mut self,
        formant_shift_cents: f64,
        throat_length_ratio: f64,
    ) -> &[f64] {
        let alpha = 2.0_f64.powf(formant_shift_cents / 1200.0);
        let warp = (alpha * throat_length_ratio).clamp(0.25, 4.0);
        let inv_warp = 1.0 / warp;
        for k in 0..SPECTRUM_BINS {
            let src_bin = (k as f64) * inv_warp;
            self.warped_env[k] = self.sample_dry_envelope(src_bin);
        }
        &self.warped_env
    }

    pub fn write_telemetry_envelope(source_env: &[f64], dest: &mut [f32; TELEMETRY_ENV_BINS]) {
        if source_env.is_empty() {
            for slot in dest.iter_mut() {
                *slot = 0.0;
            }
            return;
        }
        let max_bin = (source_env.len() - 1) as f64;
        let mut peak = 1e-6_f64;
        for &v in source_env {
            if v.is_finite() && v > peak {
                peak = v;
            }
        }
        let inv_peak = 1.0 / peak;
        for (i, slot) in dest.iter_mut().enumerate() {
            let norm = (i as f64) / ((TELEMETRY_ENV_BINS - 1) as f64);
            let warped_pos = norm.powf(1.35) * max_bin;
            let lo = warped_pos.floor() as usize;
            let hi = (lo + 1).min(source_env.len() - 1);
            let frac = warped_pos - (lo as f64);
            let raw = source_env[lo] + (source_env[hi] - source_env[lo]) * frac;
            let scaled = (raw * inv_peak).clamp(0.0, 1.0);
            *slot = scaled as f32;
        }
    }
}
