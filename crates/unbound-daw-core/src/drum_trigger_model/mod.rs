pub mod bleed_config;
pub mod commands;
pub mod persistence;
pub mod types;

#[cfg(test)]
mod tests;

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_DRUM_CHANNELS: usize = 16;
pub const MAX_TRIGGER_SLOTS: usize = 8;
pub const MAX_VELOCITY_LAYERS: usize = 16;
pub const MAX_RR_VARIATIONS: usize = 8;
pub const EXTRA_FIELD_KEY: &str = "drum_trigger_studio_v1";

pub use bleed_config::{
    BandFilterConfig, BleedSidechainRule, MAX_BLEED_REJECTION_DB, MAX_DRY_WET_MIX,
    MAX_DYNAMICS_PRESERVE, MAX_FILTER_HZ, MAX_HYSTERESIS_DB, MAX_LOOKAHEAD_SAMPLES,
    MAX_MANUAL_OFFSET_SAMPLES, MAX_SEARCH_SAMPLES, MAX_SIDECHAIN_WEIGHT, MAX_THRESHOLD_DB,
    MIN_BLEED_REJECTION_DB, MIN_DRY_WET_MIX, MIN_DYNAMICS_PRESERVE, MIN_FILTER_HZ,
    MIN_HYSTERESIS_DB, MIN_MANUAL_OFFSET_SAMPLES, MIN_SEARCH_SAMPLES, MIN_SIDECHAIN_WEIGHT,
    MIN_THRESHOLD_DB, PhaseAlignConfig, PhaseAlignMode, SuppressedBleedConfig,
};
pub use commands::{
    DrumTriggerCommand, DrumTriggerError, DrumTriggerHistory, DrumTriggerUndoPatch,
    apply_drum_trigger_command, redo_drum_trigger_patch, undo_drum_trigger_patch,
};
pub use persistence::{
    canonicalize_state, compute_state_fingerprint_fnv1a64, decode_canonical_json,
    encode_canonical_json, load_drum_trigger_state, save_drum_trigger_state, validate_bleed_config,
    validate_channel, validate_phase_config, validate_slot, validate_state,
};
pub use types::{
    DrumPieceKind, DrumTriggerChannel, DrumTriggerStudioState, MAX_ATTACK_MS, MAX_DECAY_MS,
    MAX_FINE_DELAY_SAMPLES, MAX_GAIN_DB_MILLI, MAX_PAN_MILLI, MAX_RETRIGGER_HOLDOFF_MS,
    MAX_RETRIGGER_SLOPE_DB_PER_MS, MAX_SUSTAIN_LEVEL, MAX_TUNE_CENTS, MAX_TUNE_SEMITONES_MILLI,
    MAX_VELOCITY, MIN_ATTACK_MS, MIN_DECAY_MS, MIN_FINE_DELAY_SAMPLES, MIN_GAIN_DB_MILLI,
    MIN_PAN_MILLI, MIN_RETRIGGER_HOLDOFF_MS, MIN_RETRIGGER_SLOPE_DB_PER_MS, MIN_SUSTAIN_LEVEL,
    MIN_TUNE_CENTS, MIN_TUNE_SEMITONES_MILLI, MIN_VELOCITY, RoundRobinMode, TriggerSampleSlot,
    VelocityLayerSlot,
};
