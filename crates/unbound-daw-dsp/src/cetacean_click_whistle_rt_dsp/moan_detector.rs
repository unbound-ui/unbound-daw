pub struct MysticeteMoanDetector {
    low_alpha: f32,
    noise_floor_alpha: f32,
    energy_ratio_threshold: f32,
    low_lp_state: f32,
    noise_floor_rms: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MoanBlockResult {
    pub energy_ratio: f32,
    pub detected: bool,
}

const INITIAL_NOISE_FLOOR_RMS: f32 = 1.0e-5;
const NOISE_FLOOR_MIN_RMS: f32 = 1.0e-9;

impl MysticeteMoanDetector {
    pub fn new(low_alpha: f32, noise_floor_alpha: f32, energy_ratio_threshold: f32) -> Self {
        Self {
            low_alpha,
            noise_floor_alpha,
            energy_ratio_threshold,
            low_lp_state: 0.0,
            noise_floor_rms: INITIAL_NOISE_FLOOR_RMS,
        }
    }

    pub fn reset(&mut self) {
        self.low_lp_state = 0.0;
        self.noise_floor_rms = INITIAL_NOISE_FLOOR_RMS;
    }

    #[inline]
    pub fn step_power(&mut self, clean: f32) -> f32 {
        self.low_lp_state += self.low_alpha * (clean - self.low_lp_state);
        self.low_lp_state * self.low_lp_state
    }

    #[inline]
    pub fn finalize_block(&mut self, low_power_sum: f32, sample_count: usize) -> MoanBlockResult {
        let rms = (low_power_sum / sample_count as f32).sqrt();
        let energy_ratio = rms / self.noise_floor_rms.max(NOISE_FLOOR_MIN_RMS);
        let detected = energy_ratio >= self.energy_ratio_threshold;
        self.noise_floor_rms += self.noise_floor_alpha * (rms - self.noise_floor_rms);
        MoanBlockResult {
            energy_ratio,
            detected,
        }
    }
}
