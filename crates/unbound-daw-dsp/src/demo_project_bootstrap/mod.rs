pub mod presets;
pub mod renderer;
pub mod sequencer;
pub mod synth_stems;
pub mod verify;

#[cfg(test)]
mod tests;

pub use presets::{
    ALL_DEMO_PROJECT_IDS, DemoBootstrapError, DemoPresetMetadata, DemoTrackPreset,
    default_spec_for_demo, demo_preset_metadata, validate_spec,
};
pub use renderer::{DELAY_BUFFER_FRAMES, DemoProjectBootstrapper};
pub use sequencer::{STEPS_PER_BAR, STEPS_PER_PATTERN, StepTrigger};
pub use synth_stems::{
    DEMO_SOFT_LIMITER_CEILING, DemoVoiceKind, DemoVoiceState, flush_denormal_f32, sanitize_f32,
    soft_limit_stereo_pair,
};
pub use verify::{
    AcousticEnvelopeReport, BlockInvarianceReport, MAX_ALLOWED_PEAK_DBFS, MAX_RT_OFFLINE_ERROR,
    MAX_TARGET_RMS_DBFS, MIN_TARGET_RMS_DBFS, linear_to_dbfs, measure_acoustic_envelope,
    measure_block_invariance,
};

pub const DEMO_BOOTSTRAP_MAX_TRACKS: usize = 8;
pub const DEMO_BOOTSTRAP_BLOCK_FRAMES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DemoProjectId {
    SynthwaveCityNight,
    LoFiStudyGroove,
    AcousticPopSketch,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DemoTrackSummary {
    pub track_index: usize,
    pub title_zh: &'static str,
    pub peak_dbfs: f32,
    pub rms_dbfs: f32,
    pub active_notes: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DemoBootstrapSpec {
    pub demo_id: DemoProjectId,
    pub sample_rate_hz: u32,
    pub bpm_milli: u32,
    pub total_bars: u16,
    pub seed: u64,
}
