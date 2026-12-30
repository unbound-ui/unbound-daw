use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum HybridReverbError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(u32),
    #[error("invalid max ir partitions: {0}")]
    InvalidMaxPartitions(usize),
    #[error("invalid block size: expected {expected}, got {actual}")]
    InvalidBlockSize { expected: usize, actual: usize },
    #[error("invalid fft size: expected {expected}, got {actual}")]
    InvalidFftSize { expected: usize, actual: usize },
    #[error("partition count {requested} exceeds capacity {capacity}")]
    PartitionCountExceedsCapacity { requested: usize, capacity: usize },
    #[error("invalid partition spectrum length: expected {expected}, got {actual}")]
    InvalidPartitionSpectrumLen { expected: usize, actual: usize },
    #[error("non-finite ir sample in channel {channel} at index {index}")]
    NonFiniteIrSample { channel: &'static str, index: usize },
    #[error("stereo channel length mismatch: left {left}, right {right}")]
    ChannelLengthMismatch { left: usize, right: usize },
}
