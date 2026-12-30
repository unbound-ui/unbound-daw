use std::f64::consts::PI;

use super::types::{
    MAX_SUB_ELEMENTS, POLAR_ANGLE_BINS, PolarBinResponse, PolaritySign, SubArrayPlannerError,
    SubElementNode,
};

const MIN_POWER_FLOOR: f64 = 1e-12;
const MIN_MAG_FLOOR: f64 = 1e-6;
const MIN_REL_DB: f64 = -120.0;

pub fn validate_element_slice(elements: &[SubElementNode]) -> Result<(), SubArrayPlannerError> {
    if elements.is_empty() || elements.len() > MAX_SUB_ELEMENTS {
        return Err(SubArrayPlannerError::InvalidElementCount(elements.len()));
    }
    for el in elements {
        if !el.pos_x_m.is_finite() {
            return Err(SubArrayPlannerError::NonFiniteParameter("pos_x_m"));
        }
        if !el.pos_y_m.is_finite() {
            return Err(SubArrayPlannerError::NonFiniteParameter("pos_y_m"));
        }
        if !el.delay_ms.is_finite() {
            return Err(SubArrayPlannerError::NonFiniteParameter("delay_ms"));
        }
        if !el.gain_db.is_finite() {
            return Err(SubArrayPlannerError::NonFiniteParameter("gain_db"));
        }
    }
    Ok(())
}

pub fn evaluate_polar_response(
    elements: &[SubElementNode],
    freq_hz: f64,
    speed_of_sound_mps: f64,
) -> Result<Vec<PolarBinResponse>, SubArrayPlannerError> {
    validate_element_slice(elements)?;
    if !freq_hz.is_finite() {
        return Err(SubArrayPlannerError::NonFiniteParameter("freq_hz"));
    }
    if !(25.0..=160.0).contains(&freq_hz) {
        return Err(SubArrayPlannerError::InvalidCenterFrequency(freq_hz));
    }
    if !speed_of_sound_mps.is_finite() || speed_of_sound_mps <= 0.0 {
        return Err(SubArrayPlannerError::NonFiniteParameter(
            "speed_of_sound_mps",
        ));
    }

    let omega = 2.0 * PI * freq_hz;
    let wave_number = omega / speed_of_sound_mps;
    let step_deg = 360.0 / (POLAR_ANGLE_BINS as f64);

    let mut raw_bins = Vec::with_capacity(POLAR_ANGLE_BINS);
    let mut max_mag = 0.0_f64;

    for idx in 0..POLAR_ANGLE_BINS {
        let azimuth_deg = (idx as f64) * step_deg;
        let theta = azimuth_deg.to_radians();
        let ux = theta.sin();
        let uy = theta.cos();

        let mut re = 0.0_f64;
        let mut im = 0.0_f64;

        for el in elements {
            let sign = match el.polarity {
                PolaritySign::Normal => 1.0_f64,
                PolaritySign::Inverted => -1.0_f64,
            };
            let amp = 10.0_f64.powf(el.gain_db / 20.0) * sign;
            let path_m = el.pos_x_m * ux + el.pos_y_m * uy;
            let phase = wave_number * path_m - omega * (el.delay_ms / 1000.0);
            re += amp * phase.cos();
            im += amp * phase.sin();
        }

        let mag = re.hypot(im);
        if mag > max_mag {
            max_mag = mag;
        }
        let phase_rad = im.atan2(re);
        raw_bins.push((azimuth_deg, mag, phase_rad));
    }

    let norm = if max_mag > MIN_MAG_FLOOR {
        max_mag
    } else {
        1.0
    };

    let mut polar_bins = Vec::with_capacity(POLAR_ANGLE_BINS);
    for (azimuth_deg, mag, phase_rad) in raw_bins {
        let spl_rel_db = if max_mag <= MIN_MAG_FLOOR {
            MIN_REL_DB
        } else {
            let ratio = (mag / norm).max(MIN_MAG_FLOOR);
            (20.0 * ratio.log10()).max(MIN_REL_DB)
        };
        polar_bins.push(PolarBinResponse {
            azimuth_deg,
            spl_rel_db,
            phase_rad,
        });
    }

    Ok(polar_bins)
}

pub fn compute_front_to_back_ratio_db(polar_bins: &[PolarBinResponse]) -> f64 {
    if polar_bins.is_empty() {
        return 0.0;
    }

    let mut front_power_sum = 0.0_f64;
    let mut front_count = 0usize;
    let mut rear_power_sum = 0.0_f64;
    let mut rear_count = 0usize;

    for bin in polar_bins {
        if !bin.azimuth_deg.is_finite() || !bin.spl_rel_db.is_finite() {
            continue;
        }
        let az = bin.azimuth_deg.rem_euclid(360.0);
        let power = 10.0_f64.powf(bin.spl_rel_db / 10.0);
        if az <= 30.0 || az >= 330.0 {
            front_power_sum += power;
            front_count += 1;
        } else if (150.0..=210.0).contains(&az) {
            rear_power_sum += power;
            rear_count += 1;
        }
    }

    if front_count == 0 || rear_count == 0 {
        return 0.0;
    }

    let front_avg = (front_power_sum / (front_count as f64)).max(MIN_POWER_FLOOR);
    let rear_avg = (rear_power_sum / (rear_count as f64)).max(MIN_POWER_FLOOR);
    10.0 * (front_avg / rear_avg).log10()
}

pub fn compute_stage_bleed_avg_db(polar_bins: &[PolarBinResponse]) -> f64 {
    if polar_bins.is_empty() {
        return MIN_REL_DB;
    }

    let mut sum_db = 0.0_f64;
    let mut count = 0usize;
    for bin in polar_bins {
        if !bin.azimuth_deg.is_finite() || !bin.spl_rel_db.is_finite() {
            continue;
        }
        let az = bin.azimuth_deg.rem_euclid(360.0);
        if (150.0..=210.0).contains(&az) {
            sum_db += bin.spl_rel_db;
            count += 1;
        }
    }

    if count == 0 {
        MIN_REL_DB
    } else {
        sum_db / (count as f64)
    }
}

pub fn compute_beamwidth_minus6db_deg(polar_bins: &[PolarBinResponse]) -> f64 {
    if polar_bins.is_empty() {
        return 0.0;
    }

    let step_deg = 360.0 / (polar_bins.len() as f64);
    let forward_bin = polar_bins.first();
    let ref_db = match forward_bin {
        Some(bin) if bin.spl_rel_db.is_finite() => bin.spl_rel_db,
        _ => return 0.0,
    };
    let threshold_db = ref_db - 6.0;

    let max_half_steps = polar_bins.len() / 2;
    let mut right_deg = 0.0_f64;
    for step in 1..=max_half_steps {
        if polar_bins[step].spl_rel_db >= threshold_db {
            right_deg = (step as f64) * step_deg;
        } else {
            break;
        }
    }

    let mut left_deg = 0.0_f64;
    for step in 1..=max_half_steps {
        let idx = polar_bins.len() - step;
        if polar_bins[idx].spl_rel_db >= threshold_db {
            left_deg = (step as f64) * step_deg;
        } else {
            break;
        }
    }

    (left_deg + right_deg).clamp(0.0, 360.0)
}
