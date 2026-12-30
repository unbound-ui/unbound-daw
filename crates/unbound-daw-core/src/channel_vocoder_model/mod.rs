mod persistence;
mod types;
mod validation;

#[cfg(test)]
mod tests;

pub const VOCODER_SCHEMA_VERSION: u32 = 1;
pub const VOCODER_EXTRA_FIELD_KEY: &str = "channel_vocoder_talkbox_v1";
pub const VOCODER_MAX_BANDS: usize = 32;

pub use types::{
    AbSlot, BandCountPreset, BandScaleDistribution, CarrierSourceKind, PersistedVocoderEnvelope,
    UnvoicedSibilanceMode, VocoderBandStripConfig, VocoderCarrierConfig, VocoderEngineMode,
    VocoderEngineState, VocoderModelError, VocoderStudioState,
};
