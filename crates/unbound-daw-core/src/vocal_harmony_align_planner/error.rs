use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PlannerError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(u32),
    #[error("input audio or analysis buffer is empty")]
    EmptyInput,
    #[error("invalid configuration: {0}")]
    InvalidConfig(&'static str),
    #[error("non-finite floating-point value at index {index}")]
    NonFiniteInput { index: usize },
    #[error("field {field} length mismatch: expected {expected}, got {actual}")]
    LengthMismatch {
        field: &'static str,
        expected: usize,
        actual: usize,
    },
    #[error("sample rate mismatch: guide={guide}, dub={dub}")]
    SampleRateMismatch { guide: u32, dub: u32 },
    #[error("hop_frames mismatch: guide={guide}, dub={dub}")]
    HopFramesMismatch { guide: usize, dub: usize },
}
