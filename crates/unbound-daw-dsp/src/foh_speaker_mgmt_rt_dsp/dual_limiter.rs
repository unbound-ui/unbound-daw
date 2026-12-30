use crate::foh_speaker_mgmt_rt_dsp::params::{FohDualLimiterConfig, db_to_lin_f64, flush_denormal};

#[derive(Debug, Clone, Copy)]
pub struct DualStageLimiter {
    enabled: bool,
    rms_thresh_db: f64,
    rms_env_coeff: f64,
    rms_attack_coeff: f64,
    rms_release_coeff: f64,
    peak_ceiling_lin: f64,
    peak_release_coeff: f64,
    rms_power_state: f64,
    thermal_gr_db_state: f64,
    peak_gain_state: f64,
}

impl Default for DualStageLimiter {
    fn default() -> Self {
        Self {
            enabled: false,
            rms_thresh_db: -6.0,
            rms_env_coeff: 0.999,
            rms_attack_coeff: 0.999,
            rms_release_coeff: 0.9999,
            peak_ceiling_lin: 1.0,
            peak_release_coeff: 0.999,
            rms_power_state: 0.0,
            thermal_gr_db_state: 0.0,
            peak_gain_state: 1.0,
        }
    }
}

impl DualStageLimiter {
    pub fn reset(&mut self) {
        self.rms_power_state = 0.0;
        self.thermal_gr_db_state = 0.0;
        self.peak_gain_state = 1.0;
    }

    pub fn configure(&mut self, sample_rate_hz: u32, config: &FohDualLimiterConfig) {
        self.enabled = config.enabled;
        let sr = sample_rate_hz as f64;
        self.rms_thresh_db = config.rms_thermal_threshold_dbfs as f64;
        let rms_window_s = (config.rms_attack_ms.max(1.0) as f64) * 0.001;
        let rms_rel_s = (config.rms_release_ms.max(1.0) as f64) * 0.001;
        let peak_rel_s = (config.peak_release_ms.max(1.0) as f64) * 0.001;
        self.rms_env_coeff = (-1.0 / (sr * rms_window_s)).exp();
        self.rms_attack_coeff = (-1.0 / (sr * rms_window_s)).exp();
        self.rms_release_coeff = (-1.0 / (sr * rms_rel_s)).exp();
        self.peak_release_coeff = (-1.0 / (sr * peak_rel_s)).exp();
        self.peak_ceiling_lin =
            db_to_lin_f64(config.peak_excursion_ceiling_dbfs as f64).max(1.0e-6);
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> (f64, f64, f64) {
        if !self.enabled {
            return (input, 0.0, 0.0);
        }

        let sq = input * input;
        self.rms_power_state = flush_denormal(
            self.rms_env_coeff * self.rms_power_state + (1.0 - self.rms_env_coeff) * sq,
        );
        let rms_db = if self.rms_power_state <= 1.0e-18 {
            -180.0
        } else {
            10.0 * self.rms_power_state.log10()
        };
        let target_thermal_gr_db = (rms_db - self.rms_thresh_db).max(0.0);
        let coeff = if target_thermal_gr_db > self.thermal_gr_db_state {
            self.rms_attack_coeff
        } else {
            self.rms_release_coeff
        };
        self.thermal_gr_db_state =
            flush_denormal(coeff * self.thermal_gr_db_state + (1.0 - coeff) * target_thermal_gr_db);
        let thermal_gain = db_to_lin_f64(-self.thermal_gr_db_state);
        let after_thermal = input * thermal_gain;

        let abs_after = after_thermal.abs();
        let required_peak_gain = if abs_after > self.peak_ceiling_lin {
            self.peak_ceiling_lin / abs_after
        } else {
            1.0
        };
        if required_peak_gain < self.peak_gain_state {
            self.peak_gain_state = required_peak_gain;
        } else {
            self.peak_gain_state = self.peak_release_coeff * self.peak_gain_state
                + (1.0 - self.peak_release_coeff) * required_peak_gain;
        }
        let limited = (after_thermal * self.peak_gain_state)
            .clamp(-self.peak_ceiling_lin, self.peak_ceiling_lin);
        let peak_gr_db = if self.peak_gain_state >= 0.999999 {
            0.0
        } else {
            (-20.0 * self.peak_gain_state.max(1.0e-12).log10()).max(0.0)
        };
        (limited, self.thermal_gr_db_state, peak_gr_db)
    }
}
