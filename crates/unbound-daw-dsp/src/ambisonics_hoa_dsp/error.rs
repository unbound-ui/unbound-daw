use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AmbisonicsHoaError {
    #[error("invalid speaker count {count}: must be within 2..={max}")]
    InvalidSpeakerCount { count: usize, max: usize },
    #[error("non-finite speaker direction at index {index}")]
    NonFiniteSpeakerDirection { index: usize },
    #[error("duplicate or collinear speaker directions prevent valid VBAP layout")]
    DegenerateSpeakerLayout,
    #[error("invalid sample rate {sample_rate_hz}: must be finite and positive")]
    InvalidSampleRate { sample_rate_hz: f64 },
    #[error("invalid smoothing time constant {tau_ms}: must be finite and non-negative")]
    InvalidSmoothingTau { tau_ms: f64 },
}
