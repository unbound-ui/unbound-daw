pub mod cache;
pub mod scheduler;
pub mod watermark;

#[cfg(test)]
mod tests;

pub const STREAM_BLOCK_FRAMES: usize = 4096;
pub const STREAM_STEREO_CHANNELS: usize = 2;
pub const STREAM_BLOCK_BYTES_STEREO_F32: usize =
    STREAM_BLOCK_FRAMES * STREAM_STEREO_CHANNELS * core::mem::size_of::<f32>();
pub const DEFAULT_SOFT_WATERMARK_BYTES: usize = 192 * 1024 * 1024;
pub const DEFAULT_HARD_WATERMARK_BYTES: usize = 256 * 1024 * 1024;
pub const MAX_CONCURRENT_TRACK_STREAMS: usize = 128;
pub const DEFAULT_LOOKAHEAD_BLOCKS: u64 = 4;
pub const DEFAULT_PREROLL_BLOCKS: u64 = 2;

pub use cache::{
    BoundedBlockCache, CacheInsertOutcome, CacheLookupOutcome, CacheMetrics, StreamBlockEntry,
    StreamBlockKey,
};
pub use scheduler::{
    PrefetchPriority, PrefetchRequest, PrefetchWindowPolicy, PrefetchWindowScheduler,
    TrackStreamCursor,
};
pub use watermark::{
    DiskStreamCacheError, EvictionSummary, MemoryWatermarkGuard, MemoryWatermarkPolicy,
    WatermarkLevel,
};
