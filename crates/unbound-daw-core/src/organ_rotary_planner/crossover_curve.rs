use super::{PLANNER_CURVE_POINTS, TubeCrossoverCurves};

const MIN_DRIVE_DB: f32 = 0.0;
const MAX_DRIVE_DB: f32 = 24.0;
const MIN_CROSSOVER_HZ: f32 = 200.0;
const MAX_CROSSOVER_HZ: f32 = 4000.0;
const DEFAULT_CROSSOVER_HZ: f32 = 800.0;
const FREQ_MIN_HZ: f32 = 20.0;
const FREQ_MAX_HZ: f32 = 20_000.0;
const TUBE_BIAS_MAX: f32 = 0.15;
const TUBE_LINEAR_BYPASS: f32 = 0.01;
const MIN_MAGNITUDE_FLOOR: f32 = 1e-6;

fn sanitize_clamped(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}

fn tube_raw(x: f32, drive_lin: f32, bias: f32, bias_tanh: f32) -> f32 {
    ((drive_lin * x + bias).tanh() - bias_tanh) + TUBE_LINEAR_BYPASS * x
}

fn mag_to_db(mag: f32) -> f32 {
    20.0 * mag.max(MIN_MAGNITUDE_FLOOR).log10()
}

pub fn evaluate_tube_crossover_curves(
    tube_drive_db: f32,
    crossover_hz: f32,
) -> TubeCrossoverCurves {
    let drive_db = sanitize_clamped(tube_drive_db, MIN_DRIVE_DB, MAX_DRIVE_DB, 0.0);
    let fc_hz = sanitize_clamped(
        crossover_hz,
        MIN_CROSSOVER_HZ,
        MAX_CROSSOVER_HZ,
        DEFAULT_CROSSOVER_HZ,
    );

    let drive_lin = 10.0_f32.powf(drive_db / 20.0);
    let bias = TUBE_BIAS_MAX * (drive_db / MAX_DRIVE_DB);
    let bias_tanh = bias.tanh();
    let norm = tube_raw(1.0, drive_lin, bias, bias_tanh)
        .abs()
        .max(tube_raw(-1.0, drive_lin, bias, bias_tanh).abs())
        .max(MIN_MAGNITUDE_FLOOR);

    let denom = (PLANNER_CURVE_POINTS - 1) as f32;
    let transfer_in: [f32; PLANNER_CURVE_POINTS] =
        std::array::from_fn(|i| -1.0 + 2.0 * (i as f32) / denom);
    let transfer_out: [f32; PLANNER_CURVE_POINTS] = std::array::from_fn(|i| {
        let out = tube_raw(transfer_in[i], drive_lin, bias, bias_tanh) / norm;
        if out.is_finite() {
            out.clamp(-1.2, 1.2)
        } else {
            0.0
        }
    });

    let log_span = (FREQ_MAX_HZ / FREQ_MIN_HZ).ln();
    let mut freq_hz: [f32; PLANNER_CURVE_POINTS] =
        std::array::from_fn(|i| FREQ_MIN_HZ * (log_span * (i as f32) / denom).exp());

    let mut nearest_idx = 0_usize;
    let mut nearest_dist = f32::INFINITY;
    for (idx, &f) in freq_hz.iter().enumerate() {
        let dist = (f / fc_hz).ln().abs();
        if dist < nearest_dist {
            nearest_dist = dist;
            nearest_idx = idx;
        }
    }
    freq_hz[nearest_idx] = fc_hz;

    let mut horn_hp_db = [0.0_f32; PLANNER_CURVE_POINTS];
    let mut drum_lp_db = [0.0_f32; PLANNER_CURVE_POINTS];
    for i in 0..PLANNER_CURVE_POINTS {
        let ratio = freq_hz[i] / fc_hz;
        let ratio2 = ratio * ratio;
        let ratio4 = ratio2 * ratio2;
        let inv_sum = 1.0 / (1.0 + ratio4);
        let lp_mag = inv_sum;
        let hp_mag = ratio4 * inv_sum;
        drum_lp_db[i] = mag_to_db(lp_mag);
        horn_hp_db[i] = mag_to_db(hp_mag);
    }

    TubeCrossoverCurves {
        transfer_in,
        transfer_out,
        freq_hz,
        horn_hp_db,
        drum_lp_db,
    }
}
