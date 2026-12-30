use thiserror::Error;

use crate::id::NoteId;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum MpeExpressionError {
    #[error("field '{field}' must be finite, got {value}")]
    NonFiniteValue { field: &'static str, value: f64 },
    #[error("field '{field}' value {value} out of valid range [{min}, {max}]")]
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("keyframe times must be strictly monotonic: previous {prev} > next {next}")]
    NonMonotonicTime { prev: f64, next: f64 },
    #[error("keyframe count {count} exceeds maximum {max}")]
    TooManyKeyframes { count: usize, max: usize },
    #[error("invalid MPE zone configuration: {reason}")]
    InvalidZoneConfiguration { reason: String },
    #[error("invalid velocity brush stroke: {reason}")]
    InvalidBrushStroke { reason: String },
    #[error("invalid velocity range: min {min} > max {max}")]
    InvalidVelocityRange { min: u8, max: u8 },
    #[error("note {0:?} not found in clip")]
    NoteNotFound(NoteId),
    #[error("no available MPE member channels in requested zone")]
    NoAvailableChannel,
    #[error("expression JSON serialization error: {0}")]
    Json(String),
    #[error("no expression edit available to undo")]
    NothingToUndo,
    #[error("no expression edit available to redo")]
    NothingToRedo,
}
