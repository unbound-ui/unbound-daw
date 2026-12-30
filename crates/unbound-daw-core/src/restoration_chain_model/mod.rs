pub mod error;
pub mod persistence;
pub mod presets;
pub mod types;
pub mod validation;

#[cfg(test)]
mod tests;

pub use error::RestorationChainModelError;
pub use persistence::{
    PersistedRestorationChain, chain_fnv1a_checksum, load_restoration_chain,
    remove_restoration_chain, save_restoration_chain,
};
pub use presets::{apply_preset, builtin_restoration_presets, find_builtin_preset};
pub use types::{
    DeClickParams, DeClipParams, DeHumParams, DeNoiseParams, MAX_AR_ORDER, MAX_BATCH_PRESETS,
    MAX_CLICK_LEN_SAMPLES, MAX_HUM_HARMONICS, MIN_AR_ORDER, NOISE_PROFILE_BANDS,
    NoiseFingerprintMetadata, RESTORATION_CHAIN_EXTENSION_KEY, RESTORATION_CHAIN_SCHEMA_VERSION,
    RestorationBatchPreset, RestorationChainConfig, RestorationModuleOrder,
};
