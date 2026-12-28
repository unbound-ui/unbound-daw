mod engine;
mod patch;
mod synth;

pub use engine::{
    SamplerMatrixEngine, SamplerMatrixOfflineOutput, SamplerNoteEvent, SamplerNoteEventKind,
};
pub use patch::{
    ChokeGroupId, CompiledLoopRange, CompiledRoundRobinGroup, CompiledSamplerMatrix,
    CompiledSamplerSlot, CompiledZone, KeyVelocityZone, MAX_CHOKE_FADE_MS, MAX_FILTER_CUTOFF_HZ,
    MAX_FILTER_Q, MAX_PITCH_SEMITONES, MAX_SAMPLER_GAIN_DB, MAX_WHITEBOX_DURATION_MS,
    MIN_CHOKE_FADE_MS, MIN_FILTER_CUTOFF_HZ, MIN_FILTER_Q, MIN_PITCH_SEMITONES,
    MIN_SAMPLER_GAIN_DB, MIN_WHITEBOX_DURATION_MS, RoundRobinGroup, RoundRobinMode,
    SAMPLER_MATRIX_MAX_SEND_BUSES, SAMPLER_MATRIX_MAX_VOICES, SamplerAdsrConfig,
    SamplerFilterConfig, SamplerFilterMode, SamplerLoopRange, SamplerMatrixError,
    SamplerMatrixPatch, SamplerPitchTune, SamplerSendGain, SamplerSlot, SamplerSlotSource,
};
pub use synth::{WhiteboxDrumKind, render_whitebox_percussion};
