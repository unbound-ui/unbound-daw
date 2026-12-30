use super::params::{FohDualLimiterConfig, db_to_linear_f32, sanitize_sample};

#[derive(Debug, Clone, Copy)]
pub struct DualStageLimiter {
    enabled: bool,
    rms_threshold_dbfs: f32,
    rms_attack_coeff: f32,
    rms_release_coeff: f32,
    peak_ceiling_lin: f32,
    peak_release_coeff: f32,
    rms_sq_env: f32,
    thermal_gr_db: f32,
    peak_gain_lin: f32,
    peak_gr_db: f32,
}

impl DualStageLimiter {
    pub fn new(sample_rate_hz: u32, config: &FohDualLimiterConfig) -> Self {
        let mut limiter = Self {
            enabled: false,
            rms_threshold_dbfs: -12.0,
            rms_attack_coeff: 0.99,
            rms_release_coeff: 0.999,
            peak_ceiling_lin: 1.0,
            peak_release_coeff: 0.99,
            rms_sq_env: 0.0,
            thermal_gr_db: 0.0,
            peak_gain_lin: 1.0,
            peak_gr_db: 0.0,
        };
        limiter.update(sample_rate_hz, config);
        limiter
    }

    pub fn reset(&mut self) {
        self.rms_sq_env = 0.0;
        self.thermal_gr_db = 0.0;
        self.peak_gain_lin = 1.0;
        self.peak_gr_db = 0.0;
    }

    pub fn update(&mut self, sample_rate_hz: u32, config: &FohDualLimiterConfig) {
        self.enabled = config.enabled;
        self.rms_threshold_dbfs = config.rms_thermal_threshold_dbfs;
        self.rms_attack_coeff = time_ms_to_coeff(sample_rate_hz, config.rms_attack_ms);
        self.rms_release_coeff = time_ms_to_coeff(sample_rate_hz, config.rms_release_ms);
        self.peak_ceiling_lin = db_to_linear_f32(config.peak_excursion_ceiling_dbfs);
        self.peak_release_coeff = time_ms_to_coeff(sample_rate_hz, config.peak_release_ms);
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        if !self.enabled {
            self.thermal_gr_db = 0.0;
            self.peak_gr_db = 0.0;
            self.peak_gain_lin = 1.0;
            return x;
        }

        let x_sq = x * x;
        let env_coeff = if x_sq > self.rms_sq_env {
            self.rms_attack_coeff
        } else {
            self.rms_release_coeff
        };
        self.rms_sq_env = sanitize_sample(env_coeff * self.rms_sq_env + (1.0 - env_coeff) * x_sq);

        let rms_db = 10.0 * self.rms_sq_env.max(1.0e-12).log10();
        let target_thermal_gr = (rms_db - self.rms_threshold_dbfs).max(0.0);
        let gr_coeff = if target_thermal_gr > self.thermal_gr_db {
            self.rms_attack_coeff
        } else {
            self.rms_release_coeff
        };
        self.thermal_gr_db =
            sanitize_sample(gr_coeff * self.thermal_gr_db + (1.0 - gr_coeff) * target_thermal_gr);
        let thermal_gain = db_to_linear_f32(-self.thermal_gr_db);
        let after_thermal = x * thermal_gain;

        let abs_val = after_thermal.abs();
        let needed_gain = if abs_val > self.peak_ceiling_lin && abs_val > 0.0 {
            self.peak_ceiling_lin / abs_val
        } else {
            1.0
        };

        if needed_gain < self.peak_gain_lin {
            self.peak_gain_lin = needed_gain;
        } else {
            self.peak_gain_lin = self.peak_release_coeff * self.peak_gain_lin
                + (1.0 - self.peak_release_coeff) * needed_gain;
        }
        self.peak_gain_lin = self.peak_gain_lin.clamp(0.0, 1.0);
        self.peak_gr_db = if self.peak_gain_lin < 1.0 {
            -20.0 * self.peak_gain_lin.max(1.0e-6).log10()
        } else {
            0.0
        };

        let out = after_thermal * self.peak_gain_lin;
        let clamped = if out > self.peak_ceiling_lin {
            self.peak_ceiling_lin
        } else if out < -self.peak_ceiling_lin {
            -self.peak_ceiling_lin
        } else {
            out
        };
        sanitize_sample(clamped)
    }

    #[inline]
    pub fn thermal_gr_db(&self) -> f32 {
        self.thermal_gr_db
    }

    #[inline]
    pub fn peak_gr_db(&self) -> f32 {
        self.peak_gr_db
    }

    #[inline]
    pub fn engaged(&self) -> bool {
        self.enabled && (self.thermal_gr_db > 0.01 || self.peak_gr_db > 0.01)
    }
}

#[inline]
fn time_ms_to_coeff(sample_rate_hz: u32, time_ms: f32) -> f32 {
    let ms = time_ms.max(0.05) as f64;
    let sr = sample_rate_hz as f64;
    let tau_samples = ms * 0.001 * sr;
    (-1.0 / tau_samples).exp() as f32
}
