pub mod engine;
pub mod envelope;
pub mod error;
pub mod interpolator;
pub mod params;
pub mod svf_filter;
pub mod voice;

#[cfg(test)]
mod tests;

pub use engine::MultisampleVoiceEngine;
pub use envelope::{AhdsrEnvelope, AhdsrStage, SineLfo};
pub use error::MultisampleVoiceError;
pub use interpolator::{
    LoopBounds, SINC_HALF_TAPS, SINC_PHASES, SINC_TAPS, SINC_TIER_COUNT, SincTable,
    interpolate_hermite_4pt, interpolate_sample, interpolate_sinc_bandlimited, wrap_phase,
};
pub use params::{
    AhdsrParams, DENORMAL_FLOOR_F32, DENORMAL_FLOOR_F64, MAX_ABS_SAMPLE,
    MULTISAMPLE_MAX_EVENTS_QUEUE, MULTISAMPLE_MAX_MOD_SLOTS, MULTISAMPLE_MAX_VELOCITY_XFADE_LAYERS,
    MULTISAMPLE_MAX_VOICES, MULTISAMPLE_MAX_ZONES_POOL, ModMatrixSlot, ModSource, ModTarget,
    ResampleQuality, RtZoneDescriptor, SvfFilterMode, SvfFilterParams, VOICE_STEAL_FADE_MS,
    VoiceEngineConfig, VoiceEngineTelemetry, VoiceMidiEvent, VoiceMidiEventKind, VoicePlayMode,
    db_to_linear, sanitize_f32, sanitize_f64, sanitize_output_f32,
};
pub use svf_filter::SvfFilterCore;
pub use voice::{MultisampleVoice, VoiceControlInputs};
