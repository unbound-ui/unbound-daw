use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum MultisampleVoiceError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(f64),
    #[error("invalid config: {0}")]
    InvalidConfig(&'static str),
    #[error("too many zones: {count} exceeds max {max}")]
    TooManyZones { count: usize, max: usize },
    #[error("invalid zone range at index {index}")]
    InvalidZoneRange { index: usize },
    #[error("invalid loop range at index {index}")]
    InvalidLoopRange { index: usize },
    #[error("buffer length mismatch: left={left}, right={right}")]
    BufferLengthMismatch { left: usize, right: usize },
    #[error("event offset {offset} exceeds total frames {total_frames}")]
    EventOffsetOutOfRange { offset: usize, total_frames: usize },
}
