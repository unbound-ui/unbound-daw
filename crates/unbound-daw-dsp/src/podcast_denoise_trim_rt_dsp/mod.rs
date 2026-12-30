pub mod loudness_guard;
pub mod processor;
pub mod sanitize;

#[cfg(test)]
mod tests;

pub use loudness_guard::{KWeightingBiquad, LoudnessGuard, TruePeakLimiter};
pub use processor::{
    DEFAULT_BAND_CROSSOVER_HZ, PODCAST_RT_DEFAULT_CEILING_DBTP, PODCAST_RT_MAX_BANDS,
    PODCAST_RT_MAX_TRACKS, PodcastDenoiseTrimProcessor, RtDenoiseBandParam, RtTelemetryFrame,
    RtTrackRuntimeParam, RtTrimEnvelopeParam,
};
pub use sanitize::{
    PODCAST_RT_DENORMAL_FLOOR, PODCAST_RT_EPSILON_LINEAR, PODCAST_RT_MAX_DB, PODCAST_RT_MIN_DB,
    coeff_from_ms, db_to_linear_safe, flush_denormal, linear_to_db_safe, sanitize_podcast_sample,
    sanitize_sample_rate,
};
