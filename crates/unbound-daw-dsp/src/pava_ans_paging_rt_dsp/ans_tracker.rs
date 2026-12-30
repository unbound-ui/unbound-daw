use super::params::{MAX_ANS_BOOST_DB, PavaZoneRtConfig, linear_to_db, time_coeff};

#[derive(Debug, Clone, Copy)]
pub struct AnsTrackerState {
    env_power: f32,
    ambient_noise_dbfs: f32,
    applied_boost_db: f32,
    frozen: bool,
    attack_coeff: f32,
    release_coeff: f32,
}

impl Default for AnsTrackerState {
    fn default() -> Self {
        Self {
            env_power: 0.0,
            ambient_noise_dbfs: -120.0,
            applied_boost_db: 0.0,
            frozen: false,
            attack_coeff: 0.999,
            release_coeff: 0.9995,
        }
    }
}

impl AnsTrackerState {
    pub fn configure(&mut self, sample_rate_hz: f32, cfg: &PavaZoneRtConfig) {
        self.attack_coeff = time_coeff(sample_rate_hz, cfg.ans_attack_ms);
        self.release_coeff = time_coeff(sample_rate_hz, cfg.ans_release_ms);
    }

    pub fn reset(&mut self) {
        self.env_power = 0.0;
        self.ambient_noise_dbfs = -120.0;
        self.applied_boost_db = 0.0;
        self.frozen = false;
    }

    #[inline]
    pub fn process_sample(&mut self, ambient_sample: f32, cfg: &PavaZoneRtConfig) -> f32 {
        if !cfg.ans_enabled {
            self.frozen = false;
            self.applied_boost_db = 0.0;
            let sample_power = ambient_sample * ambient_sample;
            let coeff = if sample_power > self.env_power {
                self.attack_coeff
            } else {
                self.release_coeff
            };
            self.env_power = coeff * self.env_power + (1.0 - coeff) * sample_power;
            if self.env_power < 1.0e-12 {
                self.env_power = 0.0;
            }
            self.ambient_noise_dbfs = linear_to_db(self.env_power.sqrt());
            return 0.0;
        }

        if cfg.paging_active && cfg.ans_freeze_on_paging {
            self.frozen = true;
            return self.applied_boost_db;
        }

        self.frozen = false;
        let sample_power = ambient_sample * ambient_sample;
        let env_coeff = if sample_power > self.env_power {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env_power = env_coeff * self.env_power + (1.0 - env_coeff) * sample_power;
        if self.env_power < 1.0e-12 {
            self.env_power = 0.0;
        }

        let ambient_rms = self.env_power.sqrt();
        let ambient_dbfs = linear_to_db(ambient_rms);
        self.ambient_noise_dbfs = ambient_dbfs;

        let max_boost = cfg.ans_max_boost_db.clamp(0.0, MAX_ANS_BOOST_DB);
        let target_boost = (ambient_dbfs - cfg.ans_threshold_dbfs).clamp(0.0, max_boost);
        let gain_coeff = if target_boost > self.applied_boost_db {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.applied_boost_db =
            gain_coeff * self.applied_boost_db + (1.0 - gain_coeff) * target_boost;
        self.applied_boost_db = self.applied_boost_db.clamp(0.0, max_boost);
        self.applied_boost_db
    }

    #[inline]
    pub fn ambient_noise_dbfs(&self) -> f32 {
        self.ambient_noise_dbfs
    }

    #[inline]
    pub fn applied_boost_db(&self) -> f32 {
        self.applied_boost_db
    }

    #[inline]
    pub fn is_frozen(&self) -> bool {
        self.frozen
    }
}
