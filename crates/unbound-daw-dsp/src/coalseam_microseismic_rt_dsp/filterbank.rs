use std::f32::consts::PI;

use super::config::{COALSEAM_DENORMAL_FLOOR, COALSEAM_SPECTRUM_BINS};

const BUTTERWORTH_Q: f32 = std::f32::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

#[inline]
pub fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.is_subnormal() || value.abs() < COALSEAM_DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

pub fn design_lowpass(sample_rate_hz: f32, cutoff_hz: f32) -> BiquadCoeffs {
    let clamped = cutoff_hz.clamp(0.5, sample_rate_hz * 0.49);
    let omega = 2.0 * PI * clamped / sample_rate_hz;
    let sin_w = omega.sin();
    let cos_w = omega.cos();
    let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
    let inv_a0 = 1.0 / (1.0 + alpha);
    BiquadCoeffs {
        b0: (1.0 - cos_w) * 0.5 * inv_a0,
        b1: (1.0 - cos_w) * inv_a0,
        b2: (1.0 - cos_w) * 0.5 * inv_a0,
        a1: -2.0 * cos_w * inv_a0,
        a2: (1.0 - alpha) * inv_a0,
    }
}

pub fn design_highpass(sample_rate_hz: f32, cutoff_hz: f32) -> BiquadCoeffs {
    let clamped = cutoff_hz.clamp(0.5, sample_rate_hz * 0.49);
    let omega = 2.0 * PI * clamped / sample_rate_hz;
    let sin_w = omega.sin();
    let cos_w = omega.cos();
    let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
    let inv_a0 = 1.0 / (1.0 + alpha);
    BiquadCoeffs {
        b0: (1.0 + cos_w) * 0.5 * inv_a0,
        b1: -(1.0 + cos_w) * inv_a0,
        b2: (1.0 + cos_w) * 0.5 * inv_a0,
        a1: -2.0 * cos_w * inv_a0,
        a2: (1.0 - alpha) * inv_a0,
    }
}

#[inline]
pub fn process_biquad(input: f32, coeffs: BiquadCoeffs, state: &mut [f32; 2]) -> f32 {
    let output = coeffs.b0 * input + state[0];
    let next_0 = coeffs.b1 * input - coeffs.a1 * output + state[1];
    let next_1 = coeffs.b2 * input - coeffs.a2 * output;
    state[0] = flush_denormal(next_0);
    state[1] = flush_denormal(next_1);
    flush_denormal(output)
}

#[inline]
pub fn process_bandpass_cascade(
    input: f32,
    hp_coeffs: BiquadCoeffs,
    lp_coeffs: BiquadCoeffs,
    state: &mut [f32; 4],
) -> f32 {
    let mut hp_state = [state[0], state[1]];
    let mid = process_biquad(input, hp_coeffs, &mut hp_state);
    state[0] = hp_state[0];
    state[1] = hp_state[1];

    let mut lp_state = [state[2], state[3]];
    let out = process_biquad(mid, lp_coeffs, &mut lp_state);
    state[2] = lp_state[0];
    state[3] = lp_state[1];
    out
}

pub fn compute_goertzel_spectrum(
    samples: &[f32],
    sample_rate_hz: f32,
    min_hz: f32,
    max_hz: f32,
    ema_state: &mut [f32; COALSEAM_SPECTRUM_BINS],
) -> [f32; COALSEAM_SPECTRUM_BINS] {
    let mut bins_db = [-120.0_f32; COALSEAM_SPECTRUM_BINS];
    let count = samples.len();
    if count == 0 {
        return bins_db;
    }
    let inv_count = 1.0 / (count as f32);
    let safe_min = min_hz.max(1.0);
    let safe_max = max_hz.max(safe_min + 1.0).min(sample_rate_hz * 0.49);
    let log_ratio = (safe_max / safe_min).ln();
    let denom = (COALSEAM_SPECTRUM_BINS - 1) as f32;

    for bin_idx in 0..COALSEAM_SPECTRUM_BINS {
        let frac = (bin_idx as f32) / denom;
        let freq_hz = safe_min * (log_ratio * frac).exp();
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let coeff = 2.0 * omega.cos();
        let mut s1 = 0.0_f32;
        let mut s2 = 0.0_f32;
        for &raw in samples {
            let x = flush_denormal(raw);
            let s0 = x + coeff * s1 - s2;
            s2 = s1;
            s1 = flush_denormal(s0);
        }
        let power_raw = (s1 * s1 + s2 * s2 - coeff * s1 * s2) * inv_count * inv_count;
        let power = if power_raw.is_finite() && power_raw > COALSEAM_DENORMAL_FLOOR {
            power_raw
        } else {
            COALSEAM_DENORMAL_FLOOR
        };
        let smoothed = if ema_state[bin_idx] == 0.0 {
            power
        } else {
            flush_denormal(ema_state[bin_idx] * 0.5 + power * 0.5)
        };
        ema_state[bin_idx] = smoothed.max(COALSEAM_DENORMAL_FLOOR);
        let db = 10.0 * ema_state[bin_idx].log10();
        bins_db[bin_idx] = if db.is_finite() {
            db.clamp(-120.0, 20.0)
        } else {
            -120.0
        };
    }
    bins_db
}
