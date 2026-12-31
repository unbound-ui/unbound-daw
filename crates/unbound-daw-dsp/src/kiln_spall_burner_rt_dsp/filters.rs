use super::config::{KILN_DENORMAL_FLOOR, KILN_RT_SPECTRUM_BINS};

const BUTTERWORTH_Q: f32 = core::f32::consts::FRAC_1_SQRT_2;
const MIN_DB: f32 = -120.0;
const MAX_DB: f32 = 24.0;
const MIN_POWER: f32 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

impl BiquadCoeffs {
    pub fn lowpass(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let omega = core::f32::consts::TAU * cutoff_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (one_minus_cos * 0.5) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (one_minus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn highpass(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let omega = core::f32::consts::TAU * cutoff_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (one_plus_cos * 0.5) * inv_a0,
            b1: -one_plus_cos * inv_a0,
            b2: (one_plus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

pub fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < KILN_DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

pub fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample != 0.0 && sample.abs() < KILN_DENORMAL_FLOOR {
        return (0.0, true);
    }
    (sample, false)
}

pub fn process_biquad(coeffs: &BiquadCoeffs, state: &mut [f32; 2], input: f32) -> f32 {
    let output = flush_denormal(coeffs.b0 * input + state[0]);
    state[0] = flush_denormal(coeffs.b1 * input - coeffs.a1 * output + state[1]);
    state[1] = flush_denormal(coeffs.b2 * input - coeffs.a2 * output);
    output
}

pub fn process_biquad_cascade(
    first: &BiquadCoeffs,
    second: &BiquadCoeffs,
    state: &mut [f32; 4],
    input: f32,
) -> f32 {
    let mut s1 = [state[0], state[1]];
    let mid = process_biquad(first, &mut s1, input);
    state[0] = s1[0];
    state[1] = s1[1];

    let mut s2 = [state[2], state[3]];
    let out = process_biquad(second, &mut s2, mid);
    state[2] = s2[0];
    state[3] = s2[1];
    out
}

pub fn build_spectrum_goertzel_coeffs(sample_rate_hz: f32) -> [f32; KILN_RT_SPECTRUM_BINS] {
    let mut coeffs = [0.0_f32; KILN_RT_SPECTRUM_BINS];
    let min_hz = 20.0_f32.min(sample_rate_hz * 0.05);
    let max_hz = (sample_rate_hz * 0.45).max(min_hz * 2.0);
    let ratio = max_hz / min_hz;
    let denom = (KILN_RT_SPECTRUM_BINS.saturating_sub(1)).max(1) as f32;
    let mut idx = 0_usize;
    while idx < KILN_RT_SPECTRUM_BINS {
        let frac = (idx as f32) / denom;
        let freq_hz = min_hz * ratio.powf(frac);
        let omega = core::f32::consts::TAU * freq_hz / sample_rate_hz;
        coeffs[idx] = 2.0 * omega.cos();
        idx += 1;
    }
    coeffs
}

pub fn goertzel_block_power(samples: &[f32], coeff: f32) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut s1 = 0.0_f32;
    let mut s2 = 0.0_f32;
    for &sample in samples {
        let s0 = flush_denormal(sample + coeff * s1 - s2);
        s2 = s1;
        s1 = s0;
    }
    let raw_power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    let norm = (samples.len() as f32) * (samples.len() as f32);
    if !raw_power.is_finite() || raw_power <= 0.0 || norm <= 0.0 {
        0.0
    } else {
        flush_denormal(raw_power / norm)
    }
}

pub fn power_to_db(power: f32) -> f32 {
    let safe = if power.is_finite() && power > MIN_POWER {
        power
    } else {
        MIN_POWER
    };
    (10.0 * safe.log10()).clamp(MIN_DB, MAX_DB)
}
