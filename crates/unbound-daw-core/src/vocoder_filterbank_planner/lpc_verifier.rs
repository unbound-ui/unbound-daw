use std::f64::consts::TAU;

use super::{LpcStabilityReport, PLANNER_ENVELOPE_BINS, PLANNER_MAX_LPC_ORDER};

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const REFLECTION_CLAMP: f64 = 0.995;
const MIN_R0: f64 = 1.0e-12;
const MIN_ERR: f64 = 1.0e-15;
const FORMANT_GRID_BINS: usize = 512;
const FORMANT_MIN_HZ: f64 = 80.0;
const FORMANT_MAX_HZ: f64 = 6_000.0;
const ENVELOPE_MIN_DB: f64 = -60.0;
const ENVELOPE_MAX_DB: f64 = 60.0;

fn finite_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() { value } else { fallback }
}

fn eval_all_pole_mag_db(a_coeffs: &[f64], order: usize, omega: f64) -> f64 {
    let mut re = 1.0_f64;
    let mut im = 0.0_f64;
    for (j, &coeff) in a_coeffs.iter().enumerate().take(order + 1).skip(1) {
        let angle = omega * (j as f64);
        re += coeff * angle.cos();
        im -= coeff * angle.sin();
    }
    let mag = re.hypot(im).max(1.0e-9);
    20.0 * (1.0 / mag).log10()
}

pub fn estimate_formant_peaks(
    a_coeffs: &[f64; PLANNER_MAX_LPC_ORDER + 1],
    order: usize,
    sample_rate_hz: f64,
) -> [f32; 4] {
    if order == 0 {
        return [0.0; 4];
    }
    let sr = finite_or(sample_rate_hz, DEFAULT_SAMPLE_RATE_HZ)
        .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let f_hi = FORMANT_MAX_HZ.min(0.45 * sr);
    if f_hi <= FORMANT_MIN_HZ {
        return [0.0; 4];
    }

    let eff_order = order.min(PLANNER_MAX_LPC_ORDER);
    let df = (f_hi - FORMANT_MIN_HZ) / ((FORMANT_GRID_BINS - 1) as f64);
    let mut spectrum = [0.0_f64; FORMANT_GRID_BINS];
    for (i, slot) in spectrum.iter_mut().enumerate() {
        let freq = FORMANT_MIN_HZ + (i as f64) * df;
        let omega = TAU * freq / sr;
        *slot = eval_all_pole_mag_db(a_coeffs, eff_order, omega);
    }

    let mut candidates: Vec<(f64, f64)> = Vec::new();
    for i in 1..(FORMANT_GRID_BINS - 1) {
        let y0 = spectrum[i - 1];
        let y1 = spectrum[i];
        let y2 = spectrum[i + 1];
        if y1 > y0 && y1 >= y2 {
            let denom = y0 - 2.0 * y1 + y2;
            let delta = if denom.abs() > 1.0e-12 {
                (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            let freq_peak = FORMANT_MIN_HZ + ((i as f64) + delta) * df;
            let height_peak = y1 - 0.25 * (y0 - y2) * delta;
            if freq_peak.is_finite() && height_peak.is_finite() {
                candidates.push((freq_peak, height_peak));
            }
        }
    }

    candidates.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.total_cmp(&b.0)));
    candidates.truncate(4);
    candidates.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut peaks = [0.0_f32; 4];
    for (slot, &(freq_hz, _)) in peaks.iter_mut().zip(candidates.iter()) {
        *slot = freq_hz as f32;
    }
    peaks
}

fn flat_passthrough_report(order: usize) -> LpcStabilityReport {
    let mut a_coeffs = [0.0_f64; PLANNER_MAX_LPC_ORDER + 1];
    a_coeffs[0] = 1.0;
    LpcStabilityReport {
        order,
        a_coeffs,
        reflection_k: [0.0; PLANNER_MAX_LPC_ORDER],
        prediction_gain: 1.0,
        max_abs_reflection: 0.0,
        is_strictly_stable: true,
        formant_peaks_hz: [0.0; 4],
        spectral_envelope_db: [0.0; PLANNER_ENVELOPE_BINS],
    }
}

pub fn solve_levinson_durbin_lpc(
    autocorr: &[f64],
    order: usize,
    sample_rate_hz: f64,
) -> LpcStabilityReport {
    let sr = finite_or(sample_rate_hz, DEFAULT_SAMPLE_RATE_HZ)
        .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    let eff_order = order
        .min(PLANNER_MAX_LPC_ORDER)
        .min(autocorr.len().saturating_sub(1));

    if eff_order == 0 || autocorr.is_empty() || !autocorr[0].is_finite() || autocorr[0] <= MIN_R0 {
        return flat_passthrough_report(eff_order);
    }

    let r0 = autocorr[0];
    let mut a_coeffs = [0.0_f64; PLANNER_MAX_LPC_ORDER + 1];
    let mut a_prev = [0.0_f64; PLANNER_MAX_LPC_ORDER + 1];
    let mut reflection_k = [0.0_f64; PLANNER_MAX_LPC_ORDER];
    a_coeffs[0] = 1.0;
    let mut err = r0;
    let mut max_abs_reflection = 0.0_f64;

    for m in 1..=eff_order {
        let mut acc = finite_or(autocorr[m], 0.0);
        for j in 1..m {
            acc += a_coeffs[j] * finite_or(autocorr[m - j], 0.0);
        }
        let k_m = if err.is_finite() && err > MIN_ERR {
            let raw = -acc / err;
            if raw.is_finite() {
                raw.clamp(-REFLECTION_CLAMP, REFLECTION_CLAMP)
            } else {
                0.0
            }
        } else {
            0.0
        };

        reflection_k[m - 1] = k_m;
        max_abs_reflection = max_abs_reflection.max(k_m.abs());

        a_prev[1..m].copy_from_slice(&a_coeffs[1..m]);
        a_coeffs[m] = k_m;
        for j in 1..m {
            a_coeffs[j] = a_prev[j] + k_m * a_prev[m - j];
        }
        err *= 1.0 - k_m * k_m;
    }

    if !a_coeffs.iter().all(|v| v.is_finite()) {
        return flat_passthrough_report(eff_order);
    }

    let prediction_gain = if err.is_finite() && err > MIN_ERR {
        let gain = r0 / err;
        if gain.is_finite() { gain.max(1.0) } else { 1.0 }
    } else {
        1.0
    };

    let mut spectral_envelope_db = [0.0_f32; PLANNER_ENVELOPE_BINS];
    let max_env_hz = 0.45 * sr;
    let denom = (PLANNER_ENVELOPE_BINS - 1) as f64;
    for (i, slot) in spectral_envelope_db.iter_mut().enumerate() {
        let freq = max_env_hz * (i as f64) / denom;
        let omega = TAU * freq / sr;
        let db = eval_all_pole_mag_db(&a_coeffs, eff_order, omega)
            .clamp(ENVELOPE_MIN_DB, ENVELOPE_MAX_DB);
        *slot = db as f32;
    }

    let formant_peaks_hz = estimate_formant_peaks(&a_coeffs, eff_order, sr);
    let is_strictly_stable =
        max_abs_reflection.is_finite() && max_abs_reflection <= REFLECTION_CLAMP;

    LpcStabilityReport {
        order: eff_order,
        a_coeffs,
        reflection_k,
        prediction_gain,
        max_abs_reflection,
        is_strictly_stable,
        formant_peaks_hz,
        spectral_envelope_db,
    }
}
