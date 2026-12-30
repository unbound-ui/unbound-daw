use std::f64::consts::PI;

use crate::smoother::flush_denormal;

use super::config::{BreathProtectionConfig, db_to_linear};
use super::fft::SPECTRUM_BINS;

#[derive(Debug, Clone)]
pub struct SibilanceDetector {
    sample_rate_hz: f64,
    hp_b0: f64,
    hp_b1: f64,
    hp_a1: f64,
    hp_x1: f64,
    hp_y1: f64,
    prev_sample: f64,
    frame_zcr_count: f64,
    frame_total_energy: f64,
    frame_hf_energy: f64,
    frame_sample_count: usize,
    prev_mag: Vec<f64>,
    activity: f64,
    attack_coeff: f64,
    release_coeff: f64,
}

impl SibilanceDetector {
    pub fn new(sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let cutoff_hz = (3_800.0_f64).min(sr * 0.42);
        let rc = 1.0 / (2.0 * PI * cutoff_hz);
        let dt = 1.0 / sr;
        let alpha = rc / (rc + dt);

        let hop_rate = sr / 128.0;
        let attack_coeff = 1.0 - (-1.0 / (0.002 * hop_rate).max(1.0)).exp();
        let release_coeff = 1.0 - (-1.0 / (0.025 * hop_rate).max(1.0)).exp();

        Self {
            sample_rate_hz: sr,
            hp_b0: alpha,
            hp_b1: -alpha,
            hp_a1: alpha,
            hp_x1: 0.0,
            hp_y1: 0.0,
            prev_sample: 0.0,
            frame_zcr_count: 0.0,
            frame_total_energy: 0.0,
            frame_hf_energy: 0.0,
            frame_sample_count: 0,
            prev_mag: vec![0.0; SPECTRUM_BINS],
            activity: 0.0,
            attack_coeff,
            release_coeff,
        }
    }

    pub fn reset(&mut self) {
        self.hp_x1 = 0.0;
        self.hp_y1 = 0.0;
        self.prev_sample = 0.0;
        self.frame_zcr_count = 0.0;
        self.frame_total_energy = 0.0;
        self.frame_hf_energy = 0.0;
        self.frame_sample_count = 0;
        self.prev_mag.fill(0.0);
        self.activity = 0.0;
    }

    #[inline]
    pub fn push_sample(&mut self, sample: f64) {
        let s = if sample.is_finite() { sample } else { 0.0 };
        let hp = flush_denormal(self.hp_b0 * s + self.hp_b1 * self.hp_x1 + self.hp_a1 * self.hp_y1);
        self.hp_x1 = s;
        self.hp_y1 = hp;

        if (s >= 0.0 && self.prev_sample < 0.0) || (s < 0.0 && self.prev_sample >= 0.0) {
            self.frame_zcr_count += 1.0;
        }
        self.prev_sample = s;
        self.frame_total_energy += s * s;
        self.frame_hf_energy += hp * hp;
        self.frame_sample_count += 1;
    }

    pub fn analyze_frame(&mut self, mag: &[f64], config: &BreathProtectionConfig) -> f64 {
        let count = self.frame_sample_count.max(1) as f64;
        let zcr_rate = self.frame_zcr_count / count;
        let rms = (self.frame_total_energy / count).sqrt();
        let hf_ratio = if self.frame_total_energy > 1e-12 {
            (self.frame_hf_energy / self.frame_total_energy).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let mut pos_flux = 0.0;
        let mut mag_sum = 1e-9;
        let bins = mag.len().min(self.prev_mag.len());
        for k in 0..bins {
            let m = if mag[k].is_finite() {
                mag[k].max(0.0)
            } else {
                0.0
            };
            let diff = m - self.prev_mag[k];
            if diff > 0.0 {
                pos_flux += diff;
            }
            mag_sum += m;
            self.prev_mag[k] = m;
        }
        let norm_flux = (pos_flux / mag_sum).clamp(0.0, 1.0);

        self.frame_zcr_count = 0.0;
        self.frame_total_energy = 0.0;
        self.frame_hf_energy = 0.0;
        self.frame_sample_count = 0;

        if !config.enabled || rms < 1e-5 {
            self.activity = flush_denormal(self.activity * (1.0 - self.release_coeff));
            return self.activity;
        }

        let zcr_hz = zcr_rate * self.sample_rate_hz * 0.5;
        let zcr_score = ((zcr_hz - 1_600.0) / 3_000.0).clamp(0.0, 1.0);
        let hf_score = ((hf_ratio - 0.14) / 0.42).clamp(0.0, 1.0);
        let flux_score = ((norm_flux - 0.18) / 0.45).clamp(0.0, 1.0);

        let breath_floor_lin = db_to_linear(config.breath_floor_dbfs);
        let breath_score = if rms <= breath_floor_lin * 2.5 && hf_ratio >= 0.18 {
            ((hf_ratio - 0.18) / 0.35).clamp(0.0, 1.0) * 0.85
        } else {
            0.0
        };

        let raw_score = (0.45 * hf_score + 0.35 * zcr_score + 0.20 * flux_score)
            .max(breath_score)
            .clamp(0.0, 1.0);

        let threshold = config.sibilance_threshold.clamp(0.05, 0.95);
        let target = if raw_score > threshold {
            ((raw_score - threshold) / (1.0 - threshold).max(0.05)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let coeff = if target > self.activity {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.activity = flush_denormal(self.activity + (target - self.activity) * coeff);
        self.activity
    }

    pub const fn activity(&self) -> f64 {
        self.activity
    }
}
