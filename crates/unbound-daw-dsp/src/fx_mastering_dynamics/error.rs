use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum MasteringDynamicsError {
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
    #[error(
        "invalid crossover ordering: low_mid_hz ({low_mid_hz}) must be below mid_high_hz ({mid_high_hz})"
    )]
    InvalidCrossoverOrder { low_mid_hz: f64, mid_high_hz: f64 },
    #[error("band index {index} out of range (max {max_bands})")]
    InvalidBandIndex { index: usize, max_bands: usize },
    #[error("stereo buffer length mismatch: left={left_len}, right={right_len}")]
    BufferLengthMismatch { left_len: usize, right_len: usize },
    #[error("output buffer length mismatch: input={input_len}, output={output_len}")]
    OutputLengthMismatch { input_len: usize, output_len: usize },
}
