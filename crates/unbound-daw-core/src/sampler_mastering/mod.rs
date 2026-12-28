pub mod ops;
pub mod presets;
pub mod types;
pub mod validate;

pub use ops::{
    SamplerMasteringHistory, apply_sampler_mastering_command, compute_sampler_mastering_diff,
    load_project_sampler_mastering, redo_sampler_mastering_record, store_project_sampler_mastering,
    undo_sampler_mastering_record,
};
pub use presets::{
    build_empty_macro_bank, build_mastering_preset, evaluate_macro_bank, evaluate_macro_binding,
    evaluate_macro_slot,
};
pub use types::{
    ChokeGroupId, DynamicEqBandSpec, EvaluatedMacroTarget, MACRO_SLOT_COUNT, MAX_ADSR_SUSTAIN,
    MAX_ADSR_TIME_MS, MAX_CHOKE_FADE_MS, MAX_DYNAMIC_EQ_ATTACK_MS, MAX_DYNAMIC_EQ_FREQ_HZ,
    MAX_DYNAMIC_EQ_GAIN_DB, MAX_DYNAMIC_EQ_Q, MAX_DYNAMIC_EQ_RELEASE_MS,
    MAX_DYNAMIC_EQ_THRESHOLD_DB, MAX_FILTER_CUTOFF_HZ, MAX_FILTER_ENV_AMOUNT, MAX_FILTER_RESONANCE,
    MAX_LIMITER_LOOKAHEAD_MS, MAX_LIMITER_RELEASE_MS, MAX_MACRO_VALUE, MAX_MASTERING_TARGET_LUFS,
    MAX_MIDI_KEY, MAX_MIDI_VELOCITY, MAX_PITCH_CENTS, MAX_PITCH_SEMITONES, MAX_SAMPLER_POLYPHONY,
    MAX_SATURATION_DRIVE_DB, MAX_SIDECHAIN_ATTACK_MS, MAX_SIDECHAIN_KNEE_DB, MAX_SIDECHAIN_RATIO,
    MAX_SIDECHAIN_RELEASE_MS, MAX_SIDECHAIN_THRESHOLD_DB, MAX_SIDECHAIN_WET_MIX, MAX_STEREO_WIDTH,
    MAX_ZONE_GAIN_DB, MAX_ZONE_PAN, MIN_ADSR_SUSTAIN, MIN_ADSR_TIME_MS, MIN_CHOKE_FADE_MS,
    MIN_DYNAMIC_EQ_ATTACK_MS, MIN_DYNAMIC_EQ_FREQ_HZ, MIN_DYNAMIC_EQ_GAIN_DB, MIN_DYNAMIC_EQ_Q,
    MIN_DYNAMIC_EQ_RELEASE_MS, MIN_DYNAMIC_EQ_THRESHOLD_DB, MIN_FILTER_CUTOFF_HZ,
    MIN_FILTER_ENV_AMOUNT, MIN_FILTER_RESONANCE, MIN_LIMITER_LOOKAHEAD_MS, MIN_LIMITER_RELEASE_MS,
    MIN_MACRO_VALUE, MIN_MASTERING_TARGET_LUFS, MIN_MASTERING_TRUE_PEAK_CEILING_DBTP, MIN_MIDI_KEY,
    MIN_MIDI_VELOCITY, MIN_PITCH_CENTS, MIN_PITCH_SEMITONES, MIN_SAMPLER_POLYPHONY,
    MIN_SATURATION_DRIVE_DB, MIN_SIDECHAIN_ATTACK_MS, MIN_SIDECHAIN_KNEE_DB, MIN_SIDECHAIN_RATIO,
    MIN_SIDECHAIN_RELEASE_MS, MIN_SIDECHAIN_THRESHOLD_DB, MIN_SIDECHAIN_WET_MIX, MIN_STEREO_WIDTH,
    MIN_ZONE_GAIN_DB, MIN_ZONE_PAN, MacroBankSpec, MacroBinding, MacroCurve, MacroSlot,
    MasteringChainSpec, MasteringLimiterSpec, MasteringPresetKind, ProjectSamplerMasteringState,
    RoundRobinGroupId, SAMPLER_MASTERING_EXTENSION_KEY, SamplerFilterAdsr, SamplerFilterKind,
    SamplerKeyRange, SamplerLoopRange, SamplerMasteringCommand, SamplerMasteringDiffAction,
    SamplerMasteringDiffChange, SamplerMasteringDiffSummary, SamplerMasteringEntityKind,
    SamplerMasteringError, SamplerMasteringUndoRecord, SamplerMatrixSpec, SamplerVelocityRange,
    SamplerZoneId, SamplerZoneSpec, SidechainBinding, SidechainEndpoint,
};
pub use validate::{
    validate_dynamic_eq_band, validate_finite_in_range, validate_macro_bank,
    validate_macro_binding, validate_macro_slot, validate_mastering_chain,
    validate_mastering_limiter, validate_project_sampler_mastering, validate_sampler_filter_adsr,
    validate_sampler_matrix, validate_sampler_zone, validate_sidechain_binding,
    validate_sidechain_endpoint,
};
