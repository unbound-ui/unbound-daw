use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReplayCertError {
    #[error("invalid sample rate: {0} Hz (must be in 8000..=384000)")]
    InvalidSampleRate(u32),
    #[error("invalid active track count: {requested} (must be in 1..={max})")]
    InvalidActiveTracks { requested: usize, max: usize },
    #[error("invalid total frames: {0} (must be > 0)")]
    InvalidTotalFrames(usize),
    #[error("rt_block_sizes must not be empty")]
    EmptyBlockSizes,
    #[error("invalid rt block size: {0} (must be > 0)")]
    InvalidBlockSize(usize),
    #[error("stereo buffer length mismatch: left={left}, right={right}")]
    BufferLengthMismatch { left: usize, right: usize },
}
