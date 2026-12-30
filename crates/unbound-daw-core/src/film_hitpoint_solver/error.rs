use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum FilmSolverError {
    #[error("hit-point list must not be empty")]
    EmptyHitPointSet,
    #[error("duplicate hit-point id: {0}")]
    DuplicateHitPointId(String),
    #[error("hit-point id must not be empty")]
    EmptyHitPointId,
    #[error("invalid hit-point time for {id}: {time_seconds}")]
    InvalidHitPointTime { id: String, time_seconds: f64 },
    #[error("invalid frame rate: {0}")]
    InvalidFrameRate(f64),
    #[error("invalid anchor seconds: {0}")]
    InvalidAnchorSeconds(f64),
    #[error("invalid bpm range: min {min_bpm} must be positive and <= max {max_bpm}")]
    InvalidBpmRange { min_bpm: f64, max_bpm: f64 },
    #[error("invalid bpm step: {0}")]
    InvalidBpmStep(f64),
    #[error("invalid top_k: {0} must be >= 1")]
    InvalidTopK(usize),
    #[error("candidate time signatures must not be empty")]
    EmptyMeterCandidates,
    #[error("invalid time signature: {numerator}/{denominator}")]
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    #[error("invalid weight for {field}: {value}")]
    InvalidWeight { field: &'static str, value: f64 },
    #[error("invalid reference bpm: {0}")]
    InvalidReferenceBpm(f64),
    #[error("invalid hit tolerance ms: {0}")]
    InvalidHitToleranceMs(f64),
    #[error("production title must not be empty")]
    EmptyProductionTitle,
    #[error("invalid cue number: {0}")]
    InvalidCueNumber(String),
    #[error("duplicate cue number: {0}")]
    DuplicateCueNumber(String),
    #[error("empty cue title for cue {cue_number}")]
    EmptyCueTitle { cue_number: String },
    #[error("invalid cue time range for {cue_number}: start {start_frame} >= end {end_frame}")]
    InvalidCueTimeRange {
        cue_number: String,
        start_frame: u64,
        end_frame: u64,
    },
    #[error("invalid cue bpm for {cue_number}: {bpm}")]
    InvalidCueBpm { cue_number: String, bpm: f64 },
    #[error("invalid rights share total for {cue_number}: {total_percent}% (expected 100%)")]
    InvalidRightsShareTotal {
        cue_number: String,
        total_percent: u16,
    },
    #[error("invalid rights share entry for {cue_number}")]
    InvalidRightsShareEntry { cue_number: String },
}
