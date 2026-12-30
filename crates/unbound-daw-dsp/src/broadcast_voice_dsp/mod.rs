pub mod auto_leveler;
pub mod chain;
pub mod config;
pub mod de_esser;
pub mod dugan_automix;
pub mod error;
pub mod plosive_hpf;
pub mod spectral_denoise;

pub use auto_leveler::MultiSpeakerAutoLeveler;
pub use chain::BroadcastVoiceChain;
pub use config::{
    BroadcastVoiceConfig, BroadcastVoiceTelemetry, MAX_DUGAN_CHANNELS, MAX_DUGAN_WEIGHT,
    MAX_SAMPLE_RATE_HZ, MIN_DUGAN_WEIGHT, MIN_SAMPLE_RATE_HZ, VoiceMacroPreset,
};
pub use de_esser::DynamicNarrowbandDeEsser;
pub use dugan_automix::{AdaptiveVoiceGate, DuganAutoMixer};
pub use error::BroadcastVoiceDspError;
pub use plosive_hpf::PlosiveHighPassFilter;
pub use spectral_denoise::{
    SPECTRAL_BINS, SPECTRAL_FFT_SIZE, SPECTRAL_HOP_SIZE, SpectralNoiseReducer,
};
