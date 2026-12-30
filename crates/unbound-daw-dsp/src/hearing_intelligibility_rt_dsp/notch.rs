use core::f32::consts::TAU;

use crate::hearing_intelligibility_rt_dsp::processor::RtTinnitusNotchParam;
use crate::hearing_intelligibility_rt_dsp::sanitize::sanitize_rt_sample;

const MIN_NOTCH_HZ: f32 = 20.0;
const MAX_NYQUIST_RATIO: f32 = 0.45;
const MIN_Q_FACTOR: f32 = 0.5;
const MAX_Q_FACTOR: f32 = 24.0;
const MAX_NOTCH_DEPTH_DB: f32 = 48.0;

#[derive(Debug, Clone, Copy)]
pub(crate) struct BiquadCoeffs {
    pub(crate) b0: f32,
    pub(crate) b1: f32,
    pub(crate) b2: f32,
    pub(crate) a1: f32,
    pub(crate) a2: f32,
}

impl BiquadCoeffs {
    pub(crate) const fn unity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub(crate) fn peaking(
        sample_rate_hz: f32,
        center_hz: f32,
        q_factor: f32,
        gain_db: f32,
    ) -> Self {
        if gain_db.abs() <= 1.0e-3 {
            return Self::unity();
        }
        let max_hz = (sample_rate_hz * MAX_NYQUIST_RATIO).max(MIN_NOTCH_HZ);
        let freq = center_hz.clamp(MIN_NOTCH_HZ, max_hz);
        let q = q_factor.clamp(MIN_Q_FACTOR, MAX_Q_FACTOR);
        let a = 10.0_f32.powf(gain_db * 0.025);
        let omega = TAU * freq / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha / a);
        Self {
            b0: (1.0 + alpha * a) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: (1.0 - alpha * a) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha / a) * inv_a0,
        }
    }

    pub(crate) fn process(self, input: f32, z1: &mut f32, z2: &mut f32) -> f32 {
        let output = self.b0 * input + *z1;
        let next_z1 = self.b1 * input - self.a1 * output + *z2;
        let next_z2 = self.b2 * input - self.a2 * output;
        let (clean_z1, _) = sanitize_rt_sample(next_z1);
        let (clean_z2, _) = sanitize_rt_sample(next_z2);
        *z1 = clean_z1;
        *z2 = clean_z2;
        output
    }
}

pub(crate) fn build_tinnitus_notch_coeffs(
    sample_rate_hz: f32,
    param: &RtTinnitusNotchParam,
) -> BiquadCoeffs {
    if !param.enabled {
        return BiquadCoeffs::unity();
    }
    let depth = param.depth_db.abs().min(MAX_NOTCH_DEPTH_DB);
    if depth <= 1.0e-3 {
        return BiquadCoeffs::unity();
    }
    BiquadCoeffs::peaking(sample_rate_hz, param.center_hz, param.q_factor, -depth)
}
