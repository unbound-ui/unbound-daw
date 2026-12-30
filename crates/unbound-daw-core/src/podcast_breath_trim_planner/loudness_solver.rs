use super::error::BreathTrimPlanError;
use super::types::{MAX_PODCAST_TRACKS, TrackGainRecommendation, TrackLoudnessSnapshot};

const MIN_LUFS: f32 = -70.0;
const MAX_TARGET_LUFS: f32 = 0.0;
const MAX_TRACK_LUFS: f32 = 6.0;
const MIN_PEAK_DBTP: f32 = -70.0;
const MAX_TARGET_PEAK_DBTP: f32 = 0.0;
const MAX_TRACK_PEAK_DBTP: f32 = 12.0;
const LUFS_COMPLIANCE_TOLERANCE_LU: f32 = 0.1;
const PEAK_COMPLIANCE_EPSILON_DB: f32 = 1.0e-5;

fn validate_loudness_range(value: f32, min: f32, max: f32) -> Result<(), BreathTrimPlanError> {
    if !value.is_finite() || value < min || value > max {
        return Err(BreathTrimPlanError::InvalidLoudnessValue { value });
    }
    Ok(())
}

pub fn solve_multitrack_loudness_gains(
    tracks: &[TrackLoudnessSnapshot],
    target_integrated_lufs: f32,
    max_true_peak_dbtp: f32,
) -> Result<Vec<TrackGainRecommendation>, BreathTrimPlanError> {
    if tracks.len() > MAX_PODCAST_TRACKS {
        return Err(BreathTrimPlanError::TooManyTracks {
            count: tracks.len(),
            max: MAX_PODCAST_TRACKS,
        });
    }
    validate_loudness_range(target_integrated_lufs, MIN_LUFS, MAX_TARGET_LUFS)?;
    validate_loudness_range(max_true_peak_dbtp, MIN_PEAK_DBTP, MAX_TARGET_PEAK_DBTP)?;

    let mut results = Vec::with_capacity(tracks.len());
    for track in tracks {
        validate_loudness_range(track.integrated_lufs, MIN_LUFS, MAX_TRACK_LUFS)?;
        validate_loudness_range(track.true_peak_dbtp, MIN_PEAK_DBTP, MAX_TRACK_PEAK_DBTP)?;
        if !track.speech_ratio.is_finite() || !(0.0..=1.0).contains(&track.speech_ratio) {
            return Err(BreathTrimPlanError::InvalidLoudnessValue {
                value: track.speech_ratio,
            });
        }

        let desired_gain_db = target_integrated_lufs - track.integrated_lufs;
        let peak_limited_gain_db = max_true_peak_dbtp - track.true_peak_dbtp;
        let recommended_gain_db = desired_gain_db.min(peak_limited_gain_db);
        let predicted_lufs = track.integrated_lufs + recommended_gain_db;
        let predicted_peak_dbtp = track.true_peak_dbtp + recommended_gain_db;
        let limiter_headroom_db = max_true_peak_dbtp - predicted_peak_dbtp;
        let lufs_ok = (predicted_lufs - target_integrated_lufs).abs() <= LUFS_COMPLIANCE_TOLERANCE_LU;
        let peak_ok = predicted_peak_dbtp <= max_true_peak_dbtp + PEAK_COMPLIANCE_EPSILON_DB;
        let compliant = lufs_ok && peak_ok;

        results.push(TrackGainRecommendation {
            track_id: track.track_id.clone(),
            recommended_gain_db,
            predicted_lufs,
            limiter_headroom_db,
            compliant,
        });
    }

    Ok(results)
}
