use std::collections::BTreeMap;

use super::rigging_solver::{MAX_SPLAY_DEG, MIN_SPLAY_DEG, ensure_finite, solve_rigging_mechanics};
use super::types::{
    AtmosphericCondition, CabinetWorldPose, CoverageProbeSample, CoverageSimulationReport,
    LineArrayRiggingDocument, LineArrayRiggingError, MAX_COVERAGE_PROBES,
};

const REFERENCE_PRESSURE_KPA: f64 = 101.325;
const REFERENCE_TEMP_K: f64 = 293.15;
const TRIPLE_POINT_TEMP_K: f64 = 273.16;
const MIN_DISTANCE_M: f64 = 0.5;
const DIRECTIVITY_FLOOR_DB: f64 = -42.0;

pub fn speed_of_sound_mps(temperature_c: f64) -> f64 {
    let ratio = (1.0 + temperature_c / 273.15).max(0.0);
    331.3 * ratio.sqrt()
}

pub fn iso9613_air_absorption_db_per_m(freq_hz: f64, condition: AtmosphericCondition) -> f64 {
    if !freq_hz.is_finite()
        || freq_hz <= 0.0
        || !condition.temperature_c.is_finite()
        || !condition.relative_humidity_pct.is_finite()
        || !condition.pressure_kpa.is_finite()
        || condition.pressure_kpa <= 0.0
    {
        return 0.0;
    }

    let t_k = (condition.temperature_c + 273.15).max(1.0);
    let p_r = condition.pressure_kpa / REFERENCE_PRESSURE_KPA;
    let t_r = t_k / REFERENCE_TEMP_K;
    let rh = condition.relative_humidity_pct.clamp(0.01, 100.0);

    let c_exp = -6.8346 * (TRIPLE_POINT_TEMP_K / t_k).powf(1.261) + 4.6151;
    let p_sat_ratio = 10.0_f64.powf(c_exp);
    let h = rh * (p_sat_ratio / p_r);

    let f = freq_hz;
    let f2 = f * f;

    let f_ro = p_r * (24.0 + 4.04e4 * h * ((0.02 + h) / (0.391 + h)));
    let f_rn =
        p_r * t_r.powf(-0.5) * (9.0 + 280.0 * h * (-4.170 * (t_r.powf(-1.0 / 3.0) - 1.0)).exp());

    let classical = 1.84e-11 * (1.0 / p_r) * t_r.sqrt();
    let oxygen = 0.01275 * (-2239.1 / t_k).exp() / (f_ro + f2 / f_ro);
    let nitrogen = 0.1068 * (-3352.0 / t_k).exp() / (f_rn + f2 / f_rn);

    let alpha = 8.686 * f2 * (classical + t_r.powf(-2.5) * (oxygen + nitrogen));
    alpha.max(0.0)
}

fn vertical_directivity_loss_db(off_axis_deg: f64, nominal_disp_v_deg: f64) -> f64 {
    let half_disp = (nominal_disp_v_deg * 0.5).max(1.0);
    let norm = off_axis_deg.abs() / half_disp;
    (-3.0 * norm * norm).max(DIRECTIVITY_FLOOR_DB)
}

fn sample_audience_planes(doc: &LineArrayRiggingDocument, probe_count: usize) -> Vec<(f64, f64)> {
    let count = probe_count.clamp(1, MAX_COVERAGE_PROBES);
    let mut points = Vec::with_capacity(count);
    let mut seg_lengths = Vec::with_capacity(doc.audience_planes.len());
    let mut total_len = 0.0_f64;

    for plane in &doc.audience_planes {
        let dx = plane.end_x_m - plane.start_x_m;
        let dz = plane.end_z_m - plane.start_z_m;
        let len = (dx * dx + dz * dz).sqrt().max(1e-6);
        seg_lengths.push(len);
        total_len += len;
    }

    for i in 0..count {
        let frac = if count == 1 {
            0.5
        } else {
            i as f64 / (count - 1) as f64
        };
        let target_dist = frac * total_len;
        let mut accum = 0.0_f64;
        let mut chosen = (
            doc.audience_planes[0].start_x_m,
            doc.audience_planes[0].start_z_m + doc.audience_planes[0].ear_height_m,
        );

        for (plane, &len) in doc.audience_planes.iter().zip(seg_lengths.iter()) {
            if target_dist <= accum + len || len == total_len {
                let local_t = ((target_dist - accum) / len).clamp(0.0, 1.0);
                let x = plane.start_x_m + (plane.end_x_m - plane.start_x_m) * local_t;
                let z = plane.start_z_m
                    + (plane.end_z_m - plane.start_z_m) * local_t
                    + plane.ear_height_m;
                chosen = (x, z);
                break;
            }
            accum += len;
        }
        points.push(chosen);
    }

    points
}

