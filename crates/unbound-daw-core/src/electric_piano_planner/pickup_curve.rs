use std::f64::consts::PI;

use super::{
    EPNO_HARMONIC_COUNT, EPNO_PICKUP_CURVE_POINTS, EPNO_VELOCITY_CURVE_POINTS,
    PickupTransferProfile,
};

const MIN_Y: f32 = -4.0;
const MAX_Y: f32 = 4.0;
const MIN_HORIZONTAL_OFFSET: f32 = -1.0;
const MAX_HORIZONTAL_OFFSET: f32 = 1.0;
const MIN_VERTICAL_DISTANCE: f32 = 0.1;
const MAX_VERTICAL_DISTANCE: f32 = 1.0;
const DEFAULT_VERTICAL_DISTANCE: f32 = 0.35;
const DFT_SAMPLE_COUNT: usize = 128;
const DFT_EXCITATION_AMPLITUDE: f64 = 0.85;
const EPSILON: f64 = 1e-12;

fn sanitize_y(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(MIN_Y, MAX_Y)
    } else {
        0.0
    }
}

fn sanitize_horizontal_offset(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(MIN_HORIZONTAL_OFFSET, MAX_HORIZONTAL_OFFSET)
    } else {
        0.0
    }
}

fn sanitize_vertical_distance(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(MIN_VERTICAL_DISTANCE, MAX_VERTICAL_DISTANCE)
    } else {
        DEFAULT_VERTICAL_DISTANCE
    }
}

fn sanitize_velocity_curve(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

pub fn evaluate_pickup_dipole(y: f32, horizontal_offset: f32, vertical_distance: f32) -> f32 {
    let y_clean = sanitize_y(y);
    if y_clean == 0.0 {
        return 0.0;
    }
    let x0 = f64::from(sanitize_horizontal_offset(horizontal_offset));
    let d = f64::from(sanitize_vertical_distance(vertical_distance));
    let y64 = f64::from(y_clean);
    let d2 = d * d;
    let num = y64 + x0;
    let term1 = num / (num * num + d2).powf(1.5);
    let term0 = x0 / (x0 * x0 + d2).powf(1.5);
    let out = (term1 - term0) as f32;
    if out.is_finite() { out } else { 0.0 }
}

pub fn evaluate_pickup_transfer(
    horizontal_offset: f32,
    vertical_distance: f32,
) -> PickupTransferProfile {
    let x0_clean = sanitize_horizontal_offset(horizontal_offset);
    let d_clean = sanitize_vertical_distance(vertical_distance);

    let mut curve_64 = [0.0_f32; EPNO_PICKUP_CURVE_POINTS];
    let mut max_abs = 0.0_f32;
    let curve_denom = (EPNO_PICKUP_CURVE_POINTS - 1) as f32;
    for (i, slot) in curve_64.iter_mut().enumerate() {
        let y = -1.0 + 2.0 * (i as f32) / curve_denom;
        let v = evaluate_pickup_dipole(y, x0_clean, d_clean);
        *slot = v;
        let abs_v = v.abs();
        if abs_v > max_abs {
            max_abs = abs_v;
        }
    }
    if max_abs > 1e-12 {
        for slot in &mut curve_64 {
            let normalized = (*slot / max_abs).clamp(-1.0, 1.0);
            *slot = if normalized.is_finite() {
                normalized
            } else {
                0.0
            };
        }
    } else {
        curve_64 = [0.0_f32; EPNO_PICKUP_CURVE_POINTS];
    }

    let n_f64 = DFT_SAMPLE_COUNT as f64;
    let mut samples = [0.0_f64; DFT_SAMPLE_COUNT];
    let mut sum = 0.0_f64;
    for (n, slot) in samples.iter_mut().enumerate() {
        let phase = 2.0 * PI * (n as f64) / n_f64;
        let y = (DFT_EXCITATION_AMPLITUDE * phase.sin()) as f32;
        let v = f64::from(evaluate_pickup_dipole(y, x0_clean, d_clean));
        *slot = v;
        sum += v;
    }
    let mean = sum / n_f64;

    let mut mags = [0.0_f64; EPNO_HARMONIC_COUNT];
    let mut peak_mag = 0.0_f64;
    for (idx, mag_slot) in mags.iter_mut().enumerate() {
        let k = (idx + 1) as f64;
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        for (n, sample) in samples.iter().enumerate() {
            let centered = *sample - mean;
            let angle = 2.0 * PI * k * (n as f64) / n_f64;
            re += centered * angle.cos();
            im += centered * angle.sin();
        }
        let mag = (re * re + im * im).sqrt() * (2.0 / n_f64);
        let safe_mag = if mag.is_finite() { mag } else { 0.0 };
        *mag_slot = safe_mag;
        if safe_mag > peak_mag {
            peak_mag = safe_mag;
        }
    }

    let mut harmonic_amplitudes_8 = [0.0_f32; EPNO_HARMONIC_COUNT];
    if peak_mag > EPSILON {
        for (dst, src) in harmonic_amplitudes_8.iter_mut().zip(mags.iter()) {
            let normalized = (*src / peak_mag).clamp(0.0, 1.0);
            *dst = if normalized.is_finite() {
                normalized as f32
            } else {
                0.0
            };
        }
    }

    let even_sum = mags[1] + mags[3] + mags[5] + mags[7];
    let odd_sum = mags[0] + mags[2] + mags[4] + mags[6];
    let even_odd_raw = even_sum / (odd_sum + EPSILON);
    let even_odd_ratio = if even_odd_raw.is_finite() {
        even_odd_raw.max(0.0) as f32
    } else {
        0.0
    };

    let h1 = mags[0];
    let mut upper_sq = 0.0_f64;
    for mag in mags.iter().skip(1) {
        upper_sq += mag * mag;
    }
    let thd = upper_sq.sqrt() / (h1 + EPSILON);
    let bark_raw = (1.0 - 1.0 / (1.0 + thd)).clamp(0.0, 1.0);
    let bark_index = if bark_raw.is_finite() {
        bark_raw as f32
    } else {
        0.0
    };

    PickupTransferProfile {
        curve_64,
        harmonic_amplitudes_8,
        even_odd_ratio,
        bark_index,
    }
}

pub fn evaluate_velocity_curve_32(curve: f32) -> [f32; EPNO_VELOCITY_CURVE_POINTS] {
    let curve_clean = f64::from(sanitize_velocity_curve(curve));
    let exponent = 2.0_f64.powf(-curve_clean * 1.5);
    let mut out = [0.0_f32; EPNO_VELOCITY_CURVE_POINTS];
    let last_idx = EPNO_VELOCITY_CURVE_POINTS - 1;
    let denom = last_idx as f64;
    out[0] = 0.0;
    out[last_idx] = 1.0;
    for (i, slot) in out.iter_mut().enumerate().take(last_idx).skip(1) {
        let t = (i as f64) / denom;
        let v = t.powf(exponent);
        *slot = if v.is_finite() {
            v.clamp(0.0, 1.0) as f32
        } else {
            t as f32
        };
    }
    out
}
