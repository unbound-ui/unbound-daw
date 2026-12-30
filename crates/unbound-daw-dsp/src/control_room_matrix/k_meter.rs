use serde::{Deserialize, Serialize};

use super::{linear_to_db_f64, sanitize_f64, sanitize_sample_rate};

pub const K_METER_RMS_WINDOW_SECS: f64 = 0.6;
pub const K_METER_PEAK_HOLD_SECS: f64 = 1.5;
pub const K_METER_PEAK_FALLBACK_DB_PER_SEC: f64 = 13.3;
pub const K_METER_FLOOR_DBFS: f64 = -120.0;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum KScaleMode {
    K12,
    #[default]
    K14,
    K20,
}

impl KScaleMode {
    #[inline]
    pub const fn offset_db(self) -> f32 {
        match self {
            Self::K12 => 12.0,
            Self::K14 => 14.0,
            Self::K20 => 20.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ControlRoomMeterSnapshot {
    pub k_scale: KScaleMode,
    pub left_rms_dbfs: f32,
    pub right_rms_dbfs: f32,
    pub left_rms_k_db: f32,
    pub right_rms_k_db: f32,
    pub left_peak_dbfs: f32,
    pub right_peak_dbfs: f32,
    pub left_peak_k_db: f32,
    pub right_peak_k_db: f32,
    pub correlation: f32,
}

impl Default for ControlRoomMeterSnapshot {
    fn default() -> Self {
        let scale = KScaleMode::default();
        let floor = K_METER_FLOOR_DBFS as f32;
        let offset = scale.offset_db();
        Self {
            k_scale: scale,
            left_rms_dbfs: floor,
            right_rms_dbfs: floor,
            left_rms_k_db: floor + offset,
            right_rms_k_db: floor + offset,
            left_peak_dbfs: floor,
            right_peak_dbfs: floor,
            left_peak_k_db: floor + offset,
            right_peak_k_db: floor + offset,
            correlation: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KSystemMeter {
    scale: KScaleMode,
    rms_alpha: f64,
    corr_alpha: f64,
    peak_hold_samples: usize,
    peak_decay_coeff: f64,
    left_power: f64,
    right_power: f64,
    left_peak: f64,
    right_peak: f64,
    left_hold_remaining: usize,
    right_hold_remaining: usize,
    corr_lr: f64,
    corr_ll: f64,
    corr_rr: f64,
}

impl KSystemMeter {
    pub fn new(sample_rate_hz: f64, scale: KScaleMode) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let rms_alpha = (1.0 - (-1.0 / (K_METER_RMS_WINDOW_SECS * sr)).exp()).clamp(1e-7, 1.0);
        let corr_alpha = (1.0 - (-1.0 / (0.3 * sr)).exp()).clamp(1e-7, 1.0);
        let peak_hold_samples = ((K_METER_PEAK_HOLD_SECS * sr).round() as usize).max(1);
        let peak_decay_coeff = 10.0_f64.powf(-K_METER_PEAK_FALLBACK_DB_PER_SEC / (20.0 * sr));
        Self {
            scale,
            rms_alpha,
            corr_alpha,
            peak_hold_samples,
            peak_decay_coeff,
            left_power: 0.0,
            right_power: 0.0,
            left_peak: 0.0,
            right_peak: 0.0,
            left_hold_remaining: 0,
            right_hold_remaining: 0,
            corr_lr: 0.0,
            corr_ll: 0.0,
            corr_rr: 0.0,
        }
    }

    pub fn set_scale(&mut self, scale: KScaleMode) {
        self.scale = scale;
    }

    #[inline]
    pub const fn scale(&self) -> KScaleMode {
        self.scale
    }

    pub fn reset(&mut self) {
        self.left_power = 0.0;
        self.right_power = 0.0;
        self.left_peak = 0.0;
        self.right_peak = 0.0;
        self.left_hold_remaining = 0;
        self.right_hold_remaining = 0;
        self.corr_lr = 0.0;
        self.corr_ll = 0.0;
        self.corr_rr = 0.0;
    }

    #[inline]
    pub fn push_sample(&mut self, left: f64, right: f64) {
        let l = sanitize_f64(left);
        let r = sanitize_f64(right);
        let l2 = l * l;
        let r2 = r * r;

        self.left_power = sanitize_f64(self.left_power + self.rms_alpha * (l2 - self.left_power));
        self.right_power =
            sanitize_f64(self.right_power + self.rms_alpha * (r2 - self.right_power));

        let abs_l = l.abs();
        if abs_l >= self.left_peak {
            self.left_peak = abs_l;
            self.left_hold_remaining = self.peak_hold_samples;
        } else if self.left_hold_remaining > 0 {
            self.left_hold_remaining -= 1;
        } else {
            self.left_peak = sanitize_f64(self.left_peak * self.peak_decay_coeff);
        }

        let abs_r = r.abs();
        if abs_r >= self.right_peak {
            self.right_peak = abs_r;
            self.right_hold_remaining = self.peak_hold_samples;
        } else if self.right_hold_remaining > 0 {
            self.right_hold_remaining -= 1;
        } else {
            self.right_peak = sanitize_f64(self.right_peak * self.peak_decay_coeff);
        }

        self.corr_lr = sanitize_f64(self.corr_lr + self.corr_alpha * (l * r - self.corr_lr));
        self.corr_ll = sanitize_f64(self.corr_ll + self.corr_alpha * (l2 - self.corr_ll));
        self.corr_rr = sanitize_f64(self.corr_rr + self.corr_alpha * (r2 - self.corr_rr));
    }

    #[inline]
    pub fn snapshot(&self) -> ControlRoomMeterSnapshot {
        let left_rms_linear = (2.0 * self.left_power).max(0.0).sqrt();
        let right_rms_linear = (2.0 * self.right_power).max(0.0).sqrt();

        let left_rms_dbfs = linear_to_db_f64(left_rms_linear, K_METER_FLOOR_DBFS) as f32;
        let right_rms_dbfs = linear_to_db_f64(right_rms_linear, K_METER_FLOOR_DBFS) as f32;
        let left_peak_dbfs = linear_to_db_f64(self.left_peak, K_METER_FLOOR_DBFS) as f32;
        let right_peak_dbfs = linear_to_db_f64(self.right_peak, K_METER_FLOOR_DBFS) as f32;

        let offset = self.scale.offset_db();
        let denom = (self.corr_ll * self.corr_rr).max(0.0).sqrt();
        let correlation = if denom > 1e-12 {
            (self.corr_lr / denom).clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };

        ControlRoomMeterSnapshot {
            k_scale: self.scale,
            left_rms_dbfs,
            right_rms_dbfs,
            left_rms_k_db: left_rms_dbfs + offset,
            right_rms_k_db: right_rms_dbfs + offset,
            left_peak_dbfs,
            right_peak_dbfs,
            left_peak_k_db: left_peak_dbfs + offset,
            right_peak_k_db: right_peak_dbfs + offset,
            correlation,
        }
    }
}
