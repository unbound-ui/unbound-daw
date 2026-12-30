pub mod bar_quantizer;
pub mod engine;
pub mod loudness_trim;
pub mod overlap_stretch;
pub mod sinc_interp;
pub mod types;

#[cfg(test)]
mod tests;

pub use bar_quantizer::{BarQuantizer, compute_countdown_frames};
pub use engine::SyncAuditionEngine;
pub use loudness_trim::{
    EqualPowerRamp, GainSmoother, RampDirection, SoftPeakLimiter, compute_loudness_gain_linear,
    db_to_linear, equal_power_fade_in, equal_power_fade_out,
};
pub use overlap_stretch::{
    DEFAULT_GRAIN_DURATION_MS, DualGrainStretcher, MAX_GRAIN_FRAMES, MIN_GRAIN_FRAMES,
};
pub use sinc_interp::{hermite4_eval, sample_mono_hermite, sample_stereo_hermite};
pub use types::{
    AuditionTelemetry, DEFAULT_BPM, DEFAULT_FADE_MS, DEFAULT_LIMITER_CEILING_DBFS, DEFAULT_LUFS,
    DEFAULT_SAMPLE_RATE_HZ, DENORMAL_FLUSH_F32, DENORMAL_FLUSH_F64, LaunchQuantizeMode, MAX_BPM,
    MAX_FADE_MS, MAX_LIMITER_CEILING_DBFS, MAX_LOUDNESS_TRIM_DB, MAX_SAMPLE_RATE_HZ,
    MAX_SEMITONE_SHIFT, MAX_TEMPO_RATIO, MAX_TOTAL_GAIN_DB, MIN_BPM, MIN_FADE_MS,
    MIN_LIMITER_CEILING_DBFS, MIN_LOUDNESS_TRIM_DB, MIN_SAMPLE_RATE_HZ, MIN_SEMITONE_SHIFT,
    MIN_TEMPO_RATIO, MIN_TOTAL_GAIN_DB, SyncAuditionError, SyncAuditionParams,
    resolve_semitone_shift, resolve_tempo_ratio, sanitize_f32, sanitize_f64, sanitize_fade_ms,
    sanitize_sample, sanitize_sample_rate, semitones_to_pitch_ratio, shortest_semitone_distance,
};
