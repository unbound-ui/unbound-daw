use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum ModMatrixRtError {
    #[error("non-finite parameter '{field}': {value}")]
    NonFiniteValue { field: &'static str, value: f64 },
    #[error("parameter '{field}' out of range [{min}, {max}]: {value}")]
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("too many modulation sources: {count} exceeds max {max}")]
    TooManySources { count: usize, max: usize },
    #[error("too many modulation routes: {count} exceeds max {max}")]
    TooManyRoutes { count: usize, max: usize },
    #[error("too many modulation targets: {count} exceeds max {max}")]
    TooManyTargets { count: usize, max: usize },
    #[error("invalid step modulator step count: {count} (expected 1..={max})")]
    InvalidStepCount { count: u8, max: usize },
    #[error("invalid macro slot index: {slot_index} (expected 0..{max})")]
    InvalidMacroSlot { slot_index: u8, max: usize },
    #[error("too many bindings on macro slot {slot_index}: {count} exceeds max {max}")]
    TooManyMacroBindings {
        slot_index: u8,
        count: usize,
        max: usize,
    },
    #[error(
        "route {route_idx} references invalid source index {source_idx} (source_count={source_count})"
    )]
    InvalidSourceIndex {
        route_idx: usize,
        source_idx: u8,
        source_count: usize,
    },
    #[error(
        "route {route_idx} references invalid via_source index {via_source_idx} (source_count={source_count})"
    )]
    InvalidViaSourceIndex {
        route_idx: usize,
        via_source_idx: u8,
        source_count: usize,
    },
    #[error("invalid target range [{param_min}, {param_max}] for log_scale={param_log_scale}")]
    InvalidTargetRange {
        param_min: f64,
        param_max: f64,
        param_log_scale: bool,
    },
    #[error(
        "invalid cutoff frequencies: low_cut_hz ({low_cut_hz}) must be strictly less than high_cut_hz ({high_cut_hz})"
    )]
    InvalidCutoffRange { low_cut_hz: f64, high_cut_hz: f64 },
}

#[inline]
pub fn validate_finite(field: &'static str, value: f64) -> Result<f64, ModMatrixRtError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ModMatrixRtError::NonFiniteValue { field, value })
    }
}

#[inline]
pub fn validate_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<f64, ModMatrixRtError> {
    let finite = validate_finite(field, value)?;
    if finite < min || finite > max {
        return Err(ModMatrixRtError::OutOfRange {
            field,
            value: finite,
            min,
            max,
        });
    }
    Ok(finite)
}
