pub mod certificate;
pub mod evaluator;
pub mod persistence;
pub mod standards;

#[cfg(test)]
mod tests;

use thiserror::Error;

pub const BROADCAST_LOUDNESS_QC_EXTENSION_KEY: &str = "broadcast_loudness_qc_v1";
pub const BROADCAST_LOUDNESS_SCHEMA_VERSION_V1: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum BroadcastLoudnessError {
    #[error("non-finite measurement value for field `{field}`")]
    NonFiniteValue { field: &'static str },
    #[error("value out of range for field `{field}`: {detail}")]
    OutOfRange { field: &'static str, detail: String },
    #[error("unsupported schema version: {version}")]
    UnsupportedSchemaVersion { version: u32 },
    #[error("serialization failed: {message}")]
    SerializationFailed { message: String },
    #[error("deserialization failed: {message}")]
    DeserializationFailed { message: String },
    #[error("certificate checksum mismatch: expected {expected}, actual {actual}")]
    ChecksumMismatch { expected: String, actual: String },
    #[error("invalid csv format: {message}")]
    InvalidCsvFormat { message: String },
}

pub use certificate::{MasterMetadata, QcCertificate};
pub use evaluator::{
    BOUNDARY_EPSILON, ComplianceIssue, ComplianceStatus, LoudnessMeasurement,
    LoudnessPenaltyEvaluator, LoudnessPenaltyMatrix, MAX_VALID_LRA_LU, MAX_VALID_LUFS,
    MAX_VALID_PLR_LU, MAX_VALID_TRUE_PEAK_DBTP, MIN_VALID_LRA_LU, MIN_VALID_LUFS, MIN_VALID_PLR_LU,
    MIN_VALID_TRUE_PEAK_DBTP, PlatformPenaltyEvaluation, SILENCE_LUFS_FLOOR,
};
pub use persistence::{
    BroadcastLoudnessConfig, DEFAULT_LIMITER_CEILING_DBTP, MAX_LIMITER_CEILING_DBTP,
    MIN_LIMITER_CEILING_DBTP, load_broadcast_loudness_config,
    load_broadcast_loudness_config_or_default, remove_broadcast_loudness_config,
    save_broadcast_loudness_config,
};
pub use standards::{
    BUILTIN_STANDARD_COUNT, LoudnessStandardCategory, LoudnessStandardId, LoudnessStandardRegistry,
    LoudnessTargetProfile, LoudnessUnit, NormalizationMode,
};
