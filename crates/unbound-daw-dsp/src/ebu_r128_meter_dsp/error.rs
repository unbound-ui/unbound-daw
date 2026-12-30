use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum EbuR128MeterError {
    #[error(
        "unsupported sample rate {sample_rate_hz} Hz (expected finite value in [{min_hz}, {max_hz}])"
    )]
    InvalidSampleRate {
        sample_rate_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    #[error("mismatched stereo channel lengths: left={left_len}, right={right_len}")]
    MismatchedChannelLength { left_len: usize, right_len: usize },
    #[error("interleaved stereo buffer length {len} must be even")]
    OddInterleavedLength { len: usize },
    #[error("history capacity must be at least 1")]
    InvalidHistoryCapacity,
    #[error("max exact gate blocks must be at least 1")]
    InvalidGateCapacity,
    #[error("invalid threshold '{field}': {value}")]
    InvalidThreshold { field: &'static str, value: f64 },
}
