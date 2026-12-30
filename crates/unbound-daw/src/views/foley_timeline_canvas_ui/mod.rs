pub mod composite_preview;
pub mod copy;
pub mod layer_lanes;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub const FOLEY_TIMELINE_CANVAS_MAX_PRIMITIVES: usize = 1350;

pub use crate::views::foley_timeline_canvas_ui::copy::UI_COPY_CATALOG;
pub use crate::views::foley_timeline_canvas_ui::render::{
    KEY_FOLEY_TIMELINE_CANVAS, KEY_FOLEY_TIMELINE_ROOT, build_foley_timeline_canvas_draw_commands,
    build_foley_timeline_canvas_view, hit_test_foley_timeline_canvas,
};
pub use crate::views::foley_timeline_canvas_ui::state::{
    FOLEY_COMPOSITE_PEAK_COUNT, FOLEY_LAYER_COUNT, FOLEY_MAX_DURATION_MS, FOLEY_MIN_DURATION_MS,
    FOLEY_OFFSET_MAX_MS, FOLEY_OFFSET_MIN_MS, FOLEY_SNAP_THRESHOLD_MS, FOLEY_WAVEFORM_PEAK_COUNT,
    FoleyLaneGeometry, FoleyLayerDragHandle, FoleyLayerLaneVm, FoleyTimelineCanvasAction,
    FoleyTimelineCanvasState, FoleyTimelineLayoutMetrics, FoleyTimelineRenderStats,
};
pub use crate::views::foley_timeline_canvas_ui::theme_bridge::FoleyTimelineColors;
