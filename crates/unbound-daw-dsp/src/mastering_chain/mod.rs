mod chain;
mod dynamic_eq;
mod error;
mod limiter;
mod macros;
mod presets;
mod sidechain_compressor;

pub use chain::{
    MasteringChain, MasteringChainConfig, MasteringChainTelemetry, MasteringOfflineRenderOutput,
    render_mastering_offline,
};
pub use dynamic_eq::{
    DynamicEq, DynamicEqBandConfig, DynamicEqBandKind, DynamicEqConfig, MAX_DYNAMIC_EQ_ATTACK_MS,
    MAX_DYNAMIC_EQ_BANDS, MAX_DYNAMIC_EQ_MAX_DELTA_DB, MAX_DYNAMIC_EQ_OUTPUT_GAIN_DB,
    MAX_DYNAMIC_EQ_Q, MAX_DYNAMIC_EQ_RELEASE_MS, MAX_DYNAMIC_EQ_STATIC_GAIN_DB,
    MAX_DYNAMIC_EQ_THRESHOLD_DB, MIN_DYNAMIC_EQ_ATTACK_MS, MIN_DYNAMIC_EQ_FREQ_HZ,
    MIN_DYNAMIC_EQ_MAX_DELTA_DB, MIN_DYNAMIC_EQ_OUTPUT_GAIN_DB, MIN_DYNAMIC_EQ_Q,
    MIN_DYNAMIC_EQ_RELEASE_MS, MIN_DYNAMIC_EQ_STATIC_GAIN_DB, MIN_DYNAMIC_EQ_THRESHOLD_DB,
};
pub use error::MasteringChainError;
pub use limiter::{
    LIMITER_LOOKAHEAD_FRAMES, MAX_LIMITER_DRIVE_DB, MAX_LIMITER_RELEASE_MS,
    MIN_LIMITER_CEILING_DBTP, MIN_LIMITER_DRIVE_DB, MIN_LIMITER_RELEASE_MS, MasteringLimiter,
    MasteringLimiterConfig,
};
pub use macros::{
    MACRO_SLOT_COUNT, MAX_MAPPINGS_PER_MACRO, MacroCurveKind, MacroEvaluatedParam, MacroMapping,
    MacroRouter, MacroSlot, MacroSlotSpec, MasteringParamId,
};
pub use presets::{
    HIGH_DYNAMIC_ACOUSTIC_CEILING_DBTP, MasteringChainPreset, MasteringPresetKind,
    STREAMING_BALANCED_CEILING_DBTP, WARM_TAPE_CEILING_DBTP, all_mastering_presets,
    build_mastering_preset, default_mastering_acoustic_policy,
};
pub use sidechain_compressor::{
    MAX_COMPRESSOR_ATTACK_MS, MAX_COMPRESSOR_KNEE_DB, MAX_COMPRESSOR_MAKEUP_GAIN_DB,
    MAX_COMPRESSOR_RATIO, MAX_COMPRESSOR_RELEASE_MS, MAX_COMPRESSOR_SIDECHAIN_HPF_HZ,
    MAX_COMPRESSOR_THRESHOLD_DB, MAX_SMOOTHING_TAU_MS, MIN_COMPRESSOR_ATTACK_MS,
    MIN_COMPRESSOR_KNEE_DB, MIN_COMPRESSOR_MAKEUP_GAIN_DB, MIN_COMPRESSOR_RATIO,
    MIN_COMPRESSOR_RELEASE_MS, MIN_COMPRESSOR_SIDECHAIN_HPF_HZ, MIN_COMPRESSOR_THRESHOLD_DB,
    MIN_SMOOTHING_TAU_MS, SidechainCompressor, SidechainCompressorConfig, SidechainSource,
};
