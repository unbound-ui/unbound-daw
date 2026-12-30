use super::types::{
    DezipperCurveMode, LaneDezipperConfig, SETTLE_EPSILON, flush_denormal, sanitize_clamped,
};

const EXP_RATE_MULTIPLIER: f32 = 2.0_f32;
const MIN_SPAN: f32 = 1.0e-6_f32;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneInterpolatorState {
    pub one_pole_alpha: f32,
    pub linear_step: f32,
    pub slew_step: f32,
    pub hermite_step: f32,
    pub ramp_start: f32,
    pub ramp_phase: f32,
    pub last_target: f32,
}

impl Default for LaneInterpolatorState {
    fn default() -> Self {
        Self {
            one_pole_alpha: 1.0_f32,
            linear_step: 1.0_f32,
            slew_step: 1.0_f32,
            hermite_step: 1.0_f32,
            ramp_start: 0.0_f32,
            ramp_phase: 1.0_f32,
            last_target: 0.0_f32,
        }
    }
}

impl LaneInterpolatorState {
    pub fn recompute_coefficients(&mut self, config: LaneDezipperConfig, sample_rate_hz: f32) {
        let span = (config.max_value - config.min_value).max(MIN_SPAN);
        let tau_samples = config.smoothing_time_ms * 0.001_f32 * sample_rate_hz;

        if tau_samples <= 1.0_f32 {
            self.one_pole_alpha = 1.0_f32;
            self.linear_step = span;
            self.hermite_step = 1.0_f32;
        } else {
            let alpha = 1.0_f32 - (-EXP_RATE_MULTIPLIER / tau_samples).exp();
            self.one_pole_alpha = alpha.clamp(0.0_f32, 1.0_f32);
            self.linear_step = (span / tau_samples).clamp(0.0_f32, span);
            self.hermite_step = (1.0_f32 / tau_samples).clamp(0.0_f32, 1.0_f32);
        }

        if config.max_slew_per_second <= 0.0_f32 {
            self.slew_step = span;
        } else {
            self.slew_step = (config.max_slew_per_second / sample_rate_hz).clamp(0.0_f32, span);
        }
    }

    pub fn sync_reset(&mut self, value: f32) {
        let clean = flush_denormal(value);
        self.ramp_start = clean;
        self.ramp_phase = 1.0_f32;
        self.last_target = clean;
    }

    pub fn notify_target(&mut self, current: f32, target: f32) {
        if (target - self.last_target).abs() > SETTLE_EPSILON {
            self.ramp_start = current;
            self.ramp_phase = 0.0_f32;
            self.last_target = target;
        }
    }

    #[inline]
    pub fn step_sample(
        &mut self,
        curve_mode: DezipperCurveMode,
        current: f32,
        target: f32,
        velocity: &mut f32,
        min_value: f32,
        max_value: f32,
    ) -> f32 {
        let safe_current = sanitize_clamped(current, min_value, min_value, max_value);
        let safe_target = sanitize_clamped(target, safe_current, min_value, max_value);

        let next = match curve_mode {
            DezipperCurveMode::OnePoleExponential => {
                let delta = safe_target - safe_current;
                if delta.abs() <= SETTLE_EPSILON {
                    safe_target
                } else {
                    safe_current + delta * self.one_pole_alpha
                }
            }
            DezipperCurveMode::LinearRamp => {
                let delta = safe_target - safe_current;
                if delta.abs() <= self.linear_step || delta.abs() <= SETTLE_EPSILON {
                    safe_target
                } else {
                    safe_current + self.linear_step.copysign(delta)
                }
            }
            DezipperCurveMode::SlewRateLimited => {
                let delta = safe_target - safe_current;
                if delta.abs() <= self.slew_step || delta.abs() <= SETTLE_EPSILON {
                    safe_target
                } else {
                    safe_current + self.slew_step.copysign(delta)
                }
            }
            DezipperCurveMode::CubicHermite => {
                if (safe_target - self.last_target).abs() > SETTLE_EPSILON {
                    self.ramp_start = safe_current;
                    self.ramp_phase = 0.0_f32;
                    self.last_target = safe_target;
                }
                if self.ramp_phase >= 1.0_f32
                    || (safe_target - safe_current).abs() <= SETTLE_EPSILON
                {
                    self.ramp_phase = 1.0_f32;
                    self.ramp_start = safe_target;
                    safe_target
                } else {
                    let phase = (self.ramp_phase + self.hermite_step).clamp(0.0_f32, 1.0_f32);
                    self.ramp_phase = phase;
                    let smooth = phase * phase * (3.0_f32 - 2.0_f32 * phase);
                    self.ramp_start + (safe_target - self.ramp_start) * smooth
                }
            }
        };

        let clean_next = sanitize_clamped(next, safe_current, min_value, max_value);
        *velocity = flush_denormal(clean_next - safe_current);
        clean_next
    }
}
