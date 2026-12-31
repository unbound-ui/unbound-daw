const TACHO_HIGH_THRESHOLD: f32 = 0.5;
const TACHO_LOW_THRESHOLD: f32 = 0.25;
const MAX_PLAUSIBLE_RPM: f32 = 120_000.0;

pub struct TachoTracker {
    sample_rate_hz: f32,
    pulses_per_rev: u8,
    smoothing_alpha: f32,
    smoothed_rpm: f32,
    samples_since_pulse: u64,
    prev_tacho_high: bool,
    has_seen_pulse: bool,
}

impl TachoTracker {
    pub fn new(sample_rate_hz: f32, pulses_per_rev: u8, smoothing_alpha: f32) -> Self {
        let alpha = if smoothing_alpha.is_finite() {
            smoothing_alpha.clamp(0.01, 1.0)
        } else {
            0.25
        };
        Self {
            sample_rate_hz,
            pulses_per_rev,
            smoothing_alpha: alpha,
            smoothed_rpm: 0.0,
            samples_since_pulse: 0,
            prev_tacho_high: false,
            has_seen_pulse: false,
        }
    }

    pub fn reset(&mut self) {
        self.smoothed_rpm = 0.0;
        self.samples_since_pulse = 0;
        self.prev_tacho_high = false;
        self.has_seen_pulse = false;
    }

    pub fn process_sample(&mut self, tacho_sample: f32) -> f32 {
        self.samples_since_pulse = self.samples_since_pulse.saturating_add(1);
        if !self.prev_tacho_high && tacho_sample >= TACHO_HIGH_THRESHOLD {
            self.prev_tacho_high = true;
            if self.has_seen_pulse && self.samples_since_pulse > 0 {
                let denom = (self.samples_since_pulse as f32) * (self.pulses_per_rev as f32);
                if denom > 0.0 {
                    let instant_rpm =
                        (60.0 * self.sample_rate_hz / denom).clamp(0.0, MAX_PLAUSIBLE_RPM);
                    if self.smoothed_rpm <= 0.0 {
                        self.smoothed_rpm = instant_rpm;
                    } else {
                        self.smoothed_rpm = self.smoothing_alpha * instant_rpm
                            + (1.0 - self.smoothing_alpha) * self.smoothed_rpm;
                    }
                }
            } else {
                self.has_seen_pulse = true;
            }
            self.samples_since_pulse = 0;
        } else if self.prev_tacho_high && tacho_sample <= TACHO_LOW_THRESHOLD {
            self.prev_tacho_high = false;
        }
        self.smoothed_rpm
    }

    pub fn smoothed_rpm(&self) -> f32 {
        self.smoothed_rpm
    }
}
