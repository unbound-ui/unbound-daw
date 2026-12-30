use std::f64::consts::PI;

use crate::smoother::flush_denormal;

const STAGE1_DB_GAIN: f64 = 3.999_843_853_973_347;
const STAGE1_F0_HZ: f64 = 1_681.974_450_955_533;
const STAGE1_Q: f64 = 0.707_175_236_955_419_6;
const STAGE1_VB_EXP: f64 = 0.499_666_774_154_541_6;

const STAGE2_F0_HZ: f64 = 38.135_470_876_024_44;
const STAGE2_Q: f64 = 0.500_327_037_323_877_3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn from_unnormalized(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        let inv_a0 = if a0.is_finite() && a0.abs() > 1e-18 {
            1.0 / a0
        } else {
            1.0
        };
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    pub fn bs1770_stage1_high_shelf(sample_rate_hz: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz > 1.0 {
            sample_rate_hz
        } else {
            48_000.0
        };
        let f0 = STAGE1_F0_HZ.min(sr * 0.45);
        let k = (PI * f0 / sr).tan();
        let vh = 10.0_f64.powf(STAGE1_DB_GAIN / 20.0);
        let vb = vh.powf(STAGE1_VB_EXP);
        let k2 = k * k;
        let a0 = 1.0 + k / STAGE1_Q + k2;
        let b0 = vh + vb * k / STAGE1_Q + k2;
        let b1 = 2.0 * (k2 - vh);
        let b2 = vh - vb * k / STAGE1_Q + k2;
        let a1 = 2.0 * (k2 - 1.0);
        let a2 = 1.0 - k / STAGE1_Q + k2;
        Self::from_unnormalized(b0, b1, b2, a0, a1, a2)
    }

    pub fn bs1770_stage2_rlb_highpass(sample_rate_hz: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz > 1.0 {
            sample_rate_hz
        } else {
            48_000.0
        };
        let f0 = STAGE2_F0_HZ.min(sr * 0.45);
        let k = (PI * f0 / sr).tan();
        let k2 = k * k;
        let a0 = 1.0 + k / STAGE2_Q + k2;
        let a1 = 2.0 * (k2 - 1.0);
        let a2 = 1.0 - k / STAGE2_Q + k2;
        Self::from_unnormalized(1.0, -2.0, 1.0, a0, a1, a2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KWeightingBiquad {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl KWeightingBiquad {
    pub const fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub const fn coeffs(&self) -> BiquadCoeffs {
        self.coeffs
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let x = if input.is_finite() {
            flush_denormal(input)
        } else {
            0.0
        };
        let out = flush_denormal(self.coeffs.b0 * x + self.z1);
        let next_z1 = flush_denormal(self.coeffs.b1 * x - self.coeffs.a1 * out + self.z2);
        let next_z2 = flush_denormal(self.coeffs.b2 * x - self.coeffs.a2 * out);
        self.z1 = if next_z1.is_finite() { next_z1 } else { 0.0 };
        self.z2 = if next_z2.is_finite() { next_z2 } else { 0.0 };
        if out.is_finite() { out } else { 0.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bs1770KWeightingChannel {
    stage1: KWeightingBiquad,
    stage2: KWeightingBiquad,
}

impl Bs1770KWeightingChannel {
    pub fn new(sample_rate_hz: f64) -> Self {
        Self {
            stage1: KWeightingBiquad::new(BiquadCoeffs::bs1770_stage1_high_shelf(sample_rate_hz)),
            stage2: KWeightingBiquad::new(BiquadCoeffs::bs1770_stage2_rlb_highpass(sample_rate_hz)),
        }
    }

    pub const fn stage1_coeffs(&self) -> BiquadCoeffs {
        self.stage1.coeffs()
    }

    pub const fn stage2_coeffs(&self) -> BiquadCoeffs {
        self.stage2.coeffs()
    }

    pub fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    #[inline]
    pub fn process(&mut self, sample: f64) -> f64 {
        let s1 = self.stage1.process(sample);
        self.stage2.process(s1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoKWeightingFilter {
    left: Bs1770KWeightingChannel,
    right: Bs1770KWeightingChannel,
}

impl StereoKWeightingFilter {
    pub fn new(sample_rate_hz: f64) -> Self {
        Self {
            left: Bs1770KWeightingChannel::new(sample_rate_hz),
            right: Bs1770KWeightingChannel::new(sample_rate_hz),
        }
    }

    pub const fn stage1_coeffs(&self) -> BiquadCoeffs {
        self.left.stage1_coeffs()
    }

    pub const fn stage2_coeffs(&self) -> BiquadCoeffs {
        self.left.stage2_coeffs()
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    #[inline]
    pub fn process_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        (self.left.process(left), self.right.process(right))
    }
}