fn evaluate_coverage_from_poses(
    doc: &LineArrayRiggingDocument,
    poses: &[CabinetWorldPose],
    points: &[(f64, f64)],
) -> CoverageSimulationReport {
    let alpha_1k = iso9613_air_absorption_db_per_m(1000.0, doc.atmosphere);
    let alpha_4k = iso9613_air_absorption_db_per_m(4000.0, doc.atmosphere);
    let alpha_8k = iso9613_air_absorption_db_per_m(8000.0, doc.atmosphere);

    let mut probes = Vec::with_capacity(points.len());
    let mut sum_1k = 0.0_f64;
    let mut sum_4k = 0.0_f64;
    let mut sum_8k = 0.0_f64;
    let mut peak_spl_db = f64::NEG_INFINITY;
    let mut min_spl_db = f64::INFINITY;

    for &(px, pz) in points {
        let mut energy_1k = 0.0_f64;
        let mut energy_4k = 0.0_f64;
        let mut energy_8k = 0.0_f64;
        let mut weighted_air_loss_8k = 0.0_f64;
        let mut weight_sum = 0.0_f64;

        for (cab, pose) in doc.cabinets.iter().zip(poses.iter()) {
            let dx = px - pose.pos_x_m;
            let dz = pz - pose.pos_z_m;
            let dist = (dx * dx + dz * dz).sqrt().max(MIN_DISTANCE_M);

            let aim_angle_deg = (-dz).atan2(dx).to_degrees();
            let off_axis_deg = aim_angle_deg - pose.cumulative_tilt_deg;

            let spread_loss_db = -20.0 * dist.log10();
            let base_db = cab.max_spl_1m_db + cab.gain_trim_db + spread_loss_db;

            let dir_1k = vertical_directivity_loss_db(off_axis_deg, cab.nominal_dispersion_v_deg);
            let dir_4k =
                vertical_directivity_loss_db(off_axis_deg, cab.nominal_dispersion_v_deg * 0.85);
            let dir_8k =
                vertical_directivity_loss_db(off_axis_deg, cab.nominal_dispersion_v_deg * 0.7);

            let air_1k = alpha_1k * dist;
            let air_4k = alpha_4k * dist;
            let air_8k = alpha_8k * dist;

            let cab_1k = base_db + dir_1k - air_1k;
            let cab_4k = base_db + dir_4k - air_4k + cab.hf_compensation_db * 0.5;
            let cab_8k = base_db + dir_8k - air_8k + cab.hf_compensation_db;

            let e1 = 10.0_f64.powf(cab_1k / 10.0);
            let e4 = 10.0_f64.powf(cab_4k / 10.0);
            let e8 = 10.0_f64.powf(cab_8k / 10.0);

            energy_1k += e1;
            energy_4k += e4;
            energy_8k += e8;
            weighted_air_loss_8k += air_8k * e8;
            weight_sum += e8;
        }

        let spl_1khz_db = 10.0 * energy_1k.max(1e-30).log10();
        let spl_4khz_db = 10.0 * energy_4k.max(1e-30).log10();
        let spl_8khz_db = 10.0 * energy_8k.max(1e-30).log10();
        let air_loss_8khz_db = if weight_sum > 0.0 {
            weighted_air_loss_8k / weight_sum
        } else {
            0.0
        };

        sum_1k += spl_1khz_db;
        sum_4k += spl_4khz_db;
        sum_8k += spl_8khz_db;
        if spl_1khz_db > peak_spl_db {
            peak_spl_db = spl_1khz_db;
        }
        if spl_1khz_db < min_spl_db {
            min_spl_db = spl_1khz_db;
        }

        probes.push(CoverageProbeSample {
            distance_x_m: px,
            ear_z_m: pz,
            spl_1khz_db,
            spl_4khz_db,
            spl_8khz_db,
            air_loss_8khz_db,
        });
    }

    let n = probes.len().max(1) as f64;
    let mean_1k = sum_1k / n;
    let mean_4k = sum_4k / n;
    let mean_8k = sum_8k / n;

    let mut var = 0.0_f64;
    for p in &probes {
        let d = p.spl_1khz_db - mean_1k;
        var += d * d;
    }
    let uniformity_std_dev_db = (var / n).sqrt();

    let front_to_back_delta_1khz_db = match (probes.first(), probes.last()) {
        (Some(front), Some(back)) => front.spl_1khz_db - back.spl_1khz_db,
        _ => 0.0,
    };

    let mut band_means_db = BTreeMap::new();
    band_means_db.insert(1000, mean_1k);
    band_means_db.insert(4000, mean_4k);
    band_means_db.insert(8000, mean_8k);

    CoverageSimulationReport {
        probes,
        front_to_back_delta_1khz_db,
        uniformity_std_dev_db,
        peak_spl_db,
        min_spl_db,
        band_means_db,
    }
}

