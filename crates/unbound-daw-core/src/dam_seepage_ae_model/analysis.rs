use super::types::{CrackModeKind, DamAcousticSensor, DamSeepageModelError};

const PIPING_TURBULENCE_THRESHOLD: f64 = 0.70;
const TENSILE_MAX_RA_MS_PER_V: f64 = 120.0;
const TENSILE_MIN_AF_KHZ: f64 = 150.0;
const SHEAR_MIN_RA_MS_PER_V: f64 = 250.0;
const SHEAR_MAX_AF_KHZ: f64 = 100.0;

const SEEPAGE_DB_MIN: f64 = -120.0;
const SEEPAGE_DB_MAX: f64 = 160.0;
const SEEPAGE_DB_REF: f64 = 30.0;
const SEEPAGE_FLOW_BASE_COEFF: f64 = 0.045;
const SEEPAGE_GRADIENT_MAX: f64 = 10.0;

pub fn classify_dam_crack_mode(ra_ms_per_v: f64, af_khz: f64, piping_risk: f64) -> CrackModeKind {
    if !ra_ms_per_v.is_finite() || !af_khz.is_finite() || !piping_risk.is_finite() {
        return CrackModeKind::MixedTransition;
    }
    if piping_risk >= PIPING_TURBULENCE_THRESHOLD {
        return CrackModeKind::SeepagePipingTurbulence;
    }
    if ra_ms_per_v <= TENSILE_MAX_RA_MS_PER_V && af_khz >= TENSILE_MIN_AF_KHZ {
        return CrackModeKind::TensileModeI;
    }
    if ra_ms_per_v >= SHEAR_MIN_RA_MS_PER_V && af_khz <= SHEAR_MAX_AF_KHZ {
        return CrackModeKind::ShearModeII;
    }
    CrackModeKind::MixedTransition
}

pub fn estimate_seepage_flow_l_s(
    seepage_band_db: f64,
    hydraulic_gradient: f64,
) -> Result<f64, DamSeepageModelError> {
    if !seepage_band_db.is_finite()
        || !(SEEPAGE_DB_MIN..=SEEPAGE_DB_MAX).contains(&seepage_band_db)
        || !hydraulic_gradient.is_finite()
        || hydraulic_gradient < 0.0
        || hydraulic_gradient > SEEPAGE_GRADIENT_MAX
    {
        return Err(DamSeepageModelError::InvalidPhysicalParameter);
    }
    if hydraulic_gradient == 0.0 {
        return Ok(0.0);
    }
    let acoustic_gain = 10.0_f64.powf((seepage_band_db - SEEPAGE_DB_REF) / 20.0);
    let flow = SEEPAGE_FLOW_BASE_COEFF * acoustic_gain * hydraulic_gradient.powf(1.25);
    if !flow.is_finite() || flow < 0.0 {
        return Err(DamSeepageModelError::InvalidPhysicalParameter);
    }
    Ok(flow)
}

pub fn estimate_gutenberg_richter_b_value(
    amplitudes_db: &[f64],
) -> Result<f64, DamSeepageModelError> {
    if amplitudes_db.is_empty() {
        return Err(DamSeepageModelError::InvalidPhysicalParameter);
    }
    let mut sum = 0.0_f64;
    let mut min_amp = f64::INFINITY;
    for &amp in amplitudes_db {
        if !amp.is_finite() || amp <= 0.0 {
            return Err(DamSeepageModelError::InvalidPhysicalParameter);
        }
        sum += amp;
        if amp < min_amp {
            min_amp = amp;
        }
    }
    let mean_amp = sum / (amplitudes_db.len() as f64);
    let delta_db = (mean_amp - min_amp).max(1.0);
    let b_value = (20.0 * std::f64::consts::LOG10_E) / delta_db;
    if !b_value.is_finite() || b_value <= 0.0 {
        return Err(DamSeepageModelError::InvalidPhysicalParameter);
    }
    Ok(b_value)
}

