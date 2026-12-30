use thiserror::Error;

pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AnalogTapeDspError {
    #[error(
        "invalid sample rate {sample_rate_hz} Hz (expected {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ})"
    )]
    InvalidSampleRate { sample_rate_hz: f64 },
    #[error("non-finite parameter '{field}': {value}")]
    NonFiniteParam { field: &'static str, value: f64 },
    #[error("parameter '{field}' value {value} out of range {min}..={max}")]
    OutOfRangeParam {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("stereo buffer length mismatch: left={left_len}, right={right_len}")]
    BufferLengthMismatch { left_len: usize, right_len: usize },
    #[error("interleaved stereo buffer length {len} must be even")]
    OddInterleavedLength { len: usize },
}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<f64, AnalogTapeDspError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(AnalogTapeDspError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(sample_rate_hz)
}

pub fn validate_finite_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<f64, AnalogTapeDspError> {
    if !value.is_finite() {
        return Err(AnalogTapeDspError::NonFiniteParam { field, value });
    }
    if !(min..=max).contains(&value) {
        return Err(AnalogTapeDspError::OutOfRangeParam {
            field,
            value,
            min,
            max,
        });
    }
    Ok(value)
}

#[inline]
pub fn sanitize_f32(sample: f32) -> f64 {
    if sample.is_finite() {
        f64::from(sample)
    } else {
        0.0
    }
}

#[inline]
pub fn sanitize_f64(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db * 0.05)
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    20.0 * linear.abs().max(1e-12).log10()
}
