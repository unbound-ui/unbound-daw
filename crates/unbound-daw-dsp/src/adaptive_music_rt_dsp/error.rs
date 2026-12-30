use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AdaptiveDspError {
    #[error("invalid sample rate: {sample_rate_hz} Hz")]
    InvalidSampleRate { sample_rate_hz: f32 },
    #[error("segment slot {slot} out of range (max {max})")]
    SegmentSlotOutOfRange { slot: usize, max: usize },
    #[error("layer index {layer} out of range (max {max})")]
    LayerIndexOutOfRange { layer: usize, max: usize },
    #[error("stinger slot {slot} out of range (max {max})")]
    StingerSlotOutOfRange { slot: usize, max: usize },
    #[error("rtpc slot {slot} out of range (max {max})")]
    RtpcSlotOutOfRange { slot: usize, max: usize },
    #[error("stereo buffer length mismatch: left={left_len}, right={right_len}")]
    ChannelLengthMismatch { left_len: usize, right_len: usize },
    #[error("audio buffer must not be empty")]
    EmptyAudioBuffer,
    #[error(
        "invalid segment cues: entry={entry_sample}, exit={exit_sample}, total={total_samples}"
    )]
    InvalidSegmentCues {
        entry_sample: u64,
        exit_sample: u64,
        total_samples: u64,
    },
    #[error("invalid rtpc curve points: {reason}")]
    InvalidCurvePoints { reason: &'static str },
    #[error("invalid parameter '{name}': {value}")]
    InvalidParameterValue { name: &'static str, value: f32 },
    #[error("invalid render length: {frames} frames")]
    InvalidRenderLength { frames: usize },
    #[error("rt command queue capacity exceeded (max {capacity})")]
    CommandQueueFull { capacity: usize },
}
