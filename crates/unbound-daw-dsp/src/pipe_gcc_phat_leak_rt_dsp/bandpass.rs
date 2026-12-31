use core::f32::consts::{FRAC_1_SQRT_2, TAU};

use crate::pipe_gcc_phat_leak_rt_dsp::config::PIPE_LEAK_DENORMAL_FLOOR;

#[derive(Debug, Clone, Copy)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct BandpassCoeffs {
    pub hp: BiquadCoeffs,
    pub lp: BiquadCoeffs,
}

pub fn sanitize_sample(sample: f32, sanitized_count: &mut u32) -> f32 {
    if !sample.is_finite() || (sample != 0.0 && sample.abs() < PIPE_LEAK_DENORMAL_FLOOR) {
        *sanitized_count = sanitized_count.saturating_add(1);
        0.0
    } else {
        sample
    }
}

pub fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < PIPE_LEAK_DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

pub fn design_butterworth_bandpass(
    sample_rate_hz: f32,
    low_hz: f32,
    high_hz: f32,
) -> BandpassCoeffs {
    BandpassCoeffs {
        hp: design_butterworth_hp(sample_rate_hz, low_hz),
        lp: design_butterworth_lp(sample_rate_hz, high_hz),
    }
}

fn design_butterworth_hp(sample_rate_hz: f32, cutoff_hz: f32) -> BiquadCoeffs {
    let omega = TAU * cutoff_hz / sample_rate_hz;
    let cos_w = omega.cos();
    let sin_w = omega.sin();
    let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
    let inv_a0 = 1.0 / (1.0 + alpha);
    let half_plus = 0.5 * (1.0 + cos_w);
    BiquadCoeffs {
        b0: half_plus * inv_a0,
        b1: -(1.0 + cos_w) * inv_a0,
        b2: half_plus * inv_a0,
        a1: (-2.0 * cos_w) * inv_a0,
        a2: (1.0 - alpha) * inv_a0,
    }
}

fn design_butterworth_lp(sample_rate_hz: f32, cutoff_hz: f32) -> BiquadCoeffs {
    let omega = TAU * cutoff_hz / sample_rate_hz;
    let cos_w = omega.cos();
    let sin_w = omega.sin();
    let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
    let inv_a0 = 1.0 / (1.0 + alpha);
    let half_minus = 0.5 * (1.0 - cos_w);
    BiquadCoeffs {
        b0: half_minus * inv_a0,
        b1: (1.0 - cos_w) * inv_a0,
        b2: half_minus * inv_a0,
        a1: (-2.0 * cos_w) * inv_a0,
        a2: (1.0 - alpha) * inv_a0,
    }
}

pub fn process_bandpass_sample(coeffs: &BandpassCoeffs, state: &mut [f32; 4], x: f32) -> f32 {
    let hp_y = coeffs.hp.b0 * x + state[0];
    state[0] = flush_denormal(coeffs.hp.b1 * x - coeffs.hp.a1 * hp_y + state[1]);
    state[1] = flush_denormal(coeffs.hp.b2 * x - coeffs.hp.a2 * hp_y);

    let lp_y = coeffs.lp.b0 * hp_y + state[2];
    state[2] = flush_denormal(coeffs.lp.b1 * hp_y - coeffs.lp.a1 * lp_y + state[3]);
    state[3] = flush_denormal(coeffs.lp.b2 * hp_y - coeffs.lp.a2 * lp_y);

    flush_denormal(lp_y)
}
