use serde::{Deserialize, Serialize};

use super::types::{
    CommercialGenreProfile, MIX_DOCTOR_BAND_CENTERS_HZ, MIX_DOCTOR_BAND_COUNT,
    MixDoctorMetricsInput,
};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceTargetCurve {
    pub profile: CommercialGenreProfile,
    pub target_integrated_lufs: f64,
    pub lufs_tolerance_db: f64,
    pub max_true_peak_dbtp: f64,
    pub min_crest_factor_db: f64,
    pub max_crest_factor_db: f64,
    pub min_low_freq_correlation: f64,
    pub max_harshness_ratio_db: f64,
    pub relative_band_offsets_db: [f64; MIX_DOCTOR_BAND_COUNT],
    pub band_tolerance_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BandDeviation {
    pub band_index: usize,
    pub center_hz: f64,
    pub measured_relative_db: f64,
    pub target_relative_db: f64,
    pub delta_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceCurveComparison {
    pub profile: CommercialGenreProfile,
    pub target_integrated_lufs: f64,
    pub lufs_delta_db: f64,
    pub within_lufs_tolerance: bool,
    pub max_true_peak_dbtp: f64,
    pub true_peak_excess_db: f64,
    pub within_true_peak_ceiling: bool,
    pub crest_factor_delta_db: f64,
    pub spectral_rmse_db: f64,
    pub band_deviations: Vec<BandDeviation>,
    pub compliance_score: f64,
}

const STREAMING_RELATIVE_OFFSETS_DB: [f64; MIX_DOCTOR_BAND_COUNT] = [
    -3.5, -1.5, 0.5, 1.5, 1.5, 1.0, 0.5, 0.0, -0.5, -0.5, -0.5, 0.0, 0.0, 0.0, 0.0, -0.5, -0.5,
    -1.0, -1.5, -1.5, -2.0, -2.5, -4.0, -7.5,
];

const CLUB_RELATIVE_OFFSETS_DB: [f64; MIX_DOCTOR_BAND_COUNT] = [
    0.5, 2.0, 3.5, 4.0, 3.5, 2.5, 1.0, 0.0, -1.0, -1.5, -1.5, -1.0, -1.0, -0.5, 0.0, 0.0, 0.0,
    -0.5, -1.0, -1.0, -1.5, -1.5, -2.5, -5.5,
];

const BROADCAST_RELATIVE_OFFSETS_DB: [f64; MIX_DOCTOR_BAND_COUNT] = [
    -8.0, -5.0, -2.0, -0.5, 0.0, 0.0, 0.5, 0.5, 0.5, 0.5, 0.5, 1.0, 1.0, 1.0, 1.0, 0.5, 0.0, -1.0,
    -2.0, -2.5, -3.0, -3.5, -5.5, -9.5,
];

pub const fn reference_curve_for_profile(profile: CommercialGenreProfile) -> ReferenceTargetCurve {
    match profile {
        CommercialGenreProfile::Streaming => ReferenceTargetCurve {
            profile,
            target_integrated_lufs: -14.0,
            lufs_tolerance_db: 1.5,
            max_true_peak_dbtp: -1.0,
            min_crest_factor_db: 8.0,
            max_crest_factor_db: 14.0,
            min_low_freq_correlation: 0.70,
            max_harshness_ratio_db: -6.0,
            relative_band_offsets_db: STREAMING_RELATIVE_OFFSETS_DB,
            band_tolerance_db: 3.5,
        },
        CommercialGenreProfile::Club => ReferenceTargetCurve {
            profile,
            target_integrated_lufs: -9.0,
            lufs_tolerance_db: 1.5,
            max_true_peak_dbtp: -0.5,
            min_crest_factor_db: 5.5,
            max_crest_factor_db: 10.5,
            min_low_freq_correlation: 0.85,
            max_harshness_ratio_db: -5.5,
            relative_band_offsets_db: CLUB_RELATIVE_OFFSETS_DB,
            band_tolerance_db: 4.0,
        },
        CommercialGenreProfile::Broadcast => ReferenceTargetCurve {
            profile,
            target_integrated_lufs: -23.0,
            lufs_tolerance_db: 1.0,
            max_true_peak_dbtp: -1.0,
            min_crest_factor_db: 10.0,
            max_crest_factor_db: 18.0,
            min_low_freq_correlation: 0.75,
            max_harshness_ratio_db: -7.0,
            relative_band_offsets_db: BROADCAST_RELATIVE_OFFSETS_DB,
            band_tolerance_db: 3.0,
        },
    }
}

pub fn compare_to_reference_curve(
    metrics: &MixDoctorMetricsInput,
    profile: CommercialGenreProfile,
) -> ReferenceCurveComparison {
    let curve = reference_curve_for_profile(profile);
    let lufs_delta_db = metrics.integrated_lufs - curve.target_integrated_lufs;
    let within_lufs_tolerance = lufs_delta_db.abs() <= curve.lufs_tolerance_db;
    let true_peak_excess_db = (metrics.true_peak_dbtp - curve.max_true_peak_dbtp).max(0.0);
    let within_true_peak_ceiling = metrics.true_peak_dbtp <= curve.max_true_peak_dbtp;

    let crest_factor_delta_db = if metrics.crest_factor_db < curve.min_crest_factor_db {
        metrics.crest_factor_db - curve.min_crest_factor_db
    } else if metrics.crest_factor_db > curve.max_crest_factor_db {
        metrics.crest_factor_db - curve.max_crest_factor_db
    } else {
        0.0
    };

    let mut mean_measured = 0.0;
    let mut mean_target = 0.0;
    for idx in 0..MIX_DOCTOR_BAND_COUNT {
        mean_measured += metrics.band_energies_dbfs[idx];
        mean_target += curve.relative_band_offsets_db[idx];
    }
    mean_measured /= MIX_DOCTOR_BAND_COUNT as f64;
    mean_target /= MIX_DOCTOR_BAND_COUNT as f64;

    let mut sq_err = 0.0;
    let mut band_deviations = Vec::with_capacity(MIX_DOCTOR_BAND_COUNT);
    for idx in 0..MIX_DOCTOR_BAND_COUNT {
        let measured_relative_db = metrics.band_energies_dbfs[idx] - mean_measured;
        let target_relative_db = curve.relative_band_offsets_db[idx] - mean_target;
        let delta_db = measured_relative_db - target_relative_db;
        sq_err += delta_db * delta_db;
        band_deviations.push(BandDeviation {
            band_index: idx,
            center_hz: MIX_DOCTOR_BAND_CENTERS_HZ[idx],
            measured_relative_db,
            target_relative_db,
            delta_db,
        });
    }
    let spectral_rmse_db = (sq_err / (MIX_DOCTOR_BAND_COUNT as f64)).sqrt();

    let lufs_penalty = (lufs_delta_db.abs() - curve.lufs_tolerance_db).max(0.0) * 6.0;
    let peak_penalty = true_peak_excess_db * 25.0;
    let crest_penalty = crest_factor_delta_db.abs() * 4.5;
    let spectral_penalty = (spectral_rmse_db - curve.band_tolerance_db).max(0.0) * 5.0;
    let compliance_score =
        (100.0 - lufs_penalty - peak_penalty - crest_penalty - spectral_penalty).clamp(0.0, 100.0);

    ReferenceCurveComparison {
        profile,
        target_integrated_lufs: curve.target_integrated_lufs,
        lufs_delta_db,
        within_lufs_tolerance,
        max_true_peak_dbtp: curve.max_true_peak_dbtp,
        true_peak_excess_db,
        within_true_peak_ceiling,
        crest_factor_delta_db,
        spectral_rmse_db,
        band_deviations,
        compliance_score,
    }
}
