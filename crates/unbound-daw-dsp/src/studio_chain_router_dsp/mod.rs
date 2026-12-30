pub mod processor;
pub mod types;

#[cfg(test)]
mod tests;

pub use processor::{
    StudioChainRouterDsp, crossfade_curve_raised_cosine, db_to_linear, linear_to_db,
    offline_render_router_reference,
};
pub use types::{
    ActiveSnapshotSlot, BypassMode, DEFAULT_CROSSFADE_FRAMES, DEFAULT_LOUDNESS_MAX_GAIN_DB,
    DEFAULT_LOUDNESS_MIN_GAIN_DB, DEFAULT_LOUDNESS_TAU_MS, DEFAULT_SAMPLE_RATE_HZ,
    MAX_CROSSFADE_FRAMES, MAX_SNAPSHOT_PARAMS, MIN_CROSSFADE_FRAMES, RouterConfig, RouterError,
    RouterTelemetry, SnapshotBank, SnapshotSlotParams, sanitize_sample,
};
