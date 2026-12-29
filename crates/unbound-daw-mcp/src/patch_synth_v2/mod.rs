pub mod catalog;
pub mod features;
pub mod playability;
pub mod search;
pub mod selector;
pub mod tools;

pub use catalog::{
    EngineCatalog, EngineDescriptor, EngineFamily, FamilyInventory, TimbrePrior,
    TunableParamDescriptor, classify_engine_family, inventory_engines,
};
pub use features::{
    AudioFeatureVector, ResidualBreakdown, compute_feature_residuals, extract_audio_features,
    load_target_audio,
};
pub use playability::{PlayabilityCheckPoint, PlayabilityReport, verify_patch_playability};
pub use search::{
    DEFAULT_MAX_BUDGET_EVALS, DEFAULT_TOP_K_ENGINES, DomainFit, EngineSearchCandidate,
    HARD_MAX_BUDGET_EVALS, MatchAudioOptions, MatchAudioResult, OutOfDomainDiagnostic,
    apply_matched_patch_to_track, build_single_instrument_patch, run_multi_engine_patch_match,
};
pub use selector::{CandidateEngineScore, rank_candidate_engines};
pub use tools::{
    TOOL_PATCH_V2_LIST_ENGINES, TOOL_PATCH_V2_MATCH_AUDIO, TOOL_PATCH_V2_VERIFY_PLAYABILITY,
    patch_synth_v2_tool_descriptors, patch_v2_list_engines, patch_v2_match_audio,
    patch_v2_verify_playability,
};
