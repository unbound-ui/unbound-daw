use thiserror::Error;

pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MIN_MAX_IR_SECONDS: f32 = 0.01;
pub const MAX_MAX_IR_SECONDS: f32 = 20.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum PartitionedReverbError {
    #[error("invalid sample rate {0} Hz: expected {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}")]
    InvalidSampleRate(u32),
    #[error(
        "invalid max_ir_seconds {0}: expected finite value in {MIN_MAX_IR_SECONDS}..={MAX_MAX_IR_SECONDS}"
    )]
    InvalidMaxIrSeconds(f32),
    #[error("invalid impulse response buffer: {0}")]
    InvalidIrBuffer(&'static str),
    #[error("non-finite sample in IR channel {channel} at index {index}")]
    NonFiniteIrSample { channel: &'static str, index: usize },
    #[error("IR length {frames} exceeds maximum supported {max_frames} frames")]
    IrTooLong { frames: usize, max_frames: usize },
    #[error("sample rate mismatch: engine={engine_sr} Hz, ir={ir_sr} Hz")]
    SampleRateMismatch { engine_sr: u32, ir_sr: u32 },
    #[error("invalid FFT size {0}: must be a power of two >= 2")]
    InvalidFftSize(usize),
    #[error("invalid render length: {0}")]
    InvalidRenderLength(usize),
}
