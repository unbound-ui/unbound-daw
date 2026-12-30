use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SpatialReverbModelError {
    #[error("field '{field}' must be a finite number")]
    NonFiniteValue { field: &'static str },
    #[error("field '{field}' value {value} is out of allowed range [{min}, {max}]")]
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error(
        "{role} position on {axis} axis ({value_m} m) is outside room bounds [{min_m}, {max_m}] m"
    )]
    PositionOutOfRoomBounds {
        role: &'static str,
        axis: &'static str,
        value_m: f64,
        min_m: f64,
        max_m: f64,
    },
    #[error("crossover frequencies must satisfy low ({low_hz} Hz) < high ({high_hz} Hz)")]
    InvalidCrossoverOrder { low_hz: f64, high_hz: f64 },
    #[error("unsupported spatial reverb schema version {found}, expected {expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error(
        "spatial reverb state checksum mismatch: expected {expected:#018x}, found {found:#018x}"
    )]
    ChecksumMismatch { expected: u64, found: u64 },
    #[error("preset id must not be empty")]
    EmptyPresetId,
    #[error("preset name must not be empty for preset '{preset_id}'")]
    EmptyPresetName { preset_id: String },
    #[error("duplicate preset id '{preset_id}'")]
    DuplicatePresetId { preset_id: String },
    #[error("custom preset map key '{key}' does not match preset id '{preset_id}'")]
    PresetKeyMismatch { key: String, preset_id: String },
    #[error("failed to serialize spatial reverb state: {reason}")]
    SerializationFailed { reason: String },
    #[error("failed to deserialize spatial reverb state: {reason}")]
    DeserializationFailed { reason: String },
}
