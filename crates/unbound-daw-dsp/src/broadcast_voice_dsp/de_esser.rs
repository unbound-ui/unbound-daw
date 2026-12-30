use std::f64::consts::{LN_10, PI};

use crate::smoother::flush_denormal;

#[derive(Debug, Clone)]
pub struct DynamicNarrowbandDeEsser {
    sample_rate_hz: f64,
    threshold_db: f64,
    max_cut_db: f64,
    cos_w0: f64,
    alpha_peak: f64,
    sc_b0: f64,
    sc_b2: f64,
    sc_a1: f64,
    sc_a2: f64,
    sc_z1: f64,
    sc_z2: f64,
    eq_z1: f64,
    eq_z2: f64,
    env_sq: f64,
    gr_db: f64,
    alpha_env_att: f64,
    alpha_env_rel: f64,
    alpha_gr_att: f64,
    alpha_gr_rel: f64,
}

impl DynamicNarrowbandDeEsser {
    const SIDECHAIN_Q: f64 = 1.8;
    const PEAKING_Q: f64 = 2.0;

    pub fn new(sample_rate_hz: f64, freq_hz: f64, threshold_db: f64, max_cut_db: f64) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let mut instance = Self {
            sample_rate_hz: sr,
            threshold_db,
            max_cut_db: max_cut_db.max(0.0),
            cos_w0: 0.0,
            alpha_peak: 0.0,
            sc_b0: 0.0,
            sc_b2: 0.0,
            sc_a1: 0.0,
            sc_a2: 0.0,
            sc_z1: 0.0,
            sc_z2: 0.0,
            eq_z1: 0.0,
            eq_z2: 0.0,
            env_sq: 0.0,
            gr_db: 0.0,
            alpha_env_att: time_coeff(sr, 1.0),
            alpha_env_rel: time_coeff(sr, 30.0),
            alpha_gr_att: time_coeff(sr, 1.0),
            alpha_gr_rel: time_coeff(sr, 40.0),
        };
        instance.set_params(freq_hz, threshold_db, max_cut_db);
        instance
    }

    pub fn set_params(&mut self, freq_hz: f64, threshold_db: f64, max_cut_db: f64) {
        self.threshold_db = threshold_db;
        self.max_cut_db = max_cut_db.max(0.0);
        let clamped_fc = freq_hz.clamp(3_500.0, self.sample_rate_hz * 0.45);
        let w0 = 2.0 * PI * clamped_fc / self.sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        self.cos_w0 = cos_w0;
        self.alpha_peak = sin_w0 / (2.0 * Self::PEAKING_Q);

        let alpha_sc = sin_w0 / (2.0 * Self::SIDECHAIN_Q);
        let inv_a0 = 1.0 / (1.0 + alpha_sc);
        self.sc_b0 = alpha_sc * inv_a0;
        self.sc_b2 = -alpha_sc * inv_a0;
        self.sc_a1 = -2.0 * cos_w0 * inv_a0;
        self.sc_a2 = (1.0 - alpha_sc) * inv_a0;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> (f64, f64) {
        let sc = self.sc_b0 * input + self.sc_z1;
        self.sc_z1 = flush_denormal(-self.sc_a1 * sc + self.sc_z2);
        self.sc_z2 = flush_denormal(self.sc_b2 * input - self.sc_a2 * sc);

        let sq = sc * sc;
        let env_alpha = if sq > self.env_sq {
            self.alpha_env_att
        } else {
            self.alpha_env_rel
        };
        self.env_sq = flush_denormal(self.env_sq + env_alpha * (sq - self.env_sq));

        let sib_db = if self.env_sq > 1e-12 {
            10.0 * self.env_sq.log10()
        } else {
            -120.0
        };
        let over_db = (sib_db - self.threshold_db).max(0.0);
        let target_gr_db = -(over_db * 0.85).min(self.max_cut_db);

        let gr_alpha = if target_gr_db < self.gr_db {
            self.alpha_gr_att
        } else {
            self.alpha_gr_rel
        };
        self.gr_db = flush_denormal(self.gr_db + gr_alpha * (target_gr_db - self.gr_db));

        if self.gr_db.abs() < 1e-4 {
            let out = input + self.eq_z1;
            self.eq_z1 = flush_denormal(self.eq_z2);
            self.eq_z2 = 0.0;
            return (out, self.gr_db);
        }

        let amp = (self.gr_db * (LN_10 / 40.0)).exp();
        let alpha_mul = self.alpha_peak * amp;
        let alpha_div = self.alpha_peak / amp;
        let inv_a0 = 1.0 / (1.0 + alpha_div);
        let b0 = (1.0 + alpha_mul) * inv_a0;
        let b1 = (-2.0 * self.cos_w0) * inv_a0;
        let b2 = (1.0 - alpha_mul) * inv_a0;
        let a1 = b1;
        let a2 = (1.0 - alpha_div) * inv_a0;

        let out = b0 * input + self.eq_z1;
        self.eq_z1 = flush_denormal(b1 * input - a1 * out + self.eq_z2);
        self.eq_z2 = flush_denormal(b2 * input - a2 * out);
        (out, self.gr_db)
    }
}

fn time_coeff(sample_rate_hz: f64, tau_ms: f64) -> f64 {
    let samples = (tau_ms.max(0.1) * 0.001 * sample_rate_hz).max(1.0);
    (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0)
}
