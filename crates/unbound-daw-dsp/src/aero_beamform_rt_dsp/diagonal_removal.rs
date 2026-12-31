use super::config::{AERO_DENORMAL_FLOOR, REF_PRESSURE_PA};
use super::convected_beamformer::sanitize_weight;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DiagonalRemovalStats {
    pub full_power: f32,
    pub self_noise_power: f32,
    pub diagonal_removed_power: f32,
    pub effective_power: f32,
    pub oaspl_db: f32,
}

pub fn pressure_rms_to_spl_db(rms_pa: f32) -> f32 {
    if !rms_pa.is_finite() || rms_pa <= AERO_DENORMAL_FLOOR {
        return 0.0;
    }
    let ratio = f64::from(rms_pa) / f64::from(REF_PRESSURE_PA);
    if ratio <= 0.0 || !ratio.is_finite() {
        return 0.0;
    }
    let spl = 20.0 * ratio.log10();
    if spl.is_finite() { spl as f32 } else { 0.0 }
}

pub fn compute_diagonal_removal_stats(
    full_energy: f64,
    diag_energy: f64,
    sample_count: usize,
    weights: &[f32],
    enable_diagonal_removal: bool,
) -> DiagonalRemovalStats {
    if sample_count == 0 {
        return DiagonalRemovalStats::default();
    }
    let inv_n = 1.0 / (sample_count as f64);
    let full_power_f64 = (full_energy * inv_n).max(0.0);
    let self_noise_f64 = (diag_energy * inv_n).max(0.0);

    let mut weight_sum = 0.0_f64;
    let mut weight_sq_sum = 0.0_f64;
    for &w_raw in weights {
        let w = f64::from(sanitize_weight(w_raw));
        weight_sum += w;
        weight_sq_sum += w * w;
    }
    let weight_sum_sq = weight_sum * weight_sum;
    let off_diag_weight = weight_sum_sq - weight_sq_sum;
    let raw_dr = (full_power_f64 - self_noise_f64).max(0.0);
    let dr_power_f64 = if off_diag_weight > 1.0e-12 && weight_sum_sq > 1.0e-12 {
        raw_dr * (weight_sum_sq / off_diag_weight)
    } else {
        raw_dr
    };

    let effective_power_f64 = if enable_diagonal_removal {
        dr_power_f64
    } else {
        full_power_f64
    };
    let effective_rms = effective_power_f64.sqrt() as f32;
    let oaspl_db = pressure_rms_to_spl_db(effective_rms);

    DiagonalRemovalStats {
        full_power: full_power_f64 as f32,
        self_noise_power: self_noise_f64 as f32,
        diagonal_removed_power: dr_power_f64 as f32,
        effective_power: effective_power_f64 as f32,
        oaspl_db,
    }
}

pub fn compute_tonal_prominence_db(samples: &[f32]) -> f32 {
    let len = samples.len();
    if len < 4 {
        return 0.0;
    }
    let mut mean = 0.0_f64;
    for &s in samples {
        mean += f64::from(s);
    }
    mean /= len as f64;

    let mut r0 = 0.0_f64;
    let mut r1 = 0.0_f64;
    let mut r2 = 0.0_f64;
    let mut prev1 = 0.0_f64;
    let mut prev2 = 0.0_f64;
    for (idx, &s) in samples.iter().enumerate() {
        let x = f64::from(s) - mean;
        r0 += x * x;
        if idx >= 1 {
            r1 += x * prev1;
        }
        if idx >= 2 {
            r2 += x * prev2;
        }
        prev2 = prev1;
        prev1 = x;
    }
    let floor = f64::from(AERO_DENORMAL_FLOOR) * f64::from(AERO_DENORMAL_FLOOR);
    if r0 <= floor || !r0.is_finite() {
        return 0.0;
    }

    let k1 = (r1 / r0).clamp(-0.999_999, 0.999_999);
    let e1 = (r0 * (1.0 - k1 * k1)).max(r0 * 1.0e-12);
    let k2 = ((r2 - k1 * r1) / e1).clamp(-0.999_999, 0.999_999);
    let e2 = (e1 * (1.0 - k2 * k2)).max(r0 * 1.0e-12);
    let gain_db = 10.0 * (r0 / e2).log10();
    if gain_db.is_finite() && gain_db > 0.0 {
        gain_db as f32
    } else {
        0.0
    }
}
