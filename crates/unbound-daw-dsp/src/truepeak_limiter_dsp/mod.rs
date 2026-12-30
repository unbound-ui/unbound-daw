pub mod audition;
pub mod limiter;
pub mod oversampler;
pub mod params;

#[cfg(test)]
mod tests;

pub use audition::{
    DEFAULT_AUDITION_SMOOTHING_TAU_MS, LoudnessNormAudition, LoudnessNormAuditionState,
    MAX_AUDITION_COMPENSATION_DB, MAX_AUDITION_SMOOTHING_TAU_MS, MIN_AUDITION_COMPENSATION_DB,
    MIN_AUDITION_SMOOTHING_TAU_MS,
};
pub use limiter::{TruePeakLimiterDsp, process_stereo_offline};
pub use oversampler::{
    PolyphaseTruePeakDetector4x, measure_stereo_true_peak_4x_dbtp,
    measure_stereo_true_peak_4x_linear,
};
pub use params::{
    CEILING_SAFETY_FACTOR, DEFAULT_CEILING_DBTP, DEFAULT_DRIVE_DB, DEFAULT_HOLD_MS,
    DEFAULT_LOOKAHEAD_MS, DEFAULT_RELEASE_FAST_MS, DEFAULT_RELEASE_SLOW_MS, DEFAULT_SAMPLE_RATE_HZ,
    DETECTOR_GROUP_DELAY, LimiterTelemetry, MAX_ATTACK_SMOOTH_SAMPLES, MAX_CEILING_DBTP,
    MAX_DRIVE_DB, MAX_HOLD_MS, MAX_LOOKAHEAD_MS, MAX_LOOKAHEAD_SAMPLES, MAX_RELEASE_FAST_MS,
    MAX_RELEASE_SLOW_MS, MAX_SAMPLE_RATE_HZ, MIN_CEILING_DBTP, MIN_DRIVE_DB, MIN_HOLD_MS,
    MIN_INTERNAL_LOOKAHEAD_SAMPLES, MIN_LOOKAHEAD_MS, MIN_RELEASE_FAST_MS, MIN_RELEASE_SLOW_MS,
    MIN_SAMPLE_RATE_HZ, OVERSAMPLING_FACTOR, POLYPHASE_TAPS_PER_PHASE, SILENCE_DBTP,
    SILENCE_LINEAR_FLOOR, TruePeakLimiterParams, db_to_linear, linear_to_dbtp, sanitize_or,
    sanitize_sample, sanitize_sample_rate,
};
