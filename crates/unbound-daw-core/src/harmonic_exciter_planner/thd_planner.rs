use core::f64::consts::{SQRT_2, TAU};

use super::adaa_math::eval_topology;
use super::{HARMONIC_ORDER_COUNT, PlannerTopology, TRANSFER_CURVE_POINTS, ThdPredictionReport};

pub const THD_DFT_SAMPLE_COUNT: usize = 1024;

const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 48.0;
const MIN_BIAS_DC: f64 = -1.0;
const MAX_BIAS_DC: f64 = 1.0;
const MIN_INPUT_AMP: f64 = 0.0;
const MAX_INPUT_AMP: f64 = 2.0;
const FLOOR_DB: f64 = -140.0;
const FLOOR_MAG: f64 = 1.0e-7;
const FUNDAMENTAL_EPS: f64 = 1.0e-12;

fn sanitize_f32_range(value: f32, default: f64, lo: f64, hi: f64) -> f64 {
    if value.is_finite() {
        f64::from(value).clamp(lo, hi)
    } else {
        default
    }
}

#[must_use]
pub fn predict_thd_and_transfer(
    topology: PlannerTopology,
    drive_db: f32,
    bias_dc: f32,
    input_amp: f32,
) -> ThdPredictionReport {
    let clean_drive_db = sanitize_f32_range(drive_db, 0.0, MIN_DRIVE_DB, MAX_DRIVE_DB);
    let clean_bias = sanitize_f32_range(bias_dc, 0.0, MIN_BIAS_DC, MAX_BIAS_DC);
    let clean_amp = sanitize_f32_range(input_amp, 0.0, MIN_INPUT_AMP, MAX_INPUT_AMP);
    let drive_gain = 10.0_f64.powf(clean_drive_db / 20.0);

    let mut samples = [0.0_f64; THD_DFT_SAMPLE_COUNT];
    let n_f64 = THD_DFT_SAMPLE_COUNT as f64;
    let mut sum_y = 0.0_f64;
    for (idx, slot) in samples.iter_mut().enumerate() {
        let phase = TAU * (idx as f64) / n_f64;
        let x = clean_amp * phase.sin();
        let y = eval_topology(topology, x, drive_gain, clean_bias).f_x;
        *slot = y;
        sum_y += y;
    }

    let mean_y = sum_y / n_f64;
    let mut peak_ac = 0.0_f64;
    let mut sq_sum_ac = 0.0_f64;
    for &y in &samples {
        let ac = y - mean_y;
        let abs_ac = ac.abs();
        if abs_ac > peak_ac {
            peak_ac = abs_ac;
        }
        sq_sum_ac += ac * ac;
    }
    let rms_ac = (sq_sum_ac / n_f64).sqrt();
    let crest_factor_delta_db =
        if clean_amp > FUNDAMENTAL_EPS && rms_ac > FUNDAMENTAL_EPS && peak_ac > FUNDAMENTAL_EPS {
            let cf_in = 20.0 * SQRT_2.log10();
            let cf_out = 20.0 * (peak_ac / rms_ac).log10();
            (cf_out - cf_in) as f32
        } else {
            0.0
        };

    let mut magnitudes = [0.0_f64; HARMONIC_ORDER_COUNT];
    let scale = 2.0 / n_f64;
    for (order_idx, mag_slot) in magnitudes.iter_mut().enumerate() {
        let order = (order_idx + 1) as f64;
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        for (sample_idx, &y) in samples.iter().enumerate() {
            let angle = TAU * order * (sample_idx as f64) / n_f64;
            re += y * angle.cos();
            im += y * angle.sin();
        }
        *mag_slot = scale * re.hypot(im);
    }

    let fundamental = magnitudes[0];
    let mut harmonic_db = [FLOOR_DB as f32; HARMONIC_ORDER_COUNT];
    let mut even_sq = 0.0_f64;
    let mut odd_sq = 0.0_f64;

    if fundamental > FUNDAMENTAL_EPS {
        for (order_idx, &mag) in magnitudes.iter().enumerate() {
            let ratio = (mag / fundamental).max(FLOOR_MAG);
            let db = (20.0 * ratio.log10()).max(FLOOR_DB);
            harmonic_db[order_idx] = db as f32;
            let harmonic_order = order_idx + 1;
            if harmonic_order >= 2 {
                if harmonic_order % 2 == 0 {
                    even_sq += mag * mag;
                } else {
                    odd_sq += mag * mag;
                }
            }
        }
    }

    let (even_thd_pct, odd_thd_pct, total_thd_pct) = if fundamental > FUNDAMENTAL_EPS {
        let even = 100.0 * even_sq.sqrt() / fundamental;
        let odd = 100.0 * odd_sq.sqrt() / fundamental;
        let total = 100.0 * (even_sq + odd_sq).sqrt() / fundamental;
        (even as f32, odd as f32, total as f32)
    } else {
        (0.0, 0.0, 0.0)
    };

    let mut transfer_curve_y = [0.0_f32; TRANSFER_CURVE_POINTS];
    let curve_denom = (TRANSFER_CURVE_POINTS - 1) as f64;
    for (idx, slot) in transfer_curve_y.iter_mut().enumerate() {
        let x = -1.0 + 2.0 * ((idx as f64) / curve_denom);
        let y = eval_topology(topology, x, drive_gain, clean_bias).f_x;
        *slot = y as f32;
    }

    ThdPredictionReport {
        harmonic_db,
        even_thd_pct,
        odd_thd_pct,
        total_thd_pct,
        crest_factor_delta_db,
        transfer_curve_y,
    }
}