pub fn simulate_audience_coverage(
    doc: &LineArrayRiggingDocument,
    probe_count: usize,
) -> Result<CoverageSimulationReport, LineArrayRiggingError> {
    let mech = solve_rigging_mechanics(doc)?;
    let count = probe_count.clamp(1, MAX_COVERAGE_PROBES);
    let points = sample_audience_planes(doc, count);
    Ok(evaluate_coverage_from_poses(doc, &mech.poses, &points))
}

fn splay_objective(
    doc: &LineArrayRiggingDocument,
    points: &[(f64, f64)],
    target_slope_db_per_10m: f64,
) -> Result<f64, LineArrayRiggingError> {
    let mech = solve_rigging_mechanics(doc)?;
    let report = evaluate_coverage_from_poses(doc, &mech.poses, points);
    let front_x = match report.probes.first() {
        Some(p) => p.distance_x_m,
        None => 0.0,
    };

    let mut mean_residual = 0.0_f64;
    let mut residuals = Vec::with_capacity(report.probes.len());
    for p in &report.probes {
        let target_offset = ((p.distance_x_m - front_x) / 10.0) * target_slope_db_per_10m;
        let residual = p.spl_1khz_db - target_offset;
        mean_residual += residual;
        residuals.push(residual);
    }
    let n = residuals.len().max(1) as f64;
    mean_residual /= n;

    let mut var = 0.0_f64;
    for r in residuals {
        let d = r - mean_residual;
        var += d * d;
    }
    Ok((var / n).sqrt())
}

pub fn auto_optimize_splay_angles(
    doc: &LineArrayRiggingDocument,
    target_slope_db_per_10m: f64,
) -> Result<Vec<f64>, LineArrayRiggingError> {
    ensure_finite(target_slope_db_per_10m, "target_slope_db_per_10m")?;
    let _ = solve_rigging_mechanics(doc)?;

    let mut working = doc.clone();
    let points = sample_audience_planes(&working, 32);
    let mut best_cost = splay_objective(&working, &points, target_slope_db_per_10m)?;

    let steps = [2.0_f64, 1.0, 0.5, 0.25, 0.125];
    for &step in &steps {
        let mut improved = true;
        while improved {
            improved = false;
            for i in 1..working.cabinets.len() {
                let current = working.cabinets[i].splay_deg;
                let mut best_angle = current;

                for &delta in &[-step, step] {
                    let candidate = (current + delta).clamp(MIN_SPLAY_DEG, MAX_SPLAY_DEG);
                    if (candidate - current).abs() < 1e-9 {
                        continue;
                    }
                    working.cabinets[i].splay_deg = candidate;
                    let cost = splay_objective(&working, &points, target_slope_db_per_10m)?;
                    if cost + 1e-9 < best_cost {
                        best_cost = cost;
                        best_angle = candidate;
                        improved = true;
                    }
                }

                working.cabinets[i].splay_deg = best_angle;
            }
        }
    }

    Ok(working.cabinets.iter().map(|c| c.splay_deg).collect())
}
