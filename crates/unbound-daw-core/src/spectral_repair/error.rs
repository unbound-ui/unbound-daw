use thiserror::Error;

use crate::spectral_repair::types::RepairOpId;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum SpectralRepairError {
    #[error("unsupported spectral repair schema version: {found} (expected {expected})")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("non-finite floating point value in field: {field}")]
    NonFiniteValue { field: String },
    #[error("invalid time range: start {start_ms} ms must be less than end {end_ms} ms")]
    InvalidTimeRange { start_ms: f64, end_ms: f64 },
    #[error(
        "invalid frequency range: low {low_hz} Hz to high {high_hz} Hz (allowed {min_hz}..={max_hz} Hz)"
    )]
    InvalidFrequencyRange {
        low_hz: f64,
        high_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    #[error("invalid lasso vertex count: {count} (allowed 3..={max})")]
    InvalidLassoVertexCount { count: usize, max: usize },
    #[error(
        "invalid harmonic comb parameters: fundamental={fundamental_hz} Hz, partials={partial_count}, bandwidth_cents={bandwidth_cents}"
    )]
    InvalidHarmonicComb {
        fundamental_hz: f64,
        partial_count: u8,
        bandwidth_cents: f64,
    },
    #[error("invalid repair operation parameter in field: {field}")]
    InvalidOperationParameter { field: String },
    #[error("repair operation capacity exceeded: max {max}")]
    OperationCapacityExceeded { max: usize },
    #[error("duplicate repair operation id: {0}")]
    DuplicateOperationId(RepairOpId),
    #[error("repair operation not found: {0}")]
    OperationNotFound(RepairOpId),
    #[error("invalid reorder index {index} for length {len}")]
    InvalidReorderIndex { index: usize, len: usize },
    #[error("history index out of bounds: {index} (len {len})")]
    HistoryIndexOutOfBounds { index: usize, len: usize },
    #[error("empty history label")]
    EmptyHistoryLabel,
    #[error("invalid persistence payload: {reason}")]
    InvalidPersistencePayload { reason: String },
    #[error("checksum mismatch: expected {expected:#018x}, found {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("serialization error: {0}")]
    Serialization(String),
}
