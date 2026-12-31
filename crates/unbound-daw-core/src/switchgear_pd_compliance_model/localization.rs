use super::{PdComplianceError, TdoaAnchor, TdoaLocalizationResult};

const MIN_ANCHORS: usize = 4;
const MAX_ITERATIONS: u16 = 200;
const EPS_DISTANCE: f64 = 1e-9;
const DEGENERATE_DET_THRESHOLD: f64 = 1e-9;
const COINCIDENT_ANCHOR_THRESHOLD: f64 = 1e-6;
const CONVERGENCE_STEP_THRESHOLD: f64 = 1e-7;
const CONVERGENCE_RMSE_THRESHOLD: f64 = 1e-7;

fn vec_norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn vec_sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn det_3x3(m: [[f64; 3]; 3]) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

fn solve_linear_3x3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for col in 0..3 {
        let mut pivot_row = col;
        let mut pivot_abs = a[col][col].abs();
        for (row, a_row) in a.iter().enumerate().skip(col + 1) {
            let cand = a_row[col].abs();
            if cand > pivot_abs {
                pivot_abs = cand;
                pivot_row = row;
            }
        }
        if !pivot_abs.is_finite() || pivot_abs < 1e-14 {
            return None;
        }
        if pivot_row != col {
            a.swap(col, pivot_row);
            b.swap(col, pivot_row);
        }
        let diag = a[col][col];
        for row in (col + 1)..3 {
            let factor = a[row][col] / diag;
            a[row][col] = 0.0;
            for k in (col + 1)..3 {
                a[row][k] -= factor * a[col][k];
            }
            b[row] -= factor * b[col];
        }
    }

    let mut x = [0.0f64; 3];
    for row in (0..3).rev() {
        let mut rhs = b[row];
        for k in (row + 1)..3 {
            rhs -= a[row][k] * x[k];
        }
        let val = rhs / a[row][row];
        if !val.is_finite() {
            return None;
        }
        x[row] = val;
    }
    Some(x)
}

fn check_geometry(positions: &[[f64; 3]]) -> Result<(), PdComplianceError> {
    let n = positions.len();
    for i in 0..n {
        for j in (i + 1)..n {
            if vec_norm(vec_sub(positions[i], positions[j])) < COINCIDENT_ANCHOR_THRESHOLD {
                return Err(PdComplianceError::DegenerateGeometry);
            }
        }
    }

    let inv_n = 1.0 / (n as f64);
    let mut centroid = [0.0f64; 3];
    for p in positions {
        centroid[0] += p[0] * inv_n;
        centroid[1] += p[1] * inv_n;
        centroid[2] += p[2] * inv_n;
    }

    let mut cov = [[0.0f64; 3]; 3];
    for p in positions {
        let d = vec_sub(*p, centroid);
        for r in 0..3 {
            for c in 0..3 {
                cov[r][c] += d[r] * d[c];
            }
        }
    }

    let det = det_3x3(cov);
    if !det.is_finite() || det.abs() < DEGENERATE_DET_THRESHOLD {
        return Err(PdComplianceError::DegenerateGeometry);
    }
    Ok(())
}

fn eval_residuals(
    x: [f64; 3],
    ref_pos: [f64; 3],
    other_pos: &[[f64; 3]],
    measured_dd: &[f64],
    residuals: &mut [f64],
) -> f64 {
    let d0 = vec_norm(vec_sub(x, ref_pos));
    let mut sum_sq = 0.0f64;
    for idx in 0..other_pos.len() {
        let di = vec_norm(vec_sub(x, other_pos[idx]));
        let r = (di - d0) - measured_dd[idx];
        residuals[idx] = r;
        sum_sq += r * r;
    }
    sum_sq
}

