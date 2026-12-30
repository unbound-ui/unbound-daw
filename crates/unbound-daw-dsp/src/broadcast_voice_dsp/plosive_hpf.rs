use std::f64::consts::{FRAC_1_SQRT_2, PI};

use crate::smoother::flush_denormal;

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    fn highpass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let clamped_fc = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let w0 = 2.0 * PI * clamped_fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 + cos_w0) * 0.5 * inv_a0,
            b1: -(1.0 + cos_w0) * inv_a0,
            b2: (1.0 + cos_w0) * 0.5 * inv_a0,
            a1: -2.0 * cos_w0 * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn lowpass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let clamped_fc = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        let w0 = 2.0 * PI * clamped_fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 - cos_w0) * 0.5 * inv_a0,
            b1: (1.0 - cos_w0) * inv_a0,
            b2: (1.0 - cos_w0) * 0.5 * inv_a0,
            a1: -2.0 * cos_w0 * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn update_highpass(&mut self, sample_rate_hz: f64, cutoff_hz: f64, q: f64) {
        let updated = Self::highpass(sample_rate_hz, cutoff_hz, q);
        self.b0 = updated.b0;
        self.b1 = updated.b1;
        self.b2 = updated.b2;
        self.a1 = updated.a1;
        self.a2 = updated.a2;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = flush_denormal(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * out);
        out
    }
}

#[derive(Debug, Clone)]
pub struct PlosiveHighPassFilter {
    sample_rate_hz: f64,
    sensitivity: f64,
    hpf_stage1: Biquad,
    hpf_stage2: Biquad,
    split_lp: Biquad,
    detector_lp: Biquad,
    low_fast_env: f64,
    low_slow_env: f64,
    full_env: f64,
    gr_db: f64,
    alpha_fast: f64,
    alpha_slow: f64,
    alpha_gr_att: f64,
    alpha_gr_rel: f64,
}

impl PlosiveHighPassFilter {
    const BUTTERWORTH_Q1: f64 = 0.541_196_100_146_197;
    const BUTTERWORTH_Q2: f64 = 1.306_562_964_876_376_6;
    const SPLIT_FREQ_HZ: f64 = 150.0;
    const DETECTOR_LP_HZ: f64 = 135.0;

    pub fn new(sample_rate_hz: f64, cutoff_hz: f64, sensitivity: f64) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        Self {
            sample_rate_hz: sr,
            sensitivity: sensitivity.clamp(0.0, 1.0),
            hpf_stage1: Biquad::highpass(sr, cutoff_hz, Self::BUTTERWORTH_Q1),
            hpf_stage2: Biquad::highpass(sr, cutoff_hz, Self::BUTTERWORTH_Q2),
            split_lp: Biquad::lowpass(sr, Self::SPLIT_FREQ_HZ, FRAC_1_SQRT_2),
            detector_lp: Biquad::lowpass(sr, Self::DETECTOR_LP_HZ, FRAC_1_SQRT_2),
            low_fast_env: 0.0,
            low_slow_env: 0.0,
            full_env: 0.0,
            gr_db: 0.0,
            alpha_fast: time_coeff(sr, 2.0),
            alpha_slow: time_coeff(sr, 60.0),
            alpha_gr_att: time_coeff(sr, 1.5),
            alpha_gr_rel: time_coeff(sr, 35.0),
        }
    }

    pub fn set_params(&mut self, cutoff_hz: f64, sensitivity: f64) {
        self.sensitivity = sensitivity.clamp(0.0, 1.0);
        self.hpf_stage1
            .update_highpass(self.sample_rate_hz, cutoff_hz, Self::BUTTERWORTH_Q1);
        self.hpf_stage2
            .update_highpass(self.sample_rate_hz, cutoff_hz, Self::BUTTERWORTH_Q2);
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> (f64, f64) {
        let low_raw = self.detector_lp.process(input).abs();
        self.low_fast_env =
            flush_denormal(self.low_fast_env + self.alpha_fast * (low_raw - self.low_fast_env));
        self.low_slow_env =
            flush_denormal(self.low_slow_env + self.alpha_slow * (low_raw - self.low_slow_env));
        self.full_env =
            flush_denormal(self.full_env + self.alpha_fast * (input.abs() - self.full_env));

        let hp = self.hpf_stage2.process(self.hpf_stage1.process(input));
        let low_band = self.split_lp.process(hp);
        let high_band = hp - low_band;

        let mut target_gr_db = 0.0;
        if self.sensitivity > 1e-6 && self.low_fast_env > 1e-3 {
            let dominance = self.low_fast_env / (self.full_env + 1e-6);
            let burst_ratio = self.low_fast_env / (self.low_slow_env + 1e-4);
            let dom_score = ((dominance - 0.35) / 0.45).clamp(0.0, 1.0);
            let burst_score = ((burst_ratio - 1.15) / 1.5).clamp(0.0, 1.0);
            let level_score = ((20.0 * self.low_fast_env.log10() + 36.0) / 18.0).clamp(0.0, 1.0);
            let trigger = (dom_score * 0.65 + burst_score * 0.35) * level_score;
            target_gr_db = -14.0 * self.sensitivity * trigger.clamp(0.0, 1.0);
        }

        let alpha = if target_gr_db < self.gr_db {
            self.alpha_gr_att
        } else {
            self.alpha_gr_rel
        };
        self.gr_db = flush_denormal(self.gr_db + alpha * (target_gr_db - self.gr_db));

        let low_gain = (self.gr_db * (std::f64::consts::LN_10 / 20.0)).exp();
        let output = high_band + low_band * low_gain;
        (output, self.gr_db)
    }
}

fn time_coeff(sample_rate_hz: f64, tau_ms: f64) -> f64 {
    let samples = (tau_ms.max(0.1) * 0.001 * sample_rate_hz).max(1.0);
    (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0)
}
