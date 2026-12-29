pub mod algorithm;
pub mod descriptor;
pub mod engine;
pub mod params;
pub mod presets;

pub const NODE_KIND_SYNTH_FM4: &str = "synth.fm4";

pub use algorithm::{
    FM_ALGORITHM_COUNT, FmAlgorithm, FmAlgorithmTopology, FmModEdge, all_fm_algorithms,
    fm_algorithm_topology,
};
pub use descriptor::build_synth_fm4_descriptor;
pub use engine::{
    FM4_MAX_VOICES, FmNoteEvent, FmNoteEventKind, FmOfflineRenderResult, FmParamChangeEvent,
    SynthFm4, render_fm4_offline, render_fm4_with_block_size,
};
pub use params::{
    FM4_OPERATOR_COUNT, FmFreqMode, FmOperatorParams, HASH_ALGORITHM, HASH_FEEDBACK, HASH_GAIN,
    HASH_MASTER_MOD_DEPTH, HASH_OP_ATTACK_MS, HASH_OP_DECAY_MS, HASH_OP_DETUNE_CENTS,
    HASH_OP_FIXED_HZ, HASH_OP_FIXED_MODE, HASH_OP_KEY_FOLLOW, HASH_OP_LEVEL, HASH_OP_RATIO,
    HASH_OP_RELEASE_MS, HASH_OP_SUSTAIN, HASH_OP_VEL_SENS, HASH_STEREO_SPREAD, MAX_OP_ATTACK_MS,
    MAX_OP_DECAY_MS, MAX_OP_DETUNE_CENTS, MAX_OP_FIXED_HZ, MAX_OP_RATIO, MAX_OP_RELEASE_MS,
    MIN_OP_ATTACK_MS, MIN_OP_DECAY_MS, MIN_OP_DETUNE_CENTS, MIN_OP_FIXED_HZ, MIN_OP_RATIO,
    MIN_OP_RELEASE_MS, SynthFm4Params,
};
pub use presets::{FmPreset, FmPresetKind, all_fm_presets, build_fm_preset};
