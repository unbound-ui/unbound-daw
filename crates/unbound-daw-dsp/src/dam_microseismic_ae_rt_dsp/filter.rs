use super::types::{
    DAM_MIN_LEVEL_DB, DAM_SEEPAGE_HIGH_HZ, DAM_SEEPAGE_LOW_HZ, DAM_SPECTRUM_BINS, flush_denormal,
    sanitize_sample,
};
use core::f32::consts::{FRAC_1_SQRT_2, TAU};

#[derive(Debug, Clone, Copy)]
pub(crate) struct BiquadCoeffs {
    pub(crate) b0: f32,
    pub(crate) b1: f32,
    pub(crate) b2: f32,
    pub(crate) a1: f32,
    pub(crate) a2: f32,
}

#[inline]
fn clamped_cutoff(sample_rate_hz: f32, target_hz: f32) -> f32 {
    let nyquist_guard = (sample_rate_hz * 0.45).max(1.0);
    let min_hz = (sample_rate_hz * 0.0005).clamp(0.5, nyquist_guard * 0.5);
    target_hz.clamp(min_hz, nyquist_guard)
}

pub(crate) fn butterworth_highpass(sample_rate_hz: f32, cutoff_hz: f32) -> BiquadCoeffs {
    let fc = clamped_cutoff(sample_rate_hz, cutoff_hz);
    let omega = TAU * fc / sample_rate_hz;
    let cos_w = omega.cos();
    let alpha = omega.sin() / (2.0 * FRAC_1_SQRT_2);
    let a0 = 1.0 + alpha;
    let inv_a0 = 1.0 / a0;
    let half_one_plus_cos = (1.0 + cos_w) * 0.5;
    BiquadCoeffs {
        b0: half_one_plus_cos * inv_a0,
        b1: -(1.0 + cos_w) * inv_a0,
        b2: half_one_plus_cos * inv_a0,
        a1: (-2.0 * cos_w) * inv_a0,
        a2: (1.0 - alpha) * inv_a0,
    }
}

pub(crate) fn butterworth_lowpass(sample_rate_hz: f32, cutoff_hz: f32) -> BiquadCoeffs {
    let fc = clamped_cutoff(sample_rate_hz, cutoff_hz);
    let omega = TAU * fc / sample_rate_hz;
    let cos_w = omega.cos();
    let alpha = omega.sin() / (2.0 * FRAC_1_SQRT_2);
    let a0 = 1.0 + alpha;
    let inv_a0 = 1.0 / a0;
    let half_one_minus_cos = (1.0 - cos_w) * 0.5;
    BiquadCoeffs {
        b0: half_one_minus_cos * inv_a0,
        b1: (1.0 - cos_w) * inv_a0,
        b2: half_one_minus_cos * inv_a0,
        a1: (-2.0 * cos_w) * inv_a0,
        a2: (1.0 - alpha) * inv_a0,
    }
}

#[inline]
pub(crate) fn process_biquad(coeffs: &BiquadCoeffs, state: &mut [f32; 2], input: f32) -> f32 {
    let output = flush_denormal(coeffs.b0 * input + state[0]);
    state[0] = flush_denormal(coeffs.b1 * input - coeffs.a1 * output + state[1]);
    state[1] = flush_denormal(coeffs.b2 * input - coeffs.a2 * output);
    output
}

#[inline]
pub(crate) fn process_seepage_bandpass(
    hp: &BiquadCoeffs,
    lp: &BiquadCoeffs,
    state: &mut [f32; 4],
    input: f32,
) -> f32 {
    let mid = flush_denormal(hp.b0 * input + state[0]);
    state[0] = flush_denormal(hp.b1 * input - hp.a1 * mid + state[1]);
    state[1] = flush_denormal(hp.b2 * input - hp.a2 * mid);

    let out = flush_denormal(lp.b0 * mid + state[2]);
    state[2] = flush_denormal(lp.b1 * mid - lp.a1 * out + state[3]);
    state[3] = flush_denormal(lp.b2 * mid - lp.a2 * out);
    out
}

pub(crate) fn compute_spectrum_bin_freqs(sample_rate_hz: f32) -> [f32; DAM_SPECTRUM_BINS] {
    let nyquist_guard = (sample_rate_hz * 0.45).max(2.0);
    let low_hz = DAM_SEEPAGE_LOW_HZ.min(nyquist_guard * 0.25).max(1.0);
    let high_hz = (DAM_SEEPAGE_HIGH_HZ * 1.5)
        .min(nyquist_guard)
        .max(low_hz * 1.5);
    let log_ratio = (high_hz / low_hz).ln();
    let denom = (DAM_SPECTRUM_BINS - 1) as f32;

    let mut freqs = [0.0_f32; DAM_SPECTRUM_BINS];
    for (idx, slot) in freqs.iter_mut().enumerate() {
        let frac = (idx as f32) / denom;
        *slot = low_hz * (log_ratio * frac).exp();
    }
    freqs
}

pub(crate) fn goertzel_bin_power(samples: &[f32], sample_rate_hz: f32, freq_hz: f32) -> f32 {
    let count = samples.len();
    if count == 0 {
        return 0.0;
    }
    let omega = TAU * freq_hz / sample_rate_hz;
    let coeff = 2.0 * omega.cos();
    let mut s1 = 0.0_f32;
    let mut s2 = 0.0_f32;
    for &raw in samples {
        let (x, _) = sanitize_sample(raw);
        let s0 = flush_denormal(x + coeff * s1 - s2);
        s2 = s1;
        s1 = s0;
    }
    let n = count as f32;
    let raw_power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    flush_denormal(raw_power.max(0.0) / (n * n))
}

#[inline]
pub(crate) fn power_to_db(power: f32) -> f32 {
    let safe_power = if power.is_finite() && power > 1.0e-12 {
        power
    } else {
        1.0e-12
    };
    (10.0 * safe_power.log10()).clamp(DAM_MIN_LEVEL_DB, 20.0)
}
