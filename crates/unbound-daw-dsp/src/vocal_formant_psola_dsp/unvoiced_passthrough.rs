use std::f64::consts::PI;

use super::telemetry::sanitize_f64;

#[derive(Debug, Clone)]
pub(crate) struct UnvoicedPassthroughDetector {
    hp_b0: f64,
    hp_b1: f64,
    hp_b2: f64,
    hp_a1: f64,
    hp_a2: f64,
    hp_z1: f64,
    hp_z2: f64,
    prev_sample: f64,
    energy_alpha: f64,
    mask_attack: f64,
    mask_release: f64,
    total_energy: f64,
    hf_energy: f64,
    zcr_ema: f64,
    mask_ema: f64,
}

impl UnvoicedPassthroughDetector {
    pub(crate) fn new(sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.max(8000.0);
        let cutoff = 4000.0_f64.min(sr * 0.42);
        let w0 = 2.0 * PI * cutoff / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * std::f64::consts::FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let hp_b0 = ((1.0 + cos_w0) * 0.5) / a0;
        let hp_b1 = -(1.0 + cos_w0) / a0;
        let hp_b2 = ((1.0 + cos_w0) * 0.5) / a0;
        let hp_a1 = (-2.0 * cos_w0) / a0;
        let hp_a2 = (1.0 - alpha) / a0;

        let energy_alpha = (1.0 - (-1.0 / (0.008 * sr).max(1.0)).exp()).clamp(1e-5, 1.0);
        let mask_attack = (1.0 - (-1.0 / (0.003 * sr).max(1.0)).exp()).clamp(1e-5, 1.0);
        let mask_release = (1.0 - (-1.0 / (0.015 * sr).max(1.0)).exp()).clamp(1e-5, 1.0);

        Self {
            hp_b0,
            hp_b1,
            hp_b2,
            hp_a1,
            hp_a2,
            hp_z1: 0.0,
            hp_z2: 0.0,
            prev_sample: 0.0,
            energy_alpha,
            mask_attack,
            mask_release,
            total_energy: 0.0,
            hf_energy: 0.0,
            zcr_ema: 0.0,
            mask_ema: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.hp_z1 = 0.0;
        self.hp_z2 = 0.0;
        self.prev_sample = 0.0;
        self.total_energy = 0.0;
        self.hf_energy = 0.0;
        self.zcr_ema = 0.0;
        self.mask_ema = 0.0;
    }

    #[inline]
    pub(crate) fn process_sample(
        &mut self,
        sample: f64,
        zcr_threshold: f64,
        hfr_threshold: f64,
        passthrough_amount: f64,
    ) -> f64 {
        let x = sanitize_f64(sample);
        let hp_out = sanitize_f64(self.hp_b0 * x + self.hp_z1);
        self.hp_z1 = sanitize_f64(self.hp_b1 * x - self.hp_a1 * hp_out + self.hp_z2);
        self.hp_z2 = sanitize_f64(self.hp_b2 * x - self.hp_a2 * hp_out);

        let crossing =
            if (x >= 0.0 && self.prev_sample < 0.0) || (x < 0.0 && self.prev_sample >= 0.0) {
                1.0
            } else {
                0.0
            };
        self.prev_sample = x;

        let x_sq = sanitize_f64(x * x);
        let hf_sq = sanitize_f64(hp_out * hp_out);
        self.total_energy =
            sanitize_f64(self.total_energy + (x_sq - self.total_energy) * self.energy_alpha);
        self.hf_energy =
            sanitize_f64(self.hf_energy + (hf_sq - self.hf_energy) * self.energy_alpha);
        self.zcr_ema = sanitize_f64(self.zcr_ema + (crossing - self.zcr_ema) * self.energy_alpha);

        let raw_mask = if self.total_energy <= 1e-9 {
            0.0
        } else {
            let hfr = (self.hf_energy / (self.total_energy + 1e-12)).clamp(0.0, 1.0);
            let z_thr = zcr_threshold.clamp(0.02, 0.95);
            let h_thr = hfr_threshold.clamp(0.02, 0.95);
            let z_lo = z_thr * 0.65;
            let z_span = (z_thr * 0.5).max(0.02);
            let h_lo = h_thr * 0.65;
            let h_span = (h_thr * 0.5).max(0.02);
            let z_score = ((self.zcr_ema - z_lo) / z_span).clamp(0.0, 1.0);
            let h_score = ((hfr - h_lo) / h_span).clamp(0.0, 1.0);
            z_score.max(h_score)
        };

        let coeff = if raw_mask > self.mask_ema {
            self.mask_attack
        } else {
            self.mask_release
        };
        self.mask_ema = sanitize_f64(self.mask_ema + (raw_mask - self.mask_ema) * coeff);
        (self.mask_ema * passthrough_amount.clamp(0.0, 1.0)).clamp(0.0, 1.0)
    }
}
