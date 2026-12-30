use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum BroadcastVoiceDspError {
    #[error("invalid sample rate {sample_rate_hz} Hz (expected 8000..=384000)")]
    InvalidSampleRate { sample_rate_hz: f64 },
    #[error("invalid parameter '{name}': {value} (expected {min}..={max})")]
    InvalidParameter {
        name: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("invalid Dugan channel count {count} (expected 1..={max})")]
    InvalidChannelCount { count: usize, max: usize },
    #[error("Dugan channel index {channel} out of range for {channel_count} channels")]
    ChannelOutOfRange {
        channel: usize,
        channel_count: usize,
    },
    #[error("Dugan block channel mismatch: expected {expected}, got {actual}")]
    ChannelCountMismatch { expected: usize, actual: usize },
    #[error(
        "mismatched channel buffer length at channel {channel}: expected {expected}, got {actual}"
    )]
    BufferLengthMismatch {
        channel: usize,
        expected: usize,
        actual: usize,
    },
}
