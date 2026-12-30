pub mod error;
pub mod loudness_solver;
pub mod planner;
pub mod types;

#[cfg(test)]
mod tests;

pub use error::BreathTrimPlanError;
pub use loudness_solver::solve_multitrack_loudness_gains;
pub use planner::{
    build_breath_trim_plan, decode_breath_trim_plan_json, encode_breath_trim_plan_json,
    set_marker_action,
};
pub use types::{
    BREATH_TRIM_EXTRA_FIELD_KEY, BREATH_TRIM_PLAN_SCHEMA_VERSION, BreathTrimPlan,
    BreathTrimPolicy, MAX_PODCAST_TRACKS, MAX_TRIM_MARKERS, TrackGainRecommendation,
    TrackLoudnessSnapshot, TrimAction, TrimCandidateKind, TrimCandidateMarker,
};
