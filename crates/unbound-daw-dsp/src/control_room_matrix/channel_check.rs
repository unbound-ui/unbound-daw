use std::f64::consts::FRAC_1_SQRT_2;

use serde::{Deserialize, Serialize};

use super::sanitize_f64;
use super::smoother::{DEFAULT_RAMP_MS, RaisedCosineRamp};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum ChannelCheckMode {
    #[default]
    Stereo,
    MonoSum,
    LeftOnly,
    RightOnly,
    SideDiff,
    PolarityInvertLeft,
    PolarityInvertRight,
    SwapLR,
}

impl ChannelCheckMode {
    #[inline]
    pub const fn matrix_coeffs(self) -> [f64; 4] {
        match self {
            Self::Stereo => [1.0, 0.0, 0.0, 1.0],
            Self::MonoSum => [FRAC_1_SQRT_2, FRAC_1_SQRT_2, FRAC_1_SQRT_2, FRAC_1_SQRT_2],
            Self::LeftOnly => [1.0, 0.0, 1.0, 0.0],
            Self::RightOnly => [0.0, 1.0, 0.0, 1.0],
            Self::SideDiff => [FRAC_1_SQRT_2, -FRAC_1_SQRT_2, FRAC_1_SQRT_2, -FRAC_1_SQRT_2],
            Self::PolarityInvertLeft => [-1.0, 0.0, 0.0, 1.0],
            Self::PolarityInvertRight => [1.0, 0.0, 0.0, -1.0],
            Self::SwapLR => [0.0, 1.0, 1.0, 0.0],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelCheckProcessor {
    mode: ChannelCheckMode,
    m_ll: RaisedCosineRamp,
    m_lr: RaisedCosineRamp,
    m_rl: RaisedCosineRamp,
    m_rr: RaisedCosineRamp,
}

impl ChannelCheckProcessor {
    pub fn new(sample_rate_hz: f64, initial_mode: ChannelCheckMode) -> Self {
        let coeffs = initial_mode.matrix_coeffs();
        Self {
            mode: initial_mode,
            m_ll: RaisedCosineRamp::new(coeffs[0], DEFAULT_RAMP_MS, sample_rate_hz),
            m_lr: RaisedCosineRamp::new(coeffs[1], DEFAULT_RAMP_MS, sample_rate_hz),
            m_rl: RaisedCosineRamp::new(coeffs[2], DEFAULT_RAMP_MS, sample_rate_hz),
            m_rr: RaisedCosineRamp::new(coeffs[3], DEFAULT_RAMP_MS, sample_rate_hz),
        }
    }

    pub fn set_mode(&mut self, mode: ChannelCheckMode) {
        self.mode = mode;
        let coeffs = mode.matrix_coeffs();
        self.m_ll.set_target(coeffs[0]);
        self.m_lr.set_target(coeffs[1]);
        self.m_rl.set_target(coeffs[2]);
        self.m_rr.set_target(coeffs[3]);
    }

    pub fn reset(&mut self, mode: ChannelCheckMode) {
        self.mode = mode;
        let coeffs = mode.matrix_coeffs();
        self.m_ll.reset(coeffs[0]);
        self.m_lr.reset(coeffs[1]);
        self.m_rl.reset(coeffs[2]);
        self.m_rr.reset(coeffs[3]);
    }

    #[inline]
    pub const fn mode(&self) -> ChannelCheckMode {
        self.mode
    }

    #[inline]
    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let l = sanitize_f64(left);
        let r = sanitize_f64(right);
        let ll = self.m_ll.next_value();
        let lr = self.m_lr.next_value();
        let rl = self.m_rl.next_value();
        let rr = self.m_rr.next_value();
        let out_l = sanitize_f64(ll * l + lr * r);
        let out_r = sanitize_f64(rl * l + rr * r);
        (out_l, out_r)
    }
}
