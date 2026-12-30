use super::types::{ClockPllConfig, flush_denormal};

#[derive(Debug, Clone, Copy)]
pub(crate) struct ClockDriftPll {
    config: ClockPllConfig,
    integrator: f32,
    current_drift_ppm: f32,
}

impl ClockDriftPll {
    pub(crate) const fn new(config: ClockPllConfig) -> Self {
        Self {
            config,
            integrator: 0.0,
            current_drift_ppm: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.integrator = 0.0;
        self.current_drift_ppm = 0.0;
    }

    pub(crate) fn update(&mut self, depth_error_packets: f32, dt_ms: f32) -> f32 {
        if !depth_error_packets.is_finite() || !dt_ms.is_finite() || dt_ms <= 0.0 {
            return self.current_drift_ppm;
        }
        let max_ppm = self.config.max_ratio_ppm;
        let dt_sec = dt_ms * 0.001_f32;
        let p_term = self.config.proportional_gain * depth_error_packets;
        let candidate_i = (self.integrator + self.config.integral_gain * depth_error_packets * dt_sec)
            .clamp(-max_ppm, max_ppm);
        let raw_output = p_term + candidate_i;
        let clamped_output = raw_output.clamp(-max_ppm, max_ppm);
        let saturated_same_sign = (raw_output > max_ppm && depth_error_packets > 0.0)
            || (raw_output < -max_ppm && depth_error_packets < 0.0);
        if !saturated_same_sign {
            self.integrator = flush_denormal(candidate_i);
        }
        self.current_drift_ppm = flush_denormal(clamped_output);
        self.current_drift_ppm
    }
}
