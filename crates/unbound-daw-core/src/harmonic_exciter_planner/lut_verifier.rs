use super::adaa_math::eval_topology;
use super::{AdaaVerificationEntry, PlannerTopology};

pub const ADAA_VERIFICATION_MIN_X: f64 = -4.0;
pub const ADAA_VERIFICATION_MAX_X: f64 = 4.0;
pub const ADAA_VERIFICATION_POINT_COUNT: usize = 161;
pub const ADAA_CENTRAL_DIFF_STEP: f64 = 1.0e-5;
pub const ADAA_VERIFICATION_TOLERANCE: f64 = 1.0e-6;

#[derive(Debug, Clone, PartialEq)]
pub struct AdaaVerificationReport {
    pub topology: PlannerTopology,
    pub drive_gain: f64,
    pub bias_dc: f64,
    pub entries: Vec<AdaaVerificationEntry>,
    pub max_f1_central_diff_err: f64,
    pub max_f2_central_diff_err: f64,
    pub max_df_central_diff_err: f64,
    pub passed: bool,
}

#[must_use]
pub fn build_adaa_verification_table(
    topology: PlannerTopology,
    drive_gain: f64,
    bias_dc: f64,
    min_x: f64,
    max_x: f64,
    point_count: usize,
) -> Vec<AdaaVerificationEntry> {
    let count = point_count.max(2);
    let lo = if min_x.is_finite() {
        min_x
    } else {
        ADAA_VERIFICATION_MIN_X
    };
    let hi = if max_x.is_finite() && max_x > lo {
        max_x
    } else {
        lo + 8.0
    };
    let denom = (count - 1) as f64;
    let mut entries = Vec::with_capacity(count);
    for idx in 0..count {
        let t = (idx as f64) / denom;
        let x = lo + (hi - lo) * t;
        entries.push(eval_topology(topology, x, drive_gain, bias_dc));
    }
    entries
}

#[must_use]
pub fn verify_adaa_antiderivatives(
    topology: PlannerTopology,
    drive_gain: f64,
    bias_dc: f64,
) -> AdaaVerificationReport {
    let entries = build_adaa_verification_table(
        topology,
        drive_gain,
        bias_dc,
        ADAA_VERIFICATION_MIN_X,
        ADAA_VERIFICATION_MAX_X,
        ADAA_VERIFICATION_POINT_COUNT,
    );
    let h = ADAA_CENTRAL_DIFF_STEP;
    let inv_2h = 0.5 / h;
    let mut max_f1_err = 0.0_f64;
    let mut max_f2_err = 0.0_f64;
    let mut max_df_err = 0.0_f64;
    for entry in &entries {
        let plus = eval_topology(topology, entry.x + h, drive_gain, bias_dc);
        let minus = eval_topology(topology, entry.x - h, drive_gain, bias_dc);
        let f1_diff = (plus.f1_x - minus.f1_x) * inv_2h;
        let f2_diff = (plus.f2_x - minus.f2_x) * inv_2h;
        let df_diff = (plus.f_x - minus.f_x) * inv_2h;
        let err_f1 = (f1_diff - entry.f_x).abs();
        let err_f2 = (f2_diff - entry.f1_x).abs();
        let err_df = (df_diff - entry.df_dx).abs();
        if err_f1 > max_f1_err {
            max_f1_err = err_f1;
        }
        if err_f2 > max_f2_err {
            max_f2_err = err_f2;
        }
        if err_df > max_df_err {
            max_df_err = err_df;
        }
    }
    let passed = max_f1_err.is_finite()
        && max_f2_err.is_finite()
        && max_df_err.is_finite()
        && max_f1_err <= ADAA_VERIFICATION_TOLERANCE
        && max_f2_err <= ADAA_VERIFICATION_TOLERANCE
        && max_df_err <= ADAA_VERIFICATION_TOLERANCE;
    AdaaVerificationReport {
        topology,
        drive_gain,
        bias_dc,
        entries,
        max_f1_central_diff_err: max_f1_err,
        max_f2_central_diff_err: max_f2_err,
        max_df_central_diff_err: max_df_err,
        passed,
    }
}
