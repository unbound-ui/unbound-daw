pub mod copy;
pub mod state;
pub mod types;
pub mod view;

#[cfg(test)]
mod tests;

pub use state::TrackBatchPanelState;
pub use types::{
    KEY_TRACK_BATCH_BODY, KEY_TRACK_BATCH_GRADIENT_CANVAS, KEY_TRACK_BATCH_HEADER,
    KEY_TRACK_BATCH_PAN_CANVAS, KEY_TRACK_BATCH_ROOT, KEY_TRACK_BATCH_STATUS_BAR,
    KEY_TRACK_BATCH_TAB_ROW, TrackBatchAction, TrackBatchTab, TrackBatchViewportMetrics,
};
pub use view::{
    build_gradient_preview_commands, build_pan_spread_commands, build_track_batch_panel,
};
