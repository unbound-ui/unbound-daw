use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ConsoleStripError {
    #[error("invalid sample rate {sample_rate_hz} Hz (expected finite value in 8000..=384000)")]
    InvalidSampleRate { sample_rate_hz: f64 },
    #[error("parameter '{name}' must be finite, got {value}")]
    NonFiniteParameter { name: &'static str, value: f64 },
    #[error("parameter '{name}' value {value} is out of range [{min}, {max}]")]
    OutOfRange {
        name: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("stereo buffer length mismatch: left={left_len}, right={right_len}")]
    BufferLengthMismatch { left_len: usize, right_len: usize },
    #[error("frequency {freq_hz} Hz must be finite and strictly positive")]
    InvalidEvaluationFrequency { freq_hz: f64 },
}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<f64, ConsoleStripError> {
    if !sample_rate_hz.is_finite() || !(8_000.0..=384_000.0).contains(&sample_rate_hz) {
        return Err(ConsoleStripError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(sample_rate_hz)
}

pub fn validate_finite_range(
    name: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<f64, ConsoleStripError> {
    if !value.is_finite() {
        return Err(ConsoleStripError::NonFiniteParameter { name, value });
    }
    if value < min || value > max {
        return Err(ConsoleStripError::OutOfRange {
            name,
            value,
            min,
            max,
        });
    }
    Ok(value)
}
