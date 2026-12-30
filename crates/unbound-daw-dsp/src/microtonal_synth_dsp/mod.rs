pub mod beat_monitor;
pub mod config;
pub mod hermode;
pub mod synth;

#[cfg(test)]
mod tests;

pub use beat_monitor::{
    BeatMonitorSnapshot, VoicePullTelemetry, evaluate_beat_monitor, nearest_simple_ratio,
    pair_beat_freq_hz,
};
pub use config::{
    AdaptiveJustConfig, AdaptiveJustMode, AuditionTimbre, DEFAULT_DRIFT_LIMIT_CENTS,
    DEFAULT_SMOOTH_MS, MAX_FREQ_HZ, MAX_MICROTONAL_VOICES, MAX_SMOOTH_MS, MIN_FREQ_HZ,
    MIN_SMOOTH_MS, sanitize_freq_hz, standard_12tet_table_hz,
};
pub use hermode::{HermodeVoiceInput, compute_hermode_offsets_cents, target_interval_offset_cents};
pub use synth::{MicrotonalAuditionSynth, render_offline_reference};
