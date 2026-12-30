pub mod ab_audition;
pub mod commands;
pub mod dynamic_eq;
pub mod error;
pub mod persistence;
pub mod presets;
pub mod resonance_suppressor;
pub mod transient_shaper;
pub mod types;

#[cfg(test)]
mod tests;

pub use ab_audition::{
    MAX_OUTPUT_TRIM_DB, MIN_OUTPUT_TRIM_DB, SpectralDynamicsSlotState, SpectralDynamicsStudioState,
    validate_slot_state, validate_studio_state,
};
pub use commands::{
    SpectralDynamicsCommand, SpectralDynamicsUndoRecord, apply_studio_command, redo_studio_command,
    undo_studio_command,
};
pub use dynamic_eq::{
    DynamicEqNodeSpec, MAX_DYNAMIC_RANGE_DB, MAX_EQ_ATTACK_MS, MAX_EQ_RELEASE_MS, MAX_KNEE_DB,
    MAX_Q, MAX_STATIC_GAIN_DB, MAX_THRESHOLD_DB, MIN_DYNAMIC_RANGE_DB, MIN_EQ_ATTACK_MS,
    MIN_EQ_RELEASE_MS, MIN_KNEE_DB, MIN_Q, MIN_STATIC_GAIN_DB, MIN_THRESHOLD_DB,
    validate_dynamic_eq_node, validate_dynamic_eq_nodes,
};
pub use error::{SpectralDynamicsModelError, validate_finite_in_range};
pub use persistence::{
    load_spectral_dynamics_state, remove_spectral_dynamics_state, save_spectral_dynamics_state,
    state_fnv1a_checksum,
};
pub use presets::{SpectralDynamicsPreset, builtin_spectral_dynamics_presets, find_builtin_preset};
pub use resonance_suppressor::{
    MAX_RESONANCE_ATTACK_MS, MAX_RESONANCE_DEPTH, MAX_RESONANCE_RELEASE_MS,
    MAX_RESONANCE_SELECTIVITY, MAX_RESONANCE_SHARPNESS, MAX_WEIGHT_GAIN_DB,
    MIN_RESONANCE_ATTACK_MS, MIN_RESONANCE_DEPTH, MIN_RESONANCE_RELEASE_MS,
    MIN_RESONANCE_SELECTIVITY, MIN_RESONANCE_SHARPNESS, MIN_WEIGHT_GAIN_DB, ResonanceWeightNode,
    SpectralResonanceConfig, validate_resonance_config, validate_resonance_weight_node,
};
pub use transient_shaper::{
    MAX_FAST_ATTACK_MS, MAX_SLOW_RELEASE_MS, MAX_SUSTAIN_GAIN_DB, MAX_TRANSIENT_GAIN_DB,
    MIN_FAST_ATTACK_MS, MIN_SLOW_RELEASE_MS, MIN_SUSTAIN_GAIN_DB, MIN_TRANSIENT_GAIN_DB,
    MultibandTransientConfig, TransientBandSpec, validate_multiband_transient_config,
    validate_transient_band,
};
pub use types::{
    AbComparisonSlot, AuditionListenMode, ChannelProcessingMode, EqFilterShape,
    MAX_DYNAMIC_EQ_NODES, MAX_FREQ_HZ, MAX_RESONANCE_WEIGHT_NODES, MAX_UNIT_RATIO, MIN_FREQ_HZ,
    MIN_UNIT_RATIO, ResonanceCharacterMode, SPECTRAL_DYNAMICS_EXTENSION_KEY,
    SPECTRAL_DYNAMICS_SCHEMA_VERSION, TRANSIENT_BAND_COUNT, normalize_signed_zero,
};
