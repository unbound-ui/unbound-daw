use std::f64::consts::PI;

use super::{sanitize_f64, sanitize_sample_rate};

pub const DEFAULT_SMOOTHING_TAU_MS: f64 = 5.0;
pub const DEFAULT_RAMP_MS: f64 = 15.0;
pub const GAIN_ZERO_FLOOR: f64 = 1e-5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpSmoother {
    current: f64,
    target: f64,
    alpha: f64,
}

impl ExpSmoother {
    pub fn new(initial: f64, tau_ms: f64, sample_rate_hz: f64) -> Self {
        let safe_initial = sanitize_f64(initial);
        let alpha = compute_exp_alpha(tau_ms, sample_rate_hz);
        Self {
            current: safe_initial,
            target: safe_initial,
            alpha,
        }
    }

    pub fn set_time_constant(&mut self, tau_ms: f64, sample_rate_hz: f64) {
        self.alpha = compute_exp_alpha(tau_ms, sample_rate_hz);
    }

    pub fn set_target(&mut self, target: f64) {
        let safe = sanitize_f64(target);
        self.target = if safe.abs() < GAIN_ZERO_FLOOR {
            0.0
        } else {
            safe
        };
    }

    pub fn reset(&mut self, value: f64) {
        let safe = sanitize_f64(value);
        let snapped = if safe.abs() < GAIN_ZERO_FLOOR {
            0.0
        } else {
            safe
        };
        self.current = snapped;
        self.target = snapped;
    }

    #[inline]
    pub const fn current(&self) -> f64 {
        self.current
    }

    #[inline]
    pub const fn target(&self) -> f64 {
        self.target
    }

    #[inline]
    pub fn next_value(&mut self) -> f64 {
        let diff = self.target - self.current;
        if diff.abs() < 1e-12 {
            self.current = self.target;
        } else {
            self.current = sanitize_f64(self.current + self.alpha * diff);
        }
        if self.target == 0.0 && self.current.abs() < GAIN_ZERO_FLOOR {
            self.current = 0.0;
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AsymmetricExpSmoother {
    current: f64,
    target: f64,
    alpha_down: f64,
    alpha_up: f64,
}

impl AsymmetricExpSmoother {
    pub fn new(initial: f64, down_tau_ms: f64, up_tau_ms: f64, sample_rate_hz: f64) -> Self {
        let safe_initial = sanitize_f64(initial);
        Self {
            current: safe_initial,
            target: safe_initial,
            alpha_down: compute_exp_alpha(down_tau_ms, sample_rate_hz),
            alpha_up: compute_exp_alpha(up_tau_ms, sample_rate_hz),
        }
    }

    pub fn set_target(&mut self, target: f64) {
        self.target = sanitize_f64(target);
    }

    pub fn reset(&mut self, value: f64) {
        let safe = sanitize_f64(value);
        self.current = safe;
        self.target = safe;
    }

    #[inline]
    pub const fn current(&self) -> f64 {
        self.current
    }

    #[inline]
    pub fn next_value(&mut self) -> f64 {
        let diff = self.target - self.current;
        if diff.abs() < 1e-12 {
            self.current = self.target;
        } else {
            let alpha = if diff < 0.0 {
                self.alpha_down
            } else {
                self.alpha_up
            };
            self.current = sanitize_f64(self.current + alpha * diff);
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RaisedCosineRamp {
    current: f64,
    start: f64,
    target: f64,
    step: usize,
    total_steps: usize,
}

impl RaisedCosineRamp {
    pub fn new(initial: f64, ramp_ms: f64, sample_rate_hz: f64) -> Self {
        let safe_initial = sanitize_f64(initial);
        let total_steps = compute_ramp_steps(ramp_ms, sample_rate_hz);
        Self {
            current: safe_initial,
            start: safe_initial,
            target: safe_initial,
            step: total_steps,
            total_steps,
        }
    }

    pub fn set_ramp_ms(&mut self, ramp_ms: f64, sample_rate_hz: f64) {
        let new_total = compute_ramp_steps(ramp_ms, sample_rate_hz);
        self.total_steps = new_total;
        if self.step > new_total {
            self.step = new_total;
        }
    }

    pub fn set_target(&mut self, target: f64) {
        let safe = sanitize_f64(target);
        if (safe - self.target).abs() > 1e-12 {
            self.start = self.current;
            self.target = safe;
            self.step = 0;
        }
    }

    pub fn reset(&mut self, value: f64) {
        let safe = sanitize_f64(value);
        self.current = safe;
        self.start = safe;
        self.target = safe;
        self.step = self.total_steps;
    }

    #[inline]
    pub const fn current(&self) -> f64 {
        self.current
    }

    #[inline]
    pub const fn target(&self) -> f64 {
        self.target
    }

    #[inline]
    pub const fn is_active(&self) -> bool {
        self.step < self.total_steps
    }

    #[inline]
    pub fn next_value(&mut self) -> f64 {
        if self.step >= self.total_steps {
            self.current = self.target;
            return self.current;
        }
        self.step += 1;
        if self.step >= self.total_steps {
            self.current = self.target;
            return self.current;
        }
        let progress = (self.step as f64) / (self.total_steps as f64);
        let weight = 0.5 - 0.5 * (PI * progress).cos();
        self.current = sanitize_f64(self.start + (self.target - self.start) * weight);
        self.current
    }
}

#[inline]
pub fn compute_exp_alpha(tau_ms: f64, sample_rate_hz: f64) -> f64 {
    let sr = sanitize_sample_rate(sample_rate_hz);
    let safe_tau = if tau_ms.is_finite() {
        tau_ms.max(0.05)
    } else {
        DEFAULT_SMOOTHING_TAU_MS
    };
    let tau_samples = (safe_tau * 0.001 * sr).max(1.0);
    (1.0 - (-1.0 / tau_samples).exp()).clamp(1e-7, 1.0)
}

#[inline]
pub fn compute_ramp_steps(ramp_ms: f64, sample_rate_hz: f64) -> usize {
    let sr = sanitize_sample_rate(sample_rate_hz);
    let safe_ms = if ramp_ms.is_finite() {
        ramp_ms.max(0.5)
    } else {
        DEFAULT_RAMP_MS
    };
    ((safe_ms * 0.001 * sr).round() as usize).max(1)
}
