use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum RestorationChainModelError {
    #[error("unsupported schema version: expected {expected}, got {actual}")]
    UnsupportedSchemaVersion { expected: u32, actual: u32 },

    #[error("parameter '{field}' must be finite, got {value}")]
    NonFiniteFloat { field: String, value: f64 },

    #[error("parameter '{field}' out of range [{min}..={max}], got {value}")]
    OutOfRangeFloat {
        field: String,
        value: f64,
        min: f64,
        max: f64,
    },

    #[error("parameter '{field}' out of range [{min}..={max}], got {value}")]
    OutOfRangeUsize {
        field: String,
        value: usize,
        min: usize,
        max: usize,
    },

    #[error("invalid processing_order length: expected {expected}, got {actual}")]
    InvalidProcessingOrderLength { expected: usize, actual: usize },

    #[error("duplicate module '{module}' in processing_order")]
    DuplicateModuleInOrder { module: String },

    #[error("invalid noise fingerprint sample_rate_hz: {value}")]
    InvalidFingerprintSampleRate { value: f64 },

    #[error("invalid noise fingerprint band count: expected {expected}, got {actual}")]
    InvalidFingerprintBandCount { expected: usize, actual: usize },

    #[error("noise fingerprint label must not be empty")]
    EmptyFingerprintLabel,

    #[error("too many custom presets: max {max}, got {actual}")]
    TooManyPresets { max: usize, actual: usize },

    #[error("invalid preset id '{preset_id}'")]
    InvalidPresetId { preset_id: String },

    #[error("preset map key '{key}' does not match preset_id '{preset_id}'")]
    PresetIdKeyMismatch { key: String, preset_id: String },

    #[error("preset field '{field}' must not be empty for preset '{preset_id}'")]
    EmptyPresetField { preset_id: String, field: String },

    #[error("serialization error: {0}")]
    Serialization(String),

    #[error("deserialization error: {0}")]
    Deserialization(String),

    #[error("checksum mismatch: expected {expected:#018x}, actual {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
}
