use std::f32::consts::PI;

use super::config::{MAGQUENCH_DENORMAL_FLOOR, MAGQUENCH_RT_SPECTRUM_BINS};

const BUTTERWORTH_Q: f32 = core::f32::consts::FRAC_1_SQRT_2;
const DB_FLOOR_LINEAR: f32 = 1.0e-6;
const DB_POWER_FLOOR: f32 = 1.0e-12;
const MIN_DB: f32 = -120.0;
const MAX_DB: f32 = 0.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

pub fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.is_subnormal() || value.abs() < MAGQUENCH_DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

pub fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample != 0.0 && (sample.is_subnormal() || sample.abs() < MAGQUENCH_DENORMAL_FLOOR) {
        return (0.0, true);
    }
    (sample, false)
}

pub fn design_lowpass(sample_rate_hz: f32, cutoff_hz: f32) -> BiquadCoeffs {
    let omega = 2.0 * PI * (cutoff_hz / sample_rate_hz);
    let cos_w = omega.cos();
    let sin_w = omega.sin();
    let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
    let a0 = 1.0 + alpha;
    let inv_a0 = 1.0 / a0;
    let b1 = (1.0 - cos_w) * inv_a0;
    let b0 = 0.5 * b1;
    let b2 = b0;
    let a1 = (-2.0 * cos_w) * inv_a0;
    let a2 = (1.0 - alpha) * inv_a0;
    BiquadCoeffs { b0, b1, b2, a1, a2 }
}

pub fn design_highpass(sample_rate_hz: f32, cutoff_hz: f32) -> BiquadCoeffs {
    let omega = 2.0 * PI * (cutoff_hz / sample_rate_hz);
    let cos_w = omega.cos();
    let sin_w = omega.sin();
    let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
    let a0 = 1.0 + alpha;
    let inv_a0 = 1.0 / a0;
    let b0 = 0.5 * (1.0 + cos_w) * inv_a0;
    let b1 = -(1.0 + cos_w) * inv_a0;
    let b2 = b0;
    let a1 = (-2.0 * cos_w) * inv_a0;
    let a2 = (1.0 - alpha) * inv_a0;
    BiquadCoeffs { b0, b1, b2, a1, a2 }
}

pub fn process_biquad_tdf2(coeffs: &BiquadCoeffs, state: &mut [f32; 2], input: f32) -> f32 {
    let output = flush_denormal(coeffs.b0 * input + state[0]);
    state[0] = flush_denormal(coeffs.b1 * input - coeffs.a1 * output + state[1]);
    state[1] = flush_denormal(coeffs.b2 * input - coeffs.a2 * output);
    output
}

pub fn process_cascade_4(
    first: &BiquadCoeffs,
    second: &BiquadCoeffs,
    state: &mut [f32; 4],
    input: f32,
) -> f32 {
    let mut s1 = [state[0], state[1]];
    let mid = process_biquad_tdf2(first, &mut s1, input);
    state[0] = s1[0];
    state[1] = s1[1];

    let mut s2 = [state[2], state[3]];
    let out = process_biquad_tdf2(second, &mut s2, mid);
    state[2] = s2[0];
    state[3] = s2[1];
    out
}

pub fn build_goertzel_coeffs(sample_rate_hz: f32) -> [f32; MAGQUENCH_RT_SPECTRUM_BINS] {
    let mut coeffs = [0.0_f32; MAGQUENCH_RT_SPECTRUM_BINS];
    let min_hz = (sample_rate_hz * 0.005).max(50.0);
    let max_hz = sample_rate_hz * 0.45;
    let span = (max_hz - min_hz).max(1.0);
    let denom = (MAGQUENCH_RT_SPECTRUM_BINS.saturating_sub(1)) as f32;
    for (idx, slot) in coeffs.iter_mut().enumerate() {
        let ratio = (idx as f32) / denom;
        let freq_hz = min_hz + span * ratio;
        let omega = 2.0 * PI * (freq_hz / sample_rate_hz);
        *slot = 2.0 * omega.cos();
    }
    coeffs
}

pub fn linear_amp_to_db(amp: f32) -> f32 {
    let clamped = if amp.is_finite() {
        amp.max(DB_FLOOR_LINEAR)
    } else {
        DB_FLOOR_LINEAR
    };
    (20.0 * clamped.log10()).clamp(MIN_DB, MAX_DB)
}

pub fn power_to_db(power: f32) -> f32 {
    let clamped = if power.is_finite() {
        power.max(DB_POWER_FLOOR)
    } else {
        DB_POWER_FLOOR
    };
    (10.0 * clamped.log10()).clamp(MIN_DB, MAX_DB)
}
