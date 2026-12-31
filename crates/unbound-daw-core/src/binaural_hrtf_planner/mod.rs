pub mod codec;
pub mod planner;
pub mod types;

#[cfg(test)]
mod tests;

pub use codec::{decode_binaural_plan_json, encode_binaural_plan_json};
pub use planner::{
    compute_binaural_cue_summary, compute_speaker_alignment_delays_ms, normalize_azimuth_deg,
    plan_speaker_array_calibration, validate_binaural_plan,
};
pub use types::{
    AnthropometricProfile, BINAURAL_HRTF_PLANNER_KEY, BINAURAL_HRTF_SCHEMA_VERSION,
    BinauralCueSummary, BinauralDistanceMode, BinauralHrtfPlan, BinauralPlannerError,
    ListenerHeadPose, MAX_CROSSFEED_TRIM_DB, MAX_EAR_TILT_DEG, MAX_HEAD_RADIUS_CM,
    MAX_SAMPLE_RATE_HZ, MAX_SPEAKER_DELAY_MS, MAX_SPEAKER_TRIM_GAIN_DB, MIN_CROSSFEED_TRIM_DB,
    MIN_EAR_TILT_DEG, MIN_HEAD_RADIUS_CM, MIN_SAMPLE_RATE_HZ, MIN_SPEAKER_DELAY_MS,
    MIN_SPEAKER_TRIM_GAIN_DB, SPEED_OF_SOUND_M_PER_S, SpeakerCalibrationEntry,
};
