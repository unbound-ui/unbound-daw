use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum FoleyModelError {
    #[error("unsupported foley studio schema version: {version}")]
    UnsupportedSchemaVersion { version: u32 },
    #[error("patch name must not be empty")]
    EmptyPatchName,
    #[error("metadata field {field} must not be empty")]
    EmptyMetadataField { field: &'static str },
    #[error("metadata field {field} must contain only ASCII characters")]
    NonAsciiMetadataField { field: &'static str },
    #[error("layer {index} role mismatch: expected {expected:?}, got {actual:?}")]
    LayerRoleMismatch {
        index: usize,
        expected: &'static str,
        actual: &'static str,
    },
    #[error("layer {role} field {field} must be finite")]
    NonFiniteValue {
        role: &'static str,
        field: &'static str,
    },
    #[error("layer {role} field {field} value {value} out of range [{min}, {max}]")]
    ValueOutOfRange {
        role: &'static str,
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("layer {role} field {field} has inverted range [{min}, {max}]")]
    InvertedRange {
        role: &'static str,
        field: &'static str,
        min: f64,
        max: f64,
    },
    #[error("layer {role} trim_end_ms {end} must exceed trim_start_ms {start}")]
    InvalidTrimWindow {
        role: &'static str,
        start: f64,
        end: f64,
    },
    #[error("layer {role} combined fade duration {fade_sum} exceeds clip duration {clip_duration}")]
    FadeExceedsDuration {
        role: &'static str,
        fade_sum: f64,
        clip_duration: f64,
    },
    #[error("layer {role} pool exceeds maximum size {max}: got {count}")]
    PoolAssetLimitExceeded {
        role: &'static str,
        count: usize,
        max: usize,
    },
    #[error("layer {role} active_asset_index {index} out of bounds for pool size {len}")]
    ActiveAssetIndexOutOfBounds {
        role: &'static str,
        index: usize,
        len: usize,
    },
    #[error("variation count {count} out of range [1, {max}]")]
    InvalidVariationCount { count: u16, max: u16 },
    #[error("variation index {index} out of range [0, {max_index}]")]
    InvalidVariationIndex { index: u16, max_index: u16 },
    #[error("unable to satisfy minimum variation distance {min_distance} for {count} variations")]
    VariationDistanceUnsatisfied { count: u16, min_distance: f64 },
    #[error("serialization error: {reason}")]
    SerializationFailed { reason: String },
}
