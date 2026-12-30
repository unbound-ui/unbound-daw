pub mod biquad;
pub mod engine;
pub mod fractional_delay;

#[cfg(test)]
mod tests;

use core::fmt;

pub use biquad::{
    BiquadCoeffs, CalibrationBandSpec, CalibrationFilterKind, DENORMAL_FLOOR, MAX_CASCADE_BANDS,
    MAX_GAIN_DB, MAX_Q, MAX_SAMPLE_RATE_HZ, MIN_FREQ_HZ, MIN_GAIN_DB, MIN_Q, MIN_SAMPLE_RATE_HZ,
    compute_safe_preamp_db, db_to_linear, design_biquad_coeffs, linear_to_db, process_biquad_df2t,
    sample_magnitude_db, sample_phase_rad, sanitize_f32, validate_sample_rate,
};
pub use engine::{
    AcousticCalibrationEngine, CalibrationBlockTelemetry, CalibrationEngineConfig,
    ChannelAlignmentParams, HeadphoneEqCompensationEngine, SAFETY_CEILING_LINEAR,
};
pub use fractional_delay::{FractionalDelayLine, MAX_DELAY_SAMPLES};

#[derive(Debug, Clone, PartialEq)]
pub enum CalibrationDspError {
    InvalidSampleRate(f32),
    InvalidBandCount(usize),
    DelayOutOfRange { actual: f32, max: usize },
    InvalidFilterSpec(usize),
    BlockLengthMismatch { left: usize, right: usize },
    NonFiniteParameter,
}

impl fmt::Display for CalibrationDspError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => write!(f, "invalid sample rate: {rate} Hz"),
            Self::InvalidBandCount(count) => write!(f, "invalid band count: {count}"),
            Self::DelayOutOfRange { actual, max } => {
                write!(f, "delay out of range: {actual} samples (max {max})")
            }
            Self::InvalidFilterSpec(index) => write!(f, "invalid filter spec at band {index}"),
            Self::BlockLengthMismatch { left, right } => {
                write!(f, "block length mismatch: left={left}, right={right}")
            }
            Self::NonFiniteParameter => write!(f, "non-finite parameter"),
        }
    }
}

impl std::error::Error for CalibrationDspError {}
