use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FoleyBatchError {
    #[error("invalid field `{field}`: {reason}")]
    InvalidField { field: &'static str, reason: String },
    #[error("unknown UCS category id: `{cat_id}`")]
    UnknownUcsCatId { cat_id: String },
    #[error("UCS filename exceeds maximum length ({length} > {max} bytes)")]
    FilenameTooLong { length: usize, max: usize },
    #[error("duplicate output filename detected: `{filename}`")]
    DuplicateFilename { filename: String },
    #[error("invalid batch configuration `{field}`: {reason}")]
    InvalidConfig { field: &'static str, reason: String },
    #[error("invalid acoustic measurement for variation {variation_index}: {reason}")]
    InvalidMeasurement {
        variation_index: u16,
        reason: String,
    },
    #[error("measurement mismatch: {reason}")]
    MeasurementMismatch { reason: String },
    #[error("serialization failed: {reason}")]
    Serialization { reason: String },
}
