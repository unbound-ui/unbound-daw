use core::f32::consts::TAU;

use crate::lpbf_keyhole_spatter_rt_dsp::processor::LPBF_DSP_NUM_BANDS;

pub(crate) const MIN_POWER_FLOOR: f32 = 1.0e-12;
pub(crate) const MIN_DB_FLOOR: f32 = -120.0;
pub(crate) const DENORMAL_FLOOR: f32 = 1.0e-20;

pub(crate) fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    if sample.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        sample.clamp(-1.0e6, 1.0e6)
    }
}

pub(crate) fn sanitize_positive(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

pub(crate) fn compute_goertzel_coeffs(
    sample_rate_hz: f32,
    band_center_hz: [f32; LPBF_DSP_NUM_BANDS],
) -> [f32; LPBF_DSP_NUM_BANDS] {
    let sr = sanitize_positive(sample_rate_hz, 48_000.0);
    let nyquist = sr * 0.495;
    let mut coeffs = [0.0_f32; LPBF_DSP_NUM_BANDS];
    let mut idx = 0;
    while idx < LPBF_DSP_NUM_BANDS {
        let freq = sanitize_positive(band_center_hz[idx], 1_000.0).min(nyquist);
        let omega = TAU * freq / sr;
        let coeff = 2.0 * omega.cos();
        coeffs[idx] = if coeff.is_finite() { coeff } else { 0.0 };
        idx += 1;
    }
    coeffs
}

pub(crate) fn step_goertzel(
    coeffs: &[f32; LPBF_DSP_NUM_BANDS],
    s_prev1: &mut [f32; LPBF_DSP_NUM_BANDS],
    s_prev2: &mut [f32; LPBF_DSP_NUM_BANDS],
    sample: f32,
) {
    let x = sanitize_sample(sample);
    let mut idx = 0;
    while idx < LPBF_DSP_NUM_BANDS {
        let p1 = s_prev1[idx];
        let p2 = s_prev2[idx];
        let s0 = x + coeffs[idx] * p1 - p2;
        let s0_clean = if s0.is_finite() {
            if s0.abs() < DENORMAL_FLOOR {
                0.0
            } else {
                s0.clamp(-1.0e12, 1.0e12)
            }
        } else {
            0.0
        };
        s_prev2[idx] = p1;
        s_prev1[idx] = s0_clean;
        idx += 1;
    }
}

pub(crate) fn finalize_band_energies(
    coeffs: &[f32; LPBF_DSP_NUM_BANDS],
    s_prev1: &[f32; LPBF_DSP_NUM_BANDS],
    s_prev2: &[f32; LPBF_DSP_NUM_BANDS],
    sample_count: usize,
) -> ([f32; LPBF_DSP_NUM_BANDS], f32, f32) {
    let n = (sample_count.max(1)) as f32;
    let norm = 4.0 / (n * n);
    let mut powers = [0.0_f32; LPBF_DSP_NUM_BANDS];
    let mut energies_db = [MIN_DB_FLOOR; LPBF_DSP_NUM_BANDS];
    let mut total_power = 0.0_f32;

    let mut idx = 0;
    while idx < LPBF_DSP_NUM_BANDS {
        let p1 = s_prev1[idx];
        let p2 = s_prev2[idx];
        let raw_power = (p1 * p1 + p2 * p2 - coeffs[idx] * p1 * p2) * norm;
        let power = if raw_power.is_finite() && raw_power > 0.0 {
            raw_power
        } else {
            0.0
        };
        powers[idx] = power;
        total_power += power;
        let db = 10.0 * power.max(MIN_POWER_FLOOR).log10();
        energies_db[idx] = if db.is_finite() {
            db.clamp(MIN_DB_FLOOR, 120.0)
        } else {
            MIN_DB_FLOOR
        };
        idx += 1;
    }

    let keyhole_ratio = if total_power.is_finite() && total_power > MIN_POWER_FLOOR {
        (powers[LPBF_DSP_NUM_BANDS - 1] / total_power).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let total_db = 10.0 * total_power.max(MIN_POWER_FLOOR).log10();
    let total_db_clean = if total_db.is_finite() {
        total_db.clamp(MIN_DB_FLOOR, 120.0)
    } else {
        MIN_DB_FLOOR
    };

    (energies_db, keyhole_ratio, total_db_clean)
}
