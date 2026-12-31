use super::filters::flush_state;

const MIN_NOISE_FLOOR: f32 = 1.0e-4;
const MIN_PULSE_THRESHOLD: f32 = 1.0e-3;
const CHEW_EXIT_HYSTERESIS: f32 = 0.55;
const WALL_EXIT_HYSTERESIS: f32 = 0.50;

#[derive(Debug, Clone, Copy)]
pub struct ChewPulseDetector {
    attack_alpha: f32,
    release_alpha: f32,
    refractory_samples: u32,
    refractory_remaining: u32,
    pulse_duration_samples: u32,
    max_chew_pulse_samples: u32,
}

impl ChewPulseDetector {
    pub fn new(sample_rate_hz: f32) -> Self {
        let attack_alpha = 1.0 - (-1.0 / (sample_rate_hz * 0.0004)).exp();
        let release_alpha = 1.0 - (-1.0 / (sample_rate_hz * 0.0025)).exp();
        let refractory_samples = ((sample_rate_hz * 0.006).round() as u32).max(1);
        let max_chew_pulse_samples = ((sample_rate_hz * 0.050).round() as u32).max(4);
        Self {
            attack_alpha,
            release_alpha,
            refractory_samples,
            refractory_remaining: 0,
            pulse_duration_samples: 0,
            max_chew_pulse_samples,
        }
    }

    pub fn reset(&mut self) {
        self.refractory_remaining = 0;
        self.pulse_duration_samples = 0;
    }

    pub fn process_sample(
        &mut self,
        chew_sample: f32,
        threshold_factor: f32,
        noise_floor_ema_alpha: f32,
        chew_env: &mut f32,
        chew_noise_floor: &mut f32,
        chew_in_pulse: &mut bool,
    ) -> bool {
        let abs_val = chew_sample.abs();
        let alpha = if abs_val > *chew_env {
            self.attack_alpha
        } else {
            self.release_alpha
        };
        *chew_env = flush_state(*chew_env + alpha * (abs_val - *chew_env));

        let threshold = (*chew_noise_floor * threshold_factor).max(MIN_PULSE_THRESHOLD);
        let mut pulse_triggered = false;

        if *chew_in_pulse {
            self.pulse_duration_samples = self.pulse_duration_samples.saturating_add(1);
            if *chew_env < threshold * CHEW_EXIT_HYSTERESIS
                || self.pulse_duration_samples >= self.max_chew_pulse_samples
            {
                *chew_in_pulse = false;
                self.pulse_duration_samples = 0;
                self.refractory_remaining = self.refractory_samples;
            }
        } else {
            let floor_alpha = if *chew_env > *chew_noise_floor {
                noise_floor_ema_alpha * 0.25
            } else {
                noise_floor_ema_alpha
            };
            let next_floor = *chew_noise_floor + floor_alpha * (*chew_env - *chew_noise_floor);
            *chew_noise_floor = flush_state(next_floor).max(MIN_NOISE_FLOOR);

            if self.refractory_remaining > 0 {
                self.refractory_remaining -= 1;
            } else if *chew_env > threshold {
                *chew_in_pulse = true;
                self.pulse_duration_samples = 1;
                pulse_triggered = true;
            }
        }

        pulse_triggered
    }
}

#[derive(Debug, Clone, Copy)]
pub struct WallStickSlipDetector {
    refractory_samples: u32,
    refractory_remaining: u32,
}

impl WallStickSlipDetector {
    pub fn new(sample_rate_hz: f32) -> Self {
        let refractory_samples = ((sample_rate_hz * 0.020).round() as u32).max(1);
        Self {
            refractory_samples,
            refractory_remaining: 0,
        }
    }

    pub fn reset(&mut self) {
        self.refractory_remaining = 0;
    }

    pub fn process_sample(
        &mut self,
        wall_sample: f32,
        accel_threshold: f32,
        wall_in_event: &mut bool,
    ) -> bool {
        let abs_val = wall_sample.abs();
        let mut event_triggered = false;

        if *wall_in_event {
            if abs_val < accel_threshold * WALL_EXIT_HYSTERESIS {
                *wall_in_event = false;
                self.refractory_remaining = self.refractory_samples;
            }
        } else if self.refractory_remaining > 0 {
            self.refractory_remaining -= 1;
        } else if abs_val >= accel_threshold {
            *wall_in_event = true;
            event_triggered = true;
        }

        event_triggered
    }
}
