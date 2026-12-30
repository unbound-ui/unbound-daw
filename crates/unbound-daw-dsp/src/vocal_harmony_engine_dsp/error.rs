use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum VocalHarmonyError {
    #[error("invalid sample rate: {sample_rate_hz} Hz (expected 8000..=192000)")]
    InvalidSampleRate { sample_rate_hz: f64 },
    #[error("invalid max block frames: {max_block_frames} (expected 1..=4096)")]
    InvalidMaxBlockFrames { max_block_frames: usize },
    #[error("invalid lpc order: {lpc_order} (expected 16..=24)")]
    InvalidLpcOrder { lpc_order: usize },
    #[error("voice index out of range: {voice_index} (expected 0..8)")]
    InvalidVoiceIndex { voice_index: usize },
    #[error(
        "buffer length mismatch: input={input_len}, out_left={out_left_len}, out_right={out_right_len}"
    )]
    BufferLengthMismatch {
        input_len: usize,
        out_left_len: usize,
        out_right_len: usize,
    },
    #[error("block frames {frames} exceed configured max_block_frames {max_block_frames}")]
    BlockExceedsMaxFrames {
        frames: usize,
        max_block_frames: usize,
    },
}
