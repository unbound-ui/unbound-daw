pub mod codec;
pub mod error;
pub mod types;

pub use error::LiveLoopGridError;
pub use types::{
    FollowActionKind, FollowActionRule, LIVELOOP_GRID_EXTRA_FIELD_KEY,
    LIVELOOP_GRID_SCHEMA_VERSION, LIVELOOP_MAX_FOLLOW_CHAIN, LIVELOOP_MAX_SCENES,
    LIVELOOP_MAX_TRACKS, LiveLoopWorkstation, LoopClipSlot, LoopClipState, LoopQuantizeGrid,
    LoopSceneSpec, LoopTrackSpec,
};

#[cfg(test)]
mod tests;