pub fn localize_microseismic_tdoa_3d(
    sensors: &[&DamAcousticSensor],
    arrival_times_s: &[f64],
    p_wave_velocity_mps: f64,
) -> Result<([f64; 3], f64), DamSeepageModelError> {
    if sensors.len() < 4
        || sensors.len() != arrival_times_s.len()
        || !p_wave_velocity_mps.is_finite()
        || p_wave_velocity_mps <= 0.0
    {
        return Err(DamSeepageModelError::InvalidPhysicalParameter);
    }

    let mut cx = 0.0_f64;
    let mut cy = 0.0_f64;
    let mut cz = 0.0_f64;
    for (&s, &t) in sensors.iter().zip(arrival_times_s.iter()) {
        if !s.east_m.is_finite()
            || !s.north_m.is_finite()
            || !s.elevation_m.is_finite()
            || !t.is_finite()
        {
            return Err(DamSeepageModelError::InvalidPhysicalParameter);
        }
        cx += s.east_m;
        cy += s.north_m;
        cz += s.elevation_m;
    }

    let n = sensors.len() as f64;
    let mut pos = [cx / n, cy / n, cz / n];
    let mut t0 = arrival_times_s
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min)
        - 0.005;
    let mut lambda = 1e-2_f64;

    for _ in 0..48 {
        let mut ata = [[0.0_f64; 4]; 4];
        let mut atb = [0.0_f64; 4];

        for (&s, &t_obs) in sensors.iter().zip(arrival_times_s.iter()) {
            let dx = pos[0] - s.east_m;
            let dy = pos[1] - s.north_m;
            let dz = pos[2] - s.elevation_m;
            let dist = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-6);
            let t_pred = t0 + dist / p_wave_velocity_mps;
            let res = t_obs - t_pred;

            let j = [
                dx / (dist * p_wave_velocity_mps),
                dy / (dist * p_wave_velocity_mps),
                dz / (dist * p_wave_velocity_mps),
                1.0,
            ];

            for r in 0..4 {
                atb[r] += j[r] * res;
                for c in 0..4 {
                    ata[r][c] += j[r] * j[c];
                }
            }
        }

        for (idx, row) in ata.iter_mut().enumerate() {
            row[idx] += lambda;
        }

        let Some(delta) = solve_4x4(ata, atb) else {
            lambda *= 10.0;
            continue;
        };

        let cand_pos = [pos[0] + delta[0], pos[1] + delta[1], pos[2] + delta[2]];
        let cand_t0 = t0 + delta[3];

        let cur_err = rms_time_residual(sensors, arrival_times_s, pos, t0, p_wave_velocity_mps);
        let new_err = rms_time_residual(
            sensors,
            arrival_times_s,
            cand_pos,
            cand_t0,
            p_wave_velocity_mps,
        );

        if new_err <= cur_err {
            pos = cand_pos;
            t0 = cand_t0;
            lambda = (lambda * 0.5).max(1e-9);
            let step = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
            if step < 1e-6 && delta[3].abs() < 1e-9 {
                break;
            }
        } else {
            lambda = (lambda * 5.0).min(1e6);
        }
    }

    let rms = rms_time_residual(sensors, arrival_times_s, pos, t0, p_wave_velocity_mps);
    if !pos[0].is_finite() || !pos[1].is_finite() || !pos[2].is_finite() || !rms.is_finite() {
        return Err(DamSeepageModelError::InvalidPhysicalParameter);
    }
    Ok((pos, rms))
}

fn rms_time_residual(
    sensors: &[&DamAcousticSensor],
    arrival_times_s: &[f64],
    pos: [f64; 3],
    t0: f64,
    p_wave_velocity_mps: f64,
) -> f64 {
    let mut sq_sum = 0.0_f64;
    for (&s, &t_obs) in sensors.iter().zip(arrival_times_s.iter()) {
        let dx = pos[0] - s.east_m;
        let dy = pos[1] - s.north_m;
        let dz = pos[2] - s.elevation_m;
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        let diff = t_obs - (t0 + dist / p_wave_velocity_mps);
        sq_sum += diff * diff;
    }
    (sq_sum / (sensors.len() as f64)).sqrt()
}

fn solve_4x4(mut a: [[f64; 4]; 4], mut b: [f64; 4]) -> Option<[f64; 4]> {
    for col in 0..4 {
        let mut pivot_row = col;
        let mut max_val = a[col][col].abs();
        for (row, a_row) in a.iter().enumerate().skip(col + 1) {
            let val = a_row[col].abs();
            if val > max_val {
                max_val = val;
                pivot_row = row;
            }
        }
        if max_val < 1e-18 || !max_val.is_finite() {
            return None;
        }
        if pivot_row != col {
            a.swap(col, pivot_row);
            b.swap(col, pivot_row);
        }
        let pivot = a[col][col];
        for row in (col + 1)..4 {
            let factor = a[row][col] / pivot;
            a[row][col] = 0.0;
            for k in (col + 1)..4 {
                a[row][k] -= factor * a[col][k];
            }
            b[row] -= factor * b[col];
        }
    }

    let mut x = [0.0_f64; 4];
    for i in (0..4).rev() {
        let mut sum = b[i];
        for k in (i + 1)..4 {
            sum -= a[i][k] * x[k];
        }
        let val = sum / a[i][i];
        if !val.is_finite() {
            return None;
        }
        x[i] = val;
    }
    Some(x)
}
