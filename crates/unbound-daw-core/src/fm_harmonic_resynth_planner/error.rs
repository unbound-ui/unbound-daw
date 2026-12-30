use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum FmHarmonicResynthError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(u32),
    #[error("empty patch id")]
    EmptyPatchId,
    #[error("empty patch name")]
    EmptyPatchName,
    #[error("empty patch category")]
    EmptyPatchCategory,
    #[error("non-finite parameter in field: {0}")]
    NonFiniteParameter(&'static str),
    #[error("invalid mseg point count {count} on channel {channel}")]
    InvalidMsegPointCount { channel: usize, count: u8 },
}
