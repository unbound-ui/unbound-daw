use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SpectralDynamicsModelError {
    #[error("field '{field}' must be finite, got {value}")]
    NonFiniteValue { field: &'static str, value: f64 },

    #[error("field '{field}' value {value} is out of range [{min}, {max}]")]
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },

    #[error("too many dynamic EQ nodes: {count} exceeds maximum {max}")]
    TooManyEqNodes { count: usize, max: usize },

    #[error("duplicate dynamic EQ node_id: {node_id}")]
    DuplicateEqNodeId { node_id: u8 },

    #[error("dynamic EQ node_id {node_id} not found")]
    EqNodeNotFound { node_id: u8 },

    #[error(
        "non-monotonic crossover frequencies: {left_hz} Hz must be strictly less than {right_hz} Hz"
    )]
    NonMonotonicCrossover { left_hz: f64, right_hz: f64 },

    #[error(
        "invalid filter cutoffs '{low_field}' ({low_hz} Hz) must be strictly less than '{high_field}' ({high_hz} Hz)"
    )]
    InvalidCutoffOrder {
        low_field: &'static str,
        low_hz: f64,
        high_field: &'static str,
        high_hz: f64,
    },

    #[error("missing schema_version in spectral dynamics extension")]
    MissingSchemaVersion,

    #[error("unsupported schema_version {found} (supported: {supported})")]
    UnsupportedSchemaVersion { found: u32, supported: u32 },

    #[error("preset id must not be empty")]
    EmptyPresetId,

    #[error("preset '{preset_id}' not found")]
    PresetNotFound { preset_id: String },

    #[error("serialization failed: {message}")]
    Serialization { message: String },

    #[error("deserialization failed: {message}")]
    Deserialization { message: String },
}

pub fn validate_finite_in_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), SpectralDynamicsModelError> {
    if !value.is_finite() {
        return Err(SpectralDynamicsModelError::NonFiniteValue { field, value });
    }
    if value < min || value > max {
        return Err(SpectralDynamicsModelError::OutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}
