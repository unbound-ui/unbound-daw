pub mod codec;
pub mod engine;
pub mod error;
pub mod types;

#[cfg(test)]
mod tests;

pub use error::RippleEditError;
pub use types::{
    MAX_RIPPLE_CLIPS_PER_TRACK, MAX_UNDO_JOURNAL_ENTRIES, RIPPLE_MODEL_SCHEMA_KEY, RippleClipDelta,
    RippleClipId, RippleClipRecord, RippleEditCommand, RippleGroupId, RippleModelState,
    RippleScope, RippleTrackId, RippleTrackState, RippleTransaction, SampleSpan,
};
