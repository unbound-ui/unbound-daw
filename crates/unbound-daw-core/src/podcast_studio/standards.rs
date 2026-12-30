use serde::{Deserialize, Serialize};

use crate::podcast_studio::error::PodcastStudioError;
use crate::podcast_studio::types::PodcastDeliveryStandard;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PodcastLoudnessSpec {
    pub standard: PodcastDeliveryStandard,
    pub target_lufs: f64,
    pub tolerance_lu: f64,
    pub max_true_peak_dbtp: f64,
    pub channels: u8,
    pub min_sample_rate_hz: u32,
    pub recommended_bitrate_kbps: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PodcastLoudnessComplianceReport {
    pub standard: PodcastDeliveryStandard,
    pub measured_lufs: f64,
    pub measured_true_peak_dbtp: f64,
    pub loudness_delta_lu: f64,
    pub true_peak_margin_db: f64,
    pub loudness_compliant: bool,
    pub true_peak_compliant: bool,
    pub overall_compliant: bool,
    pub recommended_gain_adjust_db: f64,
}

pub fn standard_loudness_spec(standard: PodcastDeliveryStandard) -> PodcastLoudnessSpec {
    match standard {
        PodcastDeliveryStandard::ApplePodcastsStereo => PodcastLoudnessSpec {
            standard,
            target_lufs: -16.0,
            tolerance_lu: 1.0,
            max_true_peak_dbtp: -1.0,
            channels: 2,
            min_sample_rate_hz: 44_100,
            recommended_bitrate_kbps: 192,
        },
        PodcastDeliveryStandard::ApplePodcastsMono => PodcastLoudnessSpec {
            standard,
            target_lufs: -19.0,
            tolerance_lu: 1.0,
            max_true_peak_dbtp: -1.0,
            channels: 1,
            min_sample_rate_hz: 44_100,
            recommended_bitrate_kbps: 96,
        },
        PodcastDeliveryStandard::AesTd1008Stereo => PodcastLoudnessSpec {
            standard,
            target_lufs: -16.0,
            tolerance_lu: 1.0,
            max_true_peak_dbtp: -1.0,
            channels: 2,
            min_sample_rate_hz: 48_000,
            recommended_bitrate_kbps: 192,
        },
        PodcastDeliveryStandard::AesTd1008Mono => PodcastLoudnessSpec {
            standard,
            target_lufs: -19.0,
            tolerance_lu: 1.0,
            max_true_peak_dbtp: -1.0,
            channels: 1,
            min_sample_rate_hz: 48_000,
            recommended_bitrate_kbps: 96,
        },
        PodcastDeliveryStandard::SpotifyPodcast => PodcastLoudnessSpec {
            standard,
            target_lufs: -14.0,
            tolerance_lu: 1.0,
            max_true_peak_dbtp: -1.0,
            channels: 2,
            min_sample_rate_hz: 44_100,
            recommended_bitrate_kbps: 192,
        },
    }
}

pub fn evaluate_loudness_compliance(
    standard: PodcastDeliveryStandard,
    measured_lufs: f64,
    measured_true_peak_dbtp: f64,
) -> Result<PodcastLoudnessComplianceReport, PodcastStudioError> {
    if !measured_lufs.is_finite() {
        return Err(PodcastStudioError::InvalidValue {
            field: "measured_lufs",
            reason: "实测响度必须为有限数值".to_string(),
        });
    }
    if !measured_true_peak_dbtp.is_finite() {
        return Err(PodcastStudioError::InvalidValue {
            field: "measured_true_peak_dbtp",
            reason: "实测真峰值必须为有限数值".to_string(),
        });
    }

    let spec = standard_loudness_spec(standard);
    let loudness_delta_lu = measured_lufs - spec.target_lufs;
    let true_peak_margin_db = spec.max_true_peak_dbtp - measured_true_peak_dbtp;
    let loudness_compliant = loudness_delta_lu.abs() <= spec.tolerance_lu;
    let true_peak_compliant = measured_true_peak_dbtp <= spec.max_true_peak_dbtp;
    let overall_compliant = loudness_compliant && true_peak_compliant;
    let recommended_gain_adjust_db = spec.target_lufs - measured_lufs;

    Ok(PodcastLoudnessComplianceReport {
        standard,
        measured_lufs,
        measured_true_peak_dbtp,
        loudness_delta_lu,
        true_peak_margin_db,
        loudness_compliant,
        true_peak_compliant,
        overall_compliant,
        recommended_gain_adjust_db,
    })
}
