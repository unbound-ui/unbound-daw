use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum FoleyDspError {
    #[error("invalid sample rate {sample_rate_hz} Hz")]
    InvalidSampleRate { sample_rate_hz: f64 },
    #[error(
        "invalid crossover frequencies low={low_hz} Hz high={high_hz} Hz at {sample_rate_hz} Hz"
    )]
    InvalidCrossover {
        low_hz: f64,
        high_hz: f64,
        sample_rate_hz: f64,
    },
    #[error("parameter '{param}' value {value} out of range [{min}, {max}]")]
    InvalidParamRange {
        param: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("parameter '{param}' must be finite")]
    NonFiniteParam { param: &'static str },
    #[error("buffer length mismatch for {role}: expected {expected}, got {actual}")]
    BufferLengthMismatch {
        expected: usize,
        actual: usize,
        role: &'static str,
    },
    #[error("analysis buffer must not be empty")]
    EmptyAnalysisBuffer,
    #[error("max_shift_samples {max_shift_samples} exceeds limit {max_allowed}")]
    InvalidMaxShift {
        max_shift_samples: usize,
        max_allowed: usize,
    },
    #[error("invalid layer index {layer_index}")]
    InvalidLayerIndex { layer_index: usize },
    #[error("trigger frame {trigger_frame} out of bounds for {total_frames} frames")]
    InvalidTriggerFrame {
        trigger_frame: usize,
        total_frames: usize,
    },
}
