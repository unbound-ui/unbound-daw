use thiserror::Error;

pub mod beat_sync;
pub mod camelot_wheel;
pub mod set_cuesheet;
pub mod transition_planner;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DjPlannerError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(u32),
    #[error("invalid bpm for {field}: {value}")]
    InvalidBpm { field: &'static str, value: String },
    #[error("invalid phase value for {field}")]
    InvalidPhase { field: &'static str },
    #[error("invalid beatgrid: {0}")]
    InvalidBeatgrid(&'static str),
    #[error("invalid camelot key number: {number}")]
    InvalidCamelotKey { number: u8 },
    #[error("unrecognized musical key: {0}")]
    UnrecognizedKeyName(String),
    #[error("invalid transition duration beats: {beats}")]
    InvalidTransitionDuration { beats: u32 },
    #[error("invalid parameter {field}: {reason}")]
    InvalidParameter {
        field: &'static str,
        reason: &'static str,
    },
    #[error("invalid set track at index {index}: {reason}")]
    InvalidSetTrack { index: usize, reason: &'static str },
    #[error("set track list cannot be empty")]
    EmptySet,
    #[error("serialization failed: {0}")]
    SerializationFailed(String),
}

pub use beat_sync::{
    BeatgridAnchor, DEFAULT_MAX_NUDGE_RATIO, DEFAULT_PHASE_CONVERGENCE_TOLERANCE,
    DEFAULT_PHASE_GAIN_KP, DeckSyncRequest, DeckSyncSolution, MasterClockCandidate, QuantizeGrid,
    SyncMode, arbitrate_master_deck, compute_best_octave_fold, compute_slip_return_sample,
    continuous_beat_to_sample, sample_to_continuous_beat, simulate_phase_lock_convergence,
    solve_deck_sync, wrap_phase_error,
};
pub use camelot_wheel::{
    CamelotKey, CamelotMode, HarmonicMatchReport, HarmonicRelation, evaluate_harmonic_compatibility,
};
pub use set_cuesheet::{
    SetCueSheetReport, SetTrackEntry, TransitionDiagnosis, analyze_set_cuesheet,
    export_cuesheet_csv, export_cuesheet_json,
};
pub use transition_planner::{
    DeckAutomationState, EqBands, StemGains, TransitionAutomationPlan, TransitionKeyframe,
    TransitionPlanRequest, TransitionStyle, build_transition_automation_plan, plan_to_json,
};
