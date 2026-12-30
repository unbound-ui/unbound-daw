use std::f64::consts::TAU;

use crate::smoother::{DENORMAL_FLUSH_THRESHOLD, flush_denormal};

pub const MIN_RT60_SECONDS: f64 = 0.05;
pub const MAX_RT60_SECONDS: f64 = 60.0;
pub const MAX_LOOP_GAIN: f64 = 0.99995;

#[derive(Debug, Clone, Copy)]
pub struct ThreeBandDampingFilter {
    low_pole: f64,
    high_pole: f64,
    gain_low: f64,
    gain_mid: f64,
    gain_high: f64,
    low_state: f64,
    mid_state: f64,
}

impl Default for ThreeBandDampingFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl ThreeBandDampingFilter {
    pub const fn new() -> Self {
        Self {
            low_pole: 0.95,
            high_pole: 0.5,
            gain_low: 0.7,
            gain_mid: 0.7,
            gain_high: 0.5,
            low_state: 0.0,
            mid_state: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.low_state = 0.0;
        self.mid_state = 0.0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_coefficients(
        &mut self,
        sample_rate: f64,
        delay_samples: f64,
        rt60_low_s: f64,
        rt60_mid_s: f64,
        rt60_high_s: f64,
        low_crossover_hz: f64,
        high_crossover_hz: f64,
    ) {
        let fs = sample_rate.max(1.0);
        let delay = delay_samples.max(1.0);
        let low_hz = low_crossover_hz.clamp(40.0, (fs * 0.2).max(80.0));
        let high_hz = high_crossover_hz.clamp((low_hz * 1.5).min(fs * 0.44), fs * 0.45);

        self.low_pole = (-TAU * low_hz / fs).exp().clamp(0.0, 0.9999);
        self.high_pole = (-TAU * high_hz / fs).exp().clamp(0.0, 0.9999);
        self.gain_low = loop_gain_for_rt60(delay, fs, rt60_low_s);
        self.gain_mid = loop_gain_for_rt60(delay, fs, rt60_mid_s);
        self.gain_high = loop_gain_for_rt60(delay, fs, rt60_high_s);
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let x = if input.is_finite() {
            flush_denormal(input)
        } else {
            0.0
        };
        let low = flush_denormal((1.0 - self.low_pole) * x + self.low_pole * self.low_state);
        self.low_state = low;
        let rest = x - low;
        let mid = flush_denormal((1.0 - self.high_pole) * rest + self.high_pole * self.mid_state);
        self.mid_state = mid;
        let high = rest - mid;
        let out = self.gain_low * low + self.gain_mid * mid + self.gain_high * high;
        if out.is_finite() {
            flush_denormal(out)
        } else {
            self.reset();
            0.0
        }
    }

    pub fn is_denormal_free(&self) -> bool {
        let low_ok = self.low_state == 0.0 || self.low_state.abs() >= DENORMAL_FLUSH_THRESHOLD;
        let mid_ok = self.mid_state == 0.0 || self.mid_state.abs() >= DENORMAL_FLUSH_THRESHOLD;
        self.low_state.is_finite() && self.mid_state.is_finite() && low_ok && mid_ok
    }
}

#[inline]
pub fn loop_gain_for_rt60(delay_samples: f64, sample_rate: f64, rt60_s: f64) -> f64 {
    let safe_rt60 = if rt60_s.is_finite() {
        rt60_s.clamp(MIN_RT60_SECONDS, MAX_RT60_SECONDS)
    } else {
        1.0
    };
    let exponent = -3.0 * delay_samples.max(1.0) / (sample_rate.max(1.0) * safe_rt60);
    10.0_f64.powf(exponent).clamp(0.0, MAX_LOOP_GAIN)
}