pub fn solve_tdoa_3d(
    anchors: &[TdoaAnchor],
    speed_m_s: f32,
    initial_guess_m: [f32; 3],
) -> Result<TdoaLocalizationResult, PdComplianceError> {
    if anchors.len() < MIN_ANCHORS {
        return Err(PdComplianceError::InsufficientAnchors(anchors.len()));
    }
    if !speed_m_s.is_finite() || speed_m_s <= 0.0 {
        return Err(PdComplianceError::NonFiniteFeature);
    }
    if !initial_guess_m.iter().all(|v| v.is_finite()) {
        return Err(PdComplianceError::NonFiniteFeature);
    }

    let mut positions = Vec::with_capacity(anchors.len());
    let mut times_us = Vec::with_capacity(anchors.len());
    for anchor in anchors {
        if !anchor.arrival_time_us.is_finite() || !anchor.pos_m.iter().all(|v| v.is_finite()) {
            return Err(PdComplianceError::NonFiniteFeature);
        }
        positions.push([
            f64::from(anchor.pos_m[0]),
            f64::from(anchor.pos_m[1]),
            f64::from(anchor.pos_m[2]),
        ]);
        times_us.push(f64::from(anchor.arrival_time_us));
    }

    check_geometry(&positions)?;

    let mut ref_idx = 0usize;
    let mut min_time = times_us[0];
    for (idx, &t) in times_us.iter().enumerate().skip(1) {
        if t < min_time {
            min_time = t;
            ref_idx = idx;
        }
    }

    let ref_pos = positions[ref_idx];
    let ref_time = times_us[ref_idx];
    let speed = f64::from(speed_m_s);

    let mut other_pos = Vec::with_capacity(anchors.len() - 1);
    let mut measured_dd = Vec::with_capacity(anchors.len() - 1);
    for idx in 0..anchors.len() {
        if idx == ref_idx {
            continue;
        }
        other_pos.push(positions[idx]);
        measured_dd.push((times_us[idx] - ref_time) * 1e-6 * speed);
    }

    let m = other_pos.len();
    let mut residuals = vec![0.0f64; m];
    let mut trial_residuals = vec![0.0f64; m];
    let mut x = [
        f64::from(initial_guess_m[0]),
        f64::from(initial_guess_m[1]),
        f64::from(initial_guess_m[2]),
    ];

    let mut cost = eval_residuals(x, ref_pos, &other_pos, &measured_dd, &mut residuals);
    let mut lambda = 1e-3f64;
    let mut converged = false;
    let mut iterations = 0u16;

    for iter in 1..=MAX_ITERATIONS {
        iterations = iter;
        let rmse = (cost / (m as f64)).sqrt();
        if rmse < CONVERGENCE_RMSE_THRESHOLD {
            converged = true;
            break;
        }

        let diff0 = vec_sub(x, ref_pos);
        let d0 = vec_norm(diff0).max(EPS_DISTANCE);
        let u0 = [diff0[0] / d0, diff0[1] / d0, diff0[2] / d0];

        let mut jtj = [[0.0f64; 3]; 3];
        let mut neg_jtr = [0.0f64; 3];

        for idx in 0..m {
            let diff_i = vec_sub(x, other_pos[idx]);
            let di = vec_norm(diff_i).max(EPS_DISTANCE);
            let j_row = [
                diff_i[0] / di - u0[0],
                diff_i[1] / di - u0[1],
                diff_i[2] / di - u0[2],
            ];
            let r = residuals[idx];
            for r_idx in 0..3 {
                neg_jtr[r_idx] -= j_row[r_idx] * r;
                for c_idx in 0..3 {
                    jtj[r_idx][c_idx] += j_row[r_idx] * j_row[c_idx];
                }
            }
        }

        let mut damped = jtj;
        for d in 0..3 {
            let scale = jtj[d][d].max(1.0);
            damped[d][d] += lambda * scale + 1e-12;
        }

        let Some(delta) = solve_linear_3x3(damped, neg_jtr) else {
            lambda = (lambda * 10.0).min(1e9);
            continue;
        };

        let candidate = [x[0] + delta[0], x[1] + delta[1], x[2] + delta[2]];
        let candidate_cost = eval_residuals(
            candidate,
            ref_pos,
            &other_pos,
            &measured_dd,
            &mut trial_residuals,
        );

        if candidate_cost < cost {
            x = candidate;
            cost = candidate_cost;
            residuals.copy_from_slice(&trial_residuals);
            lambda = (lambda * 0.3).max(1e-9);
            if vec_norm(delta) < CONVERGENCE_STEP_THRESHOLD {
                converged = true;
                break;
            }
        } else {
            lambda = (lambda * 5.0).min(1e9);
            if vec_norm(delta) < CONVERGENCE_STEP_THRESHOLD && lambda > 1e5 {
                converged = (cost / (m as f64)).sqrt() <= 0.05;
                break;
            }
        }
    }

    let final_rmse = (cost / (m as f64)).sqrt();
    if !final_rmse.is_finite() || !x.iter().all(|v| v.is_finite()) {
        return Err(PdComplianceError::DegenerateGeometry);
    }

    Ok(TdoaLocalizationResult {
        source_pos_m: [x[0] as f32, x[1] as f32, x[2] as f32],
        residual_rmse_m: final_rmse as f32,
        converged,
        iterations,
    })
}
