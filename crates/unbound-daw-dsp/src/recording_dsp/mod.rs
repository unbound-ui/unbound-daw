pub mod comp_seam_renderer;
pub mod input_safety_guard;
pub mod input_tuner;
pub mod metronome_synth;
pub mod punch_crossfade;

#[cfg(test)]
mod tests;

use thiserror::Error;

pub use comp_seam_renderer::{
    CompSeamCurve, CompSeamFade, CompSeamRenderer, CompSeamSegment, evaluate_seam_gains,
    find_zero_crossing_offset,
};
pub use input_safety_guard::{
    DEFAULT_SOFT_CLIP_THRESHOLD_DBFS, HpfCutoff, InputSafetyConfig, InputSafetyGuard,
};
pub use input_tuner::{DEFAULT_A4_HZ, InputTunerAnalyzer, MAX_A4_HZ, MIN_A4_HZ, TunerReading};
pub use metronome_synth::{
    MetronomeConfig, MetronomeMode, MetronomeSoundPreset, MetronomeSubdivision, MetronomeSynth,
};
pub use punch_crossfade::{PunchCrossfadeConfig, PunchCrossfadeProcessor};

#[derive(Debug, Clone, PartialEq, Error)]
pub enum RecordingDspError {
    #[error("invalid sample rate {sample_rate_hz} Hz; expected 8000..=192000 Hz")]
    InvalidSampleRate { sample_rate_hz: u32 },
    #[error("invalid reference pitch A4 = {a4_hz} Hz; expected 430.0..=450.0 Hz")]
    InvalidReferencePitch { a4_hz: f32 },
    #[error("invalid parameter '{name}': {value}")]
    InvalidParameter { name: &'static str, value: f64 },
}
