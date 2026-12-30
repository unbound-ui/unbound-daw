pub mod amp_head;
pub mod oversampler;
pub mod tone_stack;
pub mod tube_stages;

#[cfg(test)]
mod tests;

use thiserror::Error;

pub use amp_head::{AmpHeadConfig, AmpTopology, WhiteBoxAmpHead};
pub use oversampler::{HiirOversampler, OversamplingRate};
pub use tone_stack::{
    BiquadF64, LinkwitzRiley4Crossover, PresenceDepthEq, ToneStack, ToneStackParams,
    ToneStackTopology,
};
pub use tube_stages::{
    PowerAmpStage, PowerSupplySag, PowerSupplySagConfig, PowerTubeKind, TriodeStage12Ax7,
    TriodeStageConfig,
};

pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const MAX_INTERNAL_SAMPLE_RATE_HZ: f64 = MAX_SAMPLE_RATE_HZ * 8.0;
pub const DEFAULT_SMOOTHING_TAU_MS: f64 = 5.0;
pub const EPSILON_LINEAR: f64 = 1e-12;
pub const FLOOR_DB: f64 = -120.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AmpSimError {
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
    #[error("buffer length mismatch: left={left_len}, right={right_len}")]
    BufferLengthMismatch { left_len: usize, right_len: usize },
    #[error("input/output buffer length mismatch: input={input_len}, output={output_len}")]
    IoLengthMismatch { input_len: usize, output_len: usize },
}

#[inline]
pub fn sanitize_sample(sample: f32) -> f64 {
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
    let mag = linear.abs();
    if mag <= EPSILON_LINEAR {
        FLOOR_DB
    } else {
        20.0 * mag.log10()
    }
}

#[inline]
pub fn time_constant_coeff(ms: f64, sample_rate_hz: f64) -> f64 {
    let tau_sec = ms.max(0.05) * 0.001;
    (-1.0 / (tau_sec * sample_rate_hz.max(1.0))).exp()
}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), AmpSimError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(AmpSimError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub fn validate_internal_sample_rate(sample_rate_hz: f64) -> Result<(), AmpSimError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_INTERNAL_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(AmpSimError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub fn validate_finite_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), AmpSimError> {
    if !value.is_finite() {
        return Err(AmpSimError::NonFiniteParam { field, value });
    }
    if !(min..=max).contains(&value) {
        return Err(AmpSimError::OutOfRangeParam {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn validate_stereo_slices(left: &[f32], right: &[f32]) -> Result<(), AmpSimError> {
    if left.len() != right.len() {
        return Err(AmpSimError::BufferLengthMismatch {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    Ok(())
}

pub fn validate_stereo_io(
    in_l: &[f32],
    in_r: &[f32],
    out_l: &[f32],
    out_r: &[f32],
) -> Result<(), AmpSimError> {
    validate_stereo_slices(in_l, in_r)?;
    validate_stereo_slices(out_l, out_r)?;
    if in_l.len() != out_l.len() {
        return Err(AmpSimError::IoLengthMismatch {
            input_len: in_l.len(),
            output_len: out_l.len(),
        });
    }
    Ok(())
}

pub fn validate_mono_io(input: &[f32], output: &[f32]) -> Result<(), AmpSimError> {
    if input.len() != output.len() {
        return Err(AmpSimError::IoLengthMismatch {
            input_len: input.len(),
            output_len: output.len(),
        });
    }
    Ok(())
}
