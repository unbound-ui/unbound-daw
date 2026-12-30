pub mod classifier;
pub mod clean_engine;
pub mod comp_crossfade;
pub mod de_breath;
pub mod de_ess;

#[cfg(test)]
mod tests;

pub use classifier::{
    DEFAULT_CLASSIFIER_FRAME_SIZE, DEFAULT_CLASSIFIER_HOP_SIZE, DetectedVocalClass,
    DetectedVocalSegment, VocalCleanAnalyzer, VocalCleanDetectConfig, VocalCleanError,
};
pub use clean_engine::{SegmentGainInstruction, VocalCleanProcessor};
pub use comp_crossfade::{
    CompCrossfadeSlice, DEFAULT_CROSSFADE_MS, MAX_CROSSFADE_MS, MIN_CROSSFADE_MS,
    QuickSwipeCrossfadeRenderer, build_symmetric_crossfade_slices, crossfade_frames_for_ms,
    equal_power_fade_in, equal_power_fade_out, evaluate_slice_gain,
};
pub use de_breath::{
    DEFAULT_BREATH_GAIN_DB, DEFAULT_DE_BREATH_RAMP_MS, DeBreathConfig, DeBreathKernel,
    MAX_SEGMENT_GAIN_DB, MIN_SEGMENT_GAIN_DB, clamp_segment_gain_db, db_to_linear,
    evaluate_segment_ramp_gain, linear_to_dbfs, raised_cosine_ramp, sanitize_sample,
};
pub use de_ess::{
    BiquadStage, DEFAULT_DE_ESS_CROSSOVER_HZ, DEFAULT_SIBILANCE_GAIN_DB, DeEssMode, DynamicDeEsser,
    DynamicDeEsserConfig, Lr4Crossover, Lr8Crossover,
};
