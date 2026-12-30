use serde::{Deserialize, Serialize};

use crate::smoother::{ParamSmoother, flush_denormal};

use super::params::{
    db_to_linear, linear_to_dbtp, sanitize_or, sanitize_sample, sanitize_sample_rate,
};

pub const MIN_AUDITION_COMPENSATION_DB: f64 = -36.0;
pub const MAX_AUDITION_COMPENSATION_DB: f64 = 24.0;
pub const DEFAULT_AUDITION_SMOOTHING_TAU_MS: f64 = 15.0;
pub const MIN_AUDITION_SMOOTHING_TAU_MS: f64 = 1.0;
pub const MAX_AUDITION_SMOOTHING_TAU_MS: f64 = 200.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LoudnessNormAuditionState {
    pub enabled: bool,
    pub compensation_db: f64,
    pub current_gain_db: f64,
    pub target_gain_db: f64,
    pub settled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoudnessNormAudition {
    enabled: bool,
    compensation_db: f64,
    gain_smoother: ParamSmoother,
    sample_rate_hz: f64,
    smoothing_tau_ms: f64,
}

impl LoudnessNormAudition {
    pub fn new(sample_rate_hz: f64) -> Self {
        Self::with_smoothing_tau_ms(sample_rate_hz, DEFAULT_AUDITION_SMOOTHING_TAU_MS)
    }

    pub fn with_smoothing_tau_ms(sample_rate_hz: f64, tau_ms: f64) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let tau = sanitize_or(tau_ms, DEFAULT_AUDITION_SMOOTHING_TAU_MS)
            .clamp(MIN_AUDITION_SMOOTHING_TAU_MS, MAX_AUDITION_SMOOTHING_TAU_MS);
        Self {
            enabled: false,
            compensation_db: 0.0,
            gain_smoother: ParamSmoother::new(1.0, tau, sr),
            sample_rate_hz: sr,
            smoothing_tau_ms: tau,
        }
    }

    pub fn reset(&mut self) {
        let target = self.desired_gain_linear();
        self.gain_smoother.reset(target);
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        let target = self.desired_gain_linear();
        self.gain_smoother.set_target(target);
    }

    pub fn set_compensation_db(&mut self, compensation_db: f64) {
        self.compensation_db = sanitize_or(compensation_db, 0.0)
            .clamp(MIN_AUDITION_COMPENSATION_DB, MAX_AUDITION_COMPENSATION_DB);
        let target = self.desired_gain_linear();
        self.gain_smoother.set_target(target);
    }

    pub fn set_target_and_measured_lufs(&mut self, target_lufs: f64, measured_lufs: f64) {
        if target_lufs.is_finite() && measured_lufs.is_finite() {
            self.set_compensation_db(target_lufs - measured_lufs);
        }
    }

    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub const fn compensation_db(&self) -> f64 {
        self.compensation_db
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub const fn smoothing_tau_ms(&self) -> f64 {
        self.smoothing_tau_ms
    }

    pub const fn current_gain_linear(&self) -> f64 {
        self.gain_smoother.current()
    }

    pub const fn target_gain_linear(&self) -> f64 {
        self.gain_smoother.target()
    }

    pub fn is_settled(&self) -> bool {
        self.gain_smoother.is_settled()
    }

    pub fn state(&self) -> LoudnessNormAuditionState {
        LoudnessNormAuditionState {
            enabled: self.enabled,
            compensation_db: self.compensation_db,
            current_gain_db: linear_to_dbtp(self.gain_smoother.current()),
            target_gain_db: linear_to_dbtp(self.gain_smoother.target()),
            settled: self.gain_smoother.is_settled(),
        }
    }

    #[inline]
    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let g = self.gain_smoother.next();
        let l = flush_denormal(sanitize_sample(left) * g);
        let r = flush_denormal(sanitize_sample(right) * g);
        (l, r)
    }

    pub fn process_block(&mut self, left: &mut [f64], right: &mut [f64]) {
        let frames = left.len().min(right.len());
        for i in 0..frames {
            let (l, r) = self.process_sample_stereo(left[i], right[i]);
            left[i] = l;
            right[i] = r;
        }
    }

    #[inline]
    fn desired_gain_linear(&self) -> f64 {
        if self.enabled {
            db_to_linear(self.compensation_db)
        } else {
            1.0
        }
    }
}
