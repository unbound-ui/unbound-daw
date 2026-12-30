pub mod cache;
pub mod copy;
pub mod dirty_region;
pub mod fingerprint;
pub mod layer;
pub mod preview;

#[cfg(test)]
mod tests;

pub use cache::{
    DEFAULT_MAX_CACHED_CANVASES, DEFAULT_MAX_TOTAL_COMMANDS, FrameResolveOutcome, LayerCacheStats,
    LayeredCacheConfig, LayeredDrawCache,
};
pub use copy::UI_COPY_CATALOG;
pub use dirty_region::{DirtyRegionSet, MAX_DIRTY_RECTS};
pub use fingerprint::{
    CacheFingerprint, CacheFingerprintInput, canonical_zoom_bits, quantize_dimension,
    quantize_scale, quantize_scroll,
};
pub use layer::{CachedCanvasLayers, CanvasLayerId, CanvasLayerMask};
pub use preview::{LayerCachePreviewState, build_layer_cache_preview_view};
