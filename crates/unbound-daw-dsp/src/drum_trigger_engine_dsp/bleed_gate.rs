use super::multiband_detector::{
    BAND_COUNT, DB_FLOOR, MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ, linear_to_db, ms_to_coeff,
    sanitize_f32, sanitize_f64,
};
use crate::smoother::flush_denormal;

pub const MAX_AUX_BLEED_CHANNELS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BleedGateConfig {
    pub enabled: bool,
    pub open_db: f64,
    pub close_db: f64,
    pub bleed_rejection_ratio_db: f64,
    pub aux_weights: [f64; MAX_AUX_BLEED_CHANNELS],
    pub band_weights: [f64; BAND_COUNT],
    pub aux_attack_ms: f64,
    pub aux_release_ms: f64,
}

impl Default for BleedGateConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            open_db: -28.0,
            close_db: -34.0,
            bleed_rejection_ratio_db: 6.0,
            aux_weights: [1.0; MAX_AUX_BLEED_CHANNELS],
            band_weights: [1.0, 1.0, 1.0],
            aux_attack_ms: 0.5,
            aux_release_ms: 25.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BleedGateDecision {
    pub triggered: bool,
    pub suppressed: bool,
    pub gate_open: bool,
    pub bleed_floor_db: f32,
    pub bleed_confidence: f32,
    pub effective_open_db: f32,
}

#[derive(Debug, Clone)]
pub struct SuppressedBleedGate {
    sample_rate_hz: f64,
    config: BleedGateConfig,
    aux_envelopes: [f64; MAX_AUX_BLEED_CHANNELS],
    aux_attack_coeff: f64,
    aux_release_coeff: f64,
    gate_open: bool,
    last_bleed_floor_db: f64,
}

impl SuppressedBleedGate {
    pub fn new(sample_rate_hz: f64, config: BleedGateConfig) -> Self {
        let sr = sanitize_f64(sample_rate_hz).clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let mut gate = Self {
            sample_rate_hz: sr,
            config,
            aux_envelopes: [0.0; MAX_AUX_BLEED_CHANNELS],
            aux_attack_coeff: 0.0,
            aux_release_coeff: 0.0,
            gate_open: false,
            last_bleed_floor_db: DB_FLOOR,
        };
        gate.update_coeffs();
        gate
    }

    pub fn set_config(&mut self, config: BleedGateConfig) {
        self.config = config;
        self.update_coeffs();
    }

    fn update_coeffs(&mut self) {
        self.aux_attack_coeff = ms_to_coeff(
            self.config.aux_attack_ms.clamp(0.1, 20.0),
            self.sample_rate_hz,
        );
        self.aux_release_coeff = ms_to_coeff(
            self.config.aux_release_ms.clamp(2.0, 300.0),
            self.sample_rate_hz,
        );
    }

    pub fn reset(&mut self) {
        self.aux_envelopes = [0.0; MAX_AUX_BLEED_CHANNELS];
        self.gate_open = false;
        self.last_bleed_floor_db = DB_FLOOR;
    }

    #[inline]
    pub fn process_sample(
        &mut self,
        target_peak_db: f64,
        band_fast_env: &[f64; BAND_COUNT],
        aux_samples: &[f32; MAX_AUX_BLEED_CHANNELS],
        aux_active_count: usize,
        candidate_trigger: bool,
    ) -> BleedGateDecision {
        let clamped_aux_count = aux_active_count.min(MAX_AUX_BLEED_CHANNELS);
        let mut weighted_bleed_linear = 0.0;

        for ch in 0..clamped_aux_count {
            let x = sanitize_f32(aux_samples[ch]).abs();
            let env = self.aux_envelopes[ch];
            let coeff = if x > env {
                self.aux_attack_coeff
            } else {
                self.aux_release_coeff
            };
            let next_env = flush_denormal(env + coeff * (x - env));
            self.aux_envelopes[ch] = next_env;

            let weight = sanitize_f64(self.config.aux_weights[ch]).clamp(0.0, 4.0);
            let contrib = next_env * weight;
            if contrib > weighted_bleed_linear {
                weighted_bleed_linear = contrib;
            }
        }
        for ch in clamped_aux_count..MAX_AUX_BLEED_CHANNELS {
            self.aux_envelopes[ch] =
                flush_denormal(self.aux_envelopes[ch] * (1.0 - self.aux_release_coeff));
        }

        let mut band_scale = 0.0;
        let mut band_weight_sum = 0.0;
        for b in 0..BAND_COUNT {
            let w = sanitize_f64(self.config.band_weights[b]).clamp(0.0, 2.0);
            band_scale += w * sanitize_f64(band_fast_env[b]);
            band_weight_sum += w;
        }
        let target_band_db = if band_weight_sum > 1e-9 {
            linear_to_db(band_scale / band_weight_sum)
        } else {
            sanitize_f64(target_peak_db)
        };
        let target_level_db = sanitize_f64(target_peak_db).max(target_band_db);

        let bleed_floor_db = if clamped_aux_count > 0 {
            linear_to_db(weighted_bleed_linear)
        } else {
            DB_FLOOR
        };
        self.last_bleed_floor_db = bleed_floor_db;

        let open_db = sanitize_f64(self.config.open_db).clamp(DB_FLOOR, 6.0);
        let close_db = sanitize_f64(self.config.close_db).clamp(DB_FLOOR, open_db);
        let rejection_margin = sanitize_f64(self.config.bleed_rejection_ratio_db).clamp(0.0, 48.0);

        let effective_open_db = if self.config.enabled && clamped_aux_count > 0 {
            open_db.max(bleed_floor_db + rejection_margin)
        } else {
            open_db
        };
        let effective_close_db = if self.config.enabled && clamped_aux_count > 0 {
            close_db.max(bleed_floor_db + (rejection_margin - (open_db - close_db)).max(0.0))
        } else {
            close_db
        };

        if self.gate_open {
            if target_level_db < effective_close_db {
                self.gate_open = false;
            }
        } else if target_level_db >= effective_open_db {
            self.gate_open = true;
        }

        let bleed_excess_db = (bleed_floor_db + rejection_margin) - target_level_db;
        let bleed_confidence = if self.config.enabled && clamped_aux_count > 0 {
            (1.0 / (1.0 + (-bleed_excess_db * 0.35).exp())).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let mut triggered = false;
        let mut suppressed = false;
        if candidate_trigger {
            if target_level_db >= effective_open_db {
                triggered = true;
                self.gate_open = true;
            } else if self.config.enabled && clamped_aux_count > 0 && target_level_db >= open_db {
                suppressed = true;
            }
        }

        BleedGateDecision {
            triggered,
            suppressed,
            gate_open: self.gate_open,
            bleed_floor_db: bleed_floor_db as f32,
            bleed_confidence: bleed_confidence as f32,
            effective_open_db: effective_open_db as f32,
        }
    }

    pub const fn gate_open(&self) -> bool {
        self.gate_open
    }

    pub const fn last_bleed_floor_db(&self) -> f64 {
        self.last_bleed_floor_db
    }
}
