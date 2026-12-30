use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Error)]
pub enum ModFxPlannerError {
    #[error("invalid bpm: {0}")]
    InvalidBpm(f64),
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(u32),
    #[error("invalid active tap count: {0} (expected 1..=16)")]
    InvalidActiveTapCount(u8),
    #[error("non-finite parameter: {0}")]
    NonFiniteParameter(&'static str),
    #[error("invalid tap delay at index {index}: {delay_ms} ms")]
    InvalidTapDelay { index: usize, delay_ms: f32 },
    #[error(
        "invalid tap filter cutoff order at index {index}: low_cut={low_cut_hz} Hz, high_cut={high_cut_hz} Hz"
    )]
    InvalidTapFilterOrder {
        index: usize,
        low_cut_hz: f32,
        high_cut_hz: f32,
    },
    #[error("invalid BBD stage count: {0} (expected 512, 1024, 2048, or 4096)")]
    InvalidBbdStages(u16),
    #[error(
        "invalid phaser stage count at mod stage {stage}: {phaser_stages} (expected 4, 6, 8, 10, or 12)"
    )]
    InvalidPhaserStages { stage: usize, phaser_stages: u8 },
}
