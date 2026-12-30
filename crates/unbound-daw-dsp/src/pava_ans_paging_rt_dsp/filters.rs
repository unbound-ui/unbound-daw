use std::f32::consts::PI;

use super::params::{
    PAVA_LIMITER_CEILING_DBFS, SANITIZE_SUBNORMAL_THRESHOLD, db_to_linear, linear_to_db, time_coeff,
};

#[derive(Debug, Clone, Copy)]
pub struct BiquadFilter {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Default for BiquadFilter {
    fn default() -> Self {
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
}

impl BiquadFilter {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn configure_highpass(&mut self, sample_rate_hz: f32, freq_hz: f32, q: f32) {
        let clamped_freq = freq_hz.clamp(20.0, sample_rate_hz * 0.45);
        let omega = 2.0 * PI * clamped_freq / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;

        self.b0 = ((1.0 + cos_w) * 0.5) * inv_a0;
        self.b1 = -(1.0 + cos_w) * inv_a0;
        self.b2 = ((1.0 + cos_w) * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    pub fn configure_peaking(&mut self, sample_rate_hz: f32, freq_hz: f32, q: f32, gain_db: f32) {
        if gain_db.abs() < 1.0e-4 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let clamped_freq = freq_hz.clamp(20.0, sample_rate_hz * 0.45);
        let amp = 10.0_f32.powf(gain_db * 0.025);
        let omega = 2.0 * PI * clamped_freq / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha / amp;
        let inv_a0 = 1.0 / a0;

        self.b0 = (1.0 + alpha * amp) * inv_a0;
        self.b1 = (-2.0 * cos_w) * inv_a0;
        self.b2 = (1.0 - alpha * amp) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha / amp) * inv_a0;
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let output = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * output + self.z2;
        let next_z2 = self.b2 * input - self.a2 * output;
        self.z1 = if next_z1.abs() < SANITIZE_SUBNORMAL_THRESHOLD || !next_z1.is_finite() {
            0.0
        } else {
            next_z1
        };
        self.z2 = if next_z2.abs() < SANITIZE_SUBNORMAL_THRESHOLD || !next_z2.is_finite() {
            0.0
        } else {
            next_z2
        };
        if output.is_finite() { output } else { 0.0 }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GainSmoother {
    current: f32,
    attack_coeff: f32,
    release_coeff: f32,
}

impl Default for GainSmoother {
    fn default() -> Self {
        Self {
            current: 1.0,
            attack_coeff: 0.99,
            release_coeff: 0.999,
        }
    }
}

impl GainSmoother {
    pub fn configure(&mut self, sample_rate_hz: f32, attack_ms: f32, release_ms: f32) {
        self.attack_coeff = time_coeff(sample_rate_hz, attack_ms);
        self.release_coeff = time_coeff(sample_rate_hz, release_ms);
    }

    pub fn reset(&mut self, value: f32) {
        self.current = value;
    }

    #[inline]
    pub fn next(&mut self, target: f32) -> f32 {
        let coeff = if target < self.current {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.current = coeff * self.current + (1.0 - coeff) * target;
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BrickWallLimiter {
    ceiling_lin: f32,
    gain: f32,
    release_coeff: f32,
    max_gr_db: f32,
}

impl Default for BrickWallLimiter {
    fn default() -> Self {
        Self {
            ceiling_lin: db_to_linear(PAVA_LIMITER_CEILING_DBFS),
            gain: 1.0,
            release_coeff: 0.999,
            max_gr_db: 0.0,
        }
    }
}

impl BrickWallLimiter {
    pub fn configure(&mut self, sample_rate_hz: f32) {
        self.ceiling_lin = db_to_linear(PAVA_LIMITER_CEILING_DBFS);
        self.release_coeff = time_coeff(sample_rate_hz, 80.0);
    }

    pub fn reset(&mut self) {
        self.gain = 1.0;
        self.max_gr_db = 0.0;
    }

    pub fn begin_block(&mut self) {
        self.max_gr_db = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let abs_in = input.abs();
        let target_gain = if abs_in > self.ceiling_lin {
            self.ceiling_lin / abs_in
        } else {
            1.0
        };
        if target_gain < self.gain {
            self.gain = target_gain;
        } else {
            self.gain = self.release_coeff * self.gain + (1.0 - self.release_coeff) * target_gain;
        }
        let gr_db = -linear_to_db(self.gain.clamp(1.0e-6, 1.0)).min(0.0);
        if gr_db > self.max_gr_db {
            self.max_gr_db = gr_db;
        }
        let scaled = input * self.gain;
        scaled.clamp(-self.ceiling_lin, self.ceiling_lin)
    }

    #[inline]
    pub fn max_gain_reduction_db(&self) -> f32 {
        self.max_gr_db
    }
}
