pub mod config;
pub mod crossfader;
pub mod engine;
pub mod scheduler;
pub mod tap_tempo;
pub mod telemetry;

#[cfg(test)]
mod tests;

pub use config::{
    DEFAULT_BLOCK_FRAMES, DEFAULT_BPM_MILLI, DEFAULT_CROSSFADE_SAMPLES, DEFAULT_PHASE_LOCK_GAIN,
    DEFAULT_SAMPLE_RATE_HZ, DEFAULT_TEMPO_SMOOTH_TAU_MS, MAX_CROSSFADE_SAMPLES, MAX_SAMPLE_RATE_HZ,
    MIN_CROSSFADE_SAMPLES, MIN_SAMPLE_RATE_HZ, RtClipDescriptor, RtLaunchCommand,
    SESSION_MAX_TRACKS, SessionLaunchDspConfig, SessionQuantizeGrid, TAP_MAX_INTERVAL_MS,
    TAP_MIN_INTERVAL_MS, TAP_TEMPO_WINDOW_SIZE, clamp_bpm_milli, clamp_crossfade_samples,
    normalize_denominator, sanitize_sample_f32, sanitize_sample_f64,
};
pub use crossfader::{EqualPowerLoopCrossfader, compute_legato_start_frame};
pub use engine::{SessionAudioClipBuffer, SessionLaunchDspEngine};
pub use scheduler::{PendingSlotEvent, SampleAccurateLaunchScheduler, ScheduledSlotAction};
pub use tap_tempo::TapTempoPhaseSmoother;
pub use telemetry::{RtSessionEngineTelemetry, RtSessionSlotTelemetry, RtSlotPlayState};
