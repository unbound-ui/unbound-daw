pub mod optimizer;
pub mod profile;
pub mod report;
pub mod tools;

pub use optimizer::{
    DEFAULT_MAX_EQ_BOOST_DB, DEFAULT_MAX_ITERATIONS, DEFAULT_TRUE_PEAK_CEILING_DBTP,
    HARD_MAX_EQ_BOOST_DB, HARD_MAX_ITERATIONS, HARD_MAX_TRACK_GAIN_DELTA_DB,
    HARD_MAX_TRACK_PAN_DELTA, MasterChainParams, OptimizationStepTrace, RefMatchOptions,
    RefMatchOutcome, TrackMixProposal, run_ref_master_mix_optimization,
};
pub use profile::{
    RefAcousticProfile, extract_profile_from_pcm, load_stereo_wav, render_project_pcm,
    validate_safe_wav_path,
};
pub use report::{
    AcousticWeights, RefAcousticComparisonReport, SpectralBandDeltas, compare_profiles,
};
pub use tools::{
    TOOL_REF_COMPARE_ACOUSTIC_REPORT, TOOL_REF_EXTRACT_ACOUSTIC_PROFILE, TOOL_REF_MATCH_MASTER_MIX,
    ref_compare_acoustic_report, ref_extract_acoustic_profile, ref_master_mix_tool_descriptors,
    ref_match_master_mix,
};
