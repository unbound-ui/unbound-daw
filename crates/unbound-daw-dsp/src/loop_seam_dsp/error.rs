use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum LoopSeamDspError {
    #[error("input audio buffer is empty")]
    EmptyBuffer,
    #[error("input audio buffer length {len} is shorter than minimum required {min_required}")]
    BufferTooShort { len: usize, min_required: usize },
    #[error("invalid sample rate {sample_rate_hz} Hz")]
    InvalidSampleRate { sample_rate_hz: f64 },
    #[error("invalid frequency range [{min_hz}, {max_hz}] Hz")]
    InvalidFrequencyRange { min_hz: f64, max_hz: f64 },
    #[error("invalid loop bounds [{loop_start}, {loop_end}) for buffer length {buffer_len}")]
    InvalidLoopBounds {
        loop_start: usize,
        loop_end: usize,
        buffer_len: usize,
    },
    #[error("invalid crossfade length {crossfade_frames}, maximum allowed is {max_allowed}")]
    InvalidCrossfadeLength {
        crossfade_frames: usize,
        max_allowed: usize,
    },
    #[error("invalid search target frame {target_frame} for buffer length {buffer_len}")]
    InvalidSearchTarget {
        target_frame: usize,
        buffer_len: usize,
    },
    #[error("invalid analysis window size {window}, maximum allowed is {max_allowed}")]
    InvalidWindowSize { window: usize, max_allowed: usize },
    #[error("stereo channel length mismatch: left={left_len}, right={right_len}")]
    StereoLengthMismatch { left_len: usize, right_len: usize },
    #[error("output buffer length {actual} is smaller than required {required}")]
    OutputBufferTooSmall { actual: usize, required: usize },
    #[error("invalid threshold {value_db} dBFS")]
    InvalidThresholdDb { value_db: f32 },
}
