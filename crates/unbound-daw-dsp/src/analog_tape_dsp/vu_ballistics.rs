use std::f64::consts::{PI, SQRT_2};

use crate::smoother::flush_denormal;

use super::error::{db_to_linear, linear_to_db, sanitize_f64};

const VU_NATURAL_FREQ_RAD_S: f64 = 13.5;
const VU_DAMPING_RATIO: f64 = 0.812;
const VU_MIN_DB: f64 = -40.0;
const PEAK_RELEASE_TAU_SECS: f64 = 0.25;
const OVERLOAD_VU_THRESHOLD: f64 = 3.0;
const OVERLOAD_PEAK_DBFS_THRESHOLD: f64 = -0.1;

#[derive(Debug, Clone, Copy)]
pub struct VuBallisticsChannel {
    dt: f64,
    ref_rectified_mean_inv: f64,
    needle_pos: f64,
    needle_vel: f64,
    peak_linear: f64,
    peak_decay: f64,
}

impl VuBallisticsChannel {
    pub fn new(sample_rate_hz: f64, reference_dbfs: f64) -> Self {
        let mut channel = Self {
            dt: 1.0 / sample_rate_hz.max(1.0),
            ref_rectified_mean_inv: compute_rectified_mean_inv(reference_dbfs),
            needle_pos: 0.0,
            needle_vel: 0.0,
            peak_linear: 0.0,
            peak_decay: compute_peak_decay(sample_rate_hz),
        };
        channel.reset();
        channel
    }

    pub fn update_params(&mut self, sample_rate_hz: f64, reference_dbfs: f64) {
        self.dt = 1.0 / sample_rate_hz.max(1.0);
        self.ref_rectified_mean_inv = compute_rectified_mean_inv(reference_dbfs);
        self.peak_decay = compute_peak_decay(sample_rate_hz);
    }

    pub fn reset(&mut self) {
        self.needle_pos = 0.0;
        self.needle_vel = 0.0;
        self.peak_linear = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, sample: f64) {
        let abs_val = sanitize_f64(sample).abs();
        if abs_val >= self.peak_linear {
            self.peak_linear = abs_val;
        } else {
            self.peak_linear = flush_denormal(self.peak_linear * self.peak_decay);
        }

        let target = abs_val * self.ref_rectified_mean_inv;
        self.step_ballistics(target);
    }

    #[inline]
    pub fn process_rectified_drive(&mut self, normalized_drive: f64) {
        let target = sanitize_f64(normalized_drive).max(0.0);
        self.step_ballistics(target);
    }

    #[inline]
    fn step_ballistics(&mut self, target: f64) {
        let wn = VU_NATURAL_FREQ_RAD_S;
        let wn2 = wn * wn;
        let two_zeta_wn = 2.0 * VU_DAMPING_RATIO * wn;

        let acc = wn2 * (target - self.needle_pos) - two_zeta_wn * self.needle_vel;
        let vel_next = self.needle_vel + acc * self.dt;
        let pos_next = self.needle_pos + vel_next * self.dt;

        self.needle_vel = flush_denormal(vel_next);
        self.needle_pos = flush_denormal(pos_next.max(0.0));
    }

    pub const fn needle_linear(&self) -> f64 {
        self.needle_pos
    }

    pub fn vu_db(&self) -> f64 {
        linear_to_db(self.needle_pos).max(VU_MIN_DB)
    }

    pub fn peak_dbfs(&self) -> f64 {
        linear_to_db(self.peak_linear).max(-120.0)
    }

    pub fn is_overloaded(&self) -> bool {
        self.vu_db() >= OVERLOAD_VU_THRESHOLD || self.peak_dbfs() >= OVERLOAD_PEAK_DBFS_THRESHOLD
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StereoVuBallistics {
    pub left: VuBallisticsChannel,
    pub right: VuBallisticsChannel,
}

impl StereoVuBallistics {
    pub fn new(sample_rate_hz: f64, reference_dbfs: f64) -> Self {
        Self {
            left: VuBallisticsChannel::new(sample_rate_hz, reference_dbfs),
            right: VuBallisticsChannel::new(sample_rate_hz, reference_dbfs),
        }
    }

    pub fn update_params(&mut self, sample_rate_hz: f64, reference_dbfs: f64) {
        self.left.update_params(sample_rate_hz, reference_dbfs);
        self.right.update_params(sample_rate_hz, reference_dbfs);
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    #[inline]
    pub fn process_frame(&mut self, left: f64, right: f64) {
        self.left.process_sample(left);
        self.right.process_sample(right);
    }
}

fn compute_rectified_mean_inv(reference_dbfs: f64) -> f64 {
    let ref_rms = db_to_linear(reference_dbfs);
    let rectified_mean = ref_rms * (2.0 * SQRT_2 / PI);
    1.0 / rectified_mean.max(1e-9)
}

fn compute_peak_decay(sample_rate_hz: f64) -> f64 {
    let sr = sample_rate_hz.max(1.0);
    (-1.0 / (PEAK_RELEASE_TAU_SECS * sr)).exp()
}
