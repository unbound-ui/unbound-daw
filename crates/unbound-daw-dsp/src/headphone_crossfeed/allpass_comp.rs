use std::f64::consts::PI;

use serde::{Deserialize, Serialize};

use super::sanitize_f64;
use super::speaker_sim::BiquadCoeffs;

pub const DEFAULT_ALLPASS_CENTER_HZ: f64 = 1_100.0;
pub const DEFAULT_ALLPASS_Q: f64 = 0.65;
pub const MIN_ALLPASS_CENTER_HZ: f64 = 200.0;
pub const MAX_ALLPASS_CENTER_HZ: f64 = 6_000.0;
pub const MIN_ALLPASS_Q: f64 = 0.25;
pub const MAX_ALLPASS_Q: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AllpassCompConfig {
    pub enabled: bool,
    pub center_hz: f64,
    pub q: f64,
}

impl Default for AllpassCompConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            center_hz: DEFAULT_ALLPASS_CENTER_HZ,
            q: DEFAULT_ALLPASS_Q,
        }
    }
}

impl AllpassCompConfig {
    pub fn sanitized(self, sample_rate_hz: f64) -> Self {
        let nyquist_guard = (sample_rate_hz * 0.45).max(MIN_ALLPASS_CENTER_HZ);
        let center_hz = if self.center_hz.is_finite() {
            self.center_hz.clamp(
                MIN_ALLPASS_CENTER_HZ,
                MAX_ALLPASS_CENTER_HZ.min(nyquist_guard),
            )
        } else {
            DEFAULT_ALLPASS_CENTER_HZ.min(nyquist_guard)
        };
        let q = if self.q.is_finite() {
            self.q.clamp(MIN_ALLPASS_Q, MAX_ALLPASS_Q)
        } else {
            DEFAULT_ALLPASS_Q
        };
        Self {
            enabled: self.enabled,
            center_hz,
            q,
        }
    }

    pub fn design_coeffs(self, sample_rate_hz: f64) -> BiquadCoeffs {
        let cfg = self.sanitized(sample_rate_hz);
        if !cfg.enabled {
            return BiquadCoeffs::identity();
        }
        let omega = 2.0 * PI * cfg.center_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let alpha = omega.sin() / (2.0 * cfg.q);
        let a0 = 1.0 + alpha;
        if a0.abs() < 1e-12 || !a0.is_finite() {
            return BiquadCoeffs::identity();
        }
        let inv_a0 = 1.0 / a0;
        let b0 = (1.0 - alpha) * inv_a0;
        let b1 = (-2.0 * cos_w) * inv_a0;
        let b2 = (1.0 + alpha) * inv_a0;
        let a1 = (-2.0 * cos_w) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        BiquadCoeffs { b0, b1, b2, a1, a2 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AllpassCompensator {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
    enabled: bool,
}

impl AllpassCompensator {
    pub fn new(config: AllpassCompConfig, sample_rate_hz: f64) -> Self {
        let coeffs = config.design_coeffs(sample_rate_hz);
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
            enabled: config.enabled,
        }
    }

    pub fn update_config(&mut self, config: AllpassCompConfig, sample_rate_hz: f64) {
        self.coeffs = config.design_coeffs(sample_rate_hz);
        self.enabled = config.enabled;
    }

    pub const fn coeffs(&self) -> BiquadCoeffs {
        self.coeffs
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        if !self.enabled {
            return x;
        }
        let raw_y = self.coeffs.b0 * x + self.z1;
        let y = if raw_y.is_finite() { raw_y } else { 0.0 };
        let next_z1 = self.coeffs.b1 * x - self.coeffs.a1 * y + self.z2;
        let next_z2 = self.coeffs.b2 * x - self.coeffs.a2 * y;
        self.z1 = if next_z1.is_finite() { next_z1 } else { 0.0 };
        self.z2 = if next_z2.is_finite() { next_z2 } else { 0.0 };
        if self.z1.abs() < super::FTZ_THRESHOLD_F64 && self.z2.abs() < super::FTZ_THRESHOLD_F64 {
            self.z1 = 0.0;
            self.z2 = 0.0;
        }
        sanitize_f64(y)
    }
}
