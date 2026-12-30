use std::f64::consts::{FRAC_1_SQRT_2, LN_10, PI};

use crate::smoother::flush_denormal;

#[derive(Debug, Clone, Copy)]
struct MonoBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl MonoBiquad {
    fn high_shelf(sample_rate_hz: f64, freq_hz: f64, gain_db: f64, q: f64) -> Self {
        let clamped_fc = freq_hz.clamp(20.0, sample_rate_hz * 0.45);
        let a = (gain_db * (LN_10 / 40.0)).exp();
        let w0 = 2.0 * PI * clamped_fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.1));
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn highpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let clamped_fc = freq_hz.clamp(10.0, sample_rate_hz * 0.45);
        let w0 = 2.0 * PI * clamped_fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.1));
        let inv_a0 = 1.0 / (1.0 + alpha);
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

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = flush_denormal(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * out);
        out
    }
}

#[derive(Debug, Clone)]
pub struct MultiSpeakerAutoLeveler {
    target_lufs: f64,
    max_boost_db: f64,
    k_shelf: MonoBiquad,
    k_hpf: MonoBiquad,
    rms_sq: f64,
    noise_floor_db: f64,
    gain_db: f64,
    alpha_rms: f64,
    alpha_gain_down: f64,
    alpha_gain_up: f64,
    alpha_idle: f64,
    alpha_floor_down: f64,
    alpha_floor_up: f64,
}

impl MultiSpeakerAutoLeveler {
    const MAX_CUT_DB: f64 = -18.0;
    const CEILING_LINEAR: f64 = 0.944_060_876_285_923_4;

    pub fn new(sample_rate_hz: f64, target_lufs: f64, max_boost_db: f64) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        Self {
            target_lufs: target_lufs.clamp(-30.0, -8.0),
            max_boost_db: max_boost_db.clamp(0.0, 24.0),
            k_shelf: MonoBiquad::high_shelf(sr, 1_681.974, 4.0, FRAC_1_SQRT_2),
            k_hpf: MonoBiquad::highpass(sr, 38.135, 0.500_327),
            rms_sq: 0.0,
            noise_floor_db: -60.0,
            gain_db: 0.0,
            alpha_rms: time_coeff(sr, 100.0),
            alpha_gain_down: time_coeff(sr, 90.0),
            alpha_gain_up: time_coeff(sr, 140.0),
            alpha_idle: time_coeff(sr, 120.0),
            alpha_floor_down: time_coeff(sr, 80.0),
            alpha_floor_up: time_coeff(sr, 1_500.0),
        }
    }

    pub fn set_params(&mut self, target_lufs: f64, max_boost_db: f64) {
        self.target_lufs = target_lufs.clamp(-30.0, -8.0);
        self.max_boost_db = max_boost_db.clamp(0.0, 24.0);
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> (f64, f64) {
        let kw = self.k_hpf.process(self.k_shelf.process(input));
        let sq = kw * kw;
        self.rms_sq = flush_denormal(self.rms_sq + self.alpha_rms * (sq - self.rms_sq));

        let rms_db = if self.rms_sq > 1e-12 {
            10.0 * self.rms_sq.log10()
        } else {
            -120.0
        };

        if rms_db < self.noise_floor_db {
            self.noise_floor_db += self.alpha_floor_down * (rms_db - self.noise_floor_db);
        } else if rms_db < -42.0 {
            self.noise_floor_db += self.alpha_floor_up * (rms_db - self.noise_floor_db);
        }
        self.noise_floor_db = self.noise_floor_db.clamp(-85.0, -45.0);

        let speech_gate_db = (self.noise_floor_db + 10.0).max(-40.0);
        if rms_db > speech_gate_db {
            let desired_db = (self.target_lufs - rms_db).clamp(Self::MAX_CUT_DB, self.max_boost_db);
            let alpha = if desired_db < self.gain_db {
                self.alpha_gain_down
            } else {
                self.alpha_gain_up
            };
            self.gain_db = flush_denormal(self.gain_db + alpha * (desired_db - self.gain_db));
        } else {
            self.gain_db = flush_denormal(self.gain_db + self.alpha_idle * (0.0 - self.gain_db));
        }

        let gain_linear = (self.gain_db * (LN_10 / 20.0)).exp();
        let scaled = input * gain_linear;
        let out = soft_ceiling(scaled, Self::CEILING_LINEAR);
        (flush_denormal(out), self.gain_db)
    }
}

#[inline]
fn soft_ceiling(sample: f64, ceiling: f64) -> f64 {
    let abs = sample.abs();
    if abs <= ceiling {
        sample
    } else {
        let excess = abs - ceiling;
        let headroom = 1.0 - ceiling;
        let compressed = ceiling + headroom * (excess / headroom).tanh();
        sample.signum() * compressed
    }
}

fn time_coeff(sample_rate_hz: f64, tau_ms: f64) -> f64 {
    let samples = (tau_ms.max(0.1) * 0.001 * sample_rate_hz).max(1.0);
    (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0)
}
