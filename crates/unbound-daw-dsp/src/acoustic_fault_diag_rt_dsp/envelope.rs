use core::f32::consts::TAU;

use super::config::{DENORMAL_FLOOR, flush_state};

#[derive(Debug, Clone, Copy)]
pub(crate) struct EnvelopeDetector {
    lpf_alpha: f32,
    env_z1: f32,
    impact_threshold: f32,
    prev_above_threshold: bool,
}

impl EnvelopeDetector {
    pub(crate) fn new(
        sample_rate_hz: f32,
        envelope_lpf_hz: f32,
        impact_threshold_linear: f32,
    ) -> Self {
        let dt = 1.0 / sample_rate_hz;
        let rc = 1.0 / (TAU * envelope_lpf_hz);
        let lpf_alpha = dt / (rc + dt);
        let impact_threshold =
            if impact_threshold_linear.is_finite() && impact_threshold_linear > 0.0 {
                impact_threshold_linear
            } else {
                DENORMAL_FLOOR
            };
        Self {
            lpf_alpha,
            env_z1: 0.0,
            impact_threshold,
            prev_above_threshold: false,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.env_z1 = 0.0;
        self.prev_above_threshold = false;
    }

    #[inline]
    pub(crate) fn process_sample(&mut self, bandpassed: f32) -> (f32, bool) {
        let rectified = bandpassed.abs();
        let smoothed = self.env_z1 + self.lpf_alpha * (rectified - self.env_z1);
        self.env_z1 = flush_state(smoothed);
        let above = self.env_z1 >= self.impact_threshold;
        let triggered = above && !self.prev_above_threshold;
        self.prev_above_threshold = above;
        (self.env_z1, triggered)
    }
}
