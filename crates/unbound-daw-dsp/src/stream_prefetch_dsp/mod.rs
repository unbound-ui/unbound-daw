pub mod adapter;
pub mod ring;

#[cfg(test)]
mod tests;

pub const DEFAULT_PREFETCH_RING_SLOTS: usize = 8;
pub const DEFAULT_PREROLL_SLOT_COUNT: usize = 16;
pub const DEFAULT_CROSSFADE_FRAMES: usize = 32;
pub const DEFAULT_UNDERRUN_FADE_FRAMES: usize = 32;

pub use adapter::{
    RtStreamAdapterConfig, RtStreamPrefetchAdapter, RtStreamReadReport, SeekOutcome,
    StreamAdapterError,
};
pub use ring::{PreallocatedBlockRing, PreallocatedStereoBlock, PrerollBank};
