use thiserror::Error;
use unbound_daw_core::acoustic::AcousticPolicyError;
use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;

use crate::mastering_chain::macros::MasteringParamId;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum MasteringChainError {
    #[error(
        "invalid sample rate {sample_rate_hz} Hz: must be finite and within [8000.0, 384000.0]"
    )]
    InvalidSampleRate { sample_rate_hz: f64 },
    #[error("parameter '{field}' must be finite, got {value}")]
    NonFiniteParam { field: &'static str, value: f64 },
    #[error("parameter '{field}' value {value} out of range [{min}, {max}]")]
    OutOfRangeParam {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error(
        "frequency parameter '{field}' ({freq_hz} Hz) must be strictly below Nyquist ({nyquist_hz} Hz)"
    )]
    FrequencyExceedsNyquist {
        field: &'static str,
        freq_hz: f64,
        nyquist_hz: f64,
    },
    #[error("invalid range for '{field}': min {min} exceeds max {max}")]
    InvalidRange {
        field: &'static str,
        min: f64,
        max: f64,
    },
    #[error("macro slot index {index} out of range 0..8")]
    InvalidMacroSlot { index: usize },
    #[error("macro slot {slot} exceeds maximum {max_mappings} mappings")]
    TooManyMacroMappings { slot: usize, max_mappings: usize },
    #[error(
        "macro target {target:?} mapping range [{min}, {max}] is outside valid domain [{domain_min}, {domain_max}]"
    )]
    MacroMappingOutOfDomain {
        target: MasteringParamId,
        min: f64,
        max: f64,
        domain_min: f64,
        domain_max: f64,
    },
    #[error("dynamic EQ band index {band_index} out of range (band count: {band_count})")]
    InvalidDynamicBandIndex {
        band_index: usize,
        band_count: usize,
    },
    #[error("dynamic EQ band count {count} exceeds maximum {max_bands}")]
    TooManyDynamicBands { count: usize, max_bands: usize },
    #[error(
        "limiter ceiling {ceiling_dbtp} dBTP exceeds mastering limit {MAX_MASTERING_TRUE_PEAK_CEILING_DBTP} dBTP"
    )]
    TruePeakCeilingExceeded { ceiling_dbtp: f64 },
    #[error("stereo buffer length mismatch: left={left_len}, right={right_len}")]
    BufferLengthMismatch { left_len: usize, right_len: usize },
    #[error("output buffer length mismatch: input={input_len}, output={output_len}")]
    OutputLengthMismatch { input_len: usize, output_len: usize },
    #[error("external sidechain key buffer required when sidechain source is External")]
    MissingExternalSidechainKey,
    #[error("sidechain buffer length mismatch: expected={expected}, actual={actual}")]
    SidechainLengthMismatch { expected: usize, actual: usize },
    #[error(transparent)]
    AcousticPolicy(#[from] AcousticPolicyError),
}
