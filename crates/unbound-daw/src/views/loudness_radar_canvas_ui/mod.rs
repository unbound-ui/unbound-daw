pub mod copy;
pub mod history_chart;
pub mod radar_canvas;
pub mod readout_panel;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_LOUDNESS_RADAR_CANVAS, KEY_LOUDNESS_RADAR_ROOT, build_loudness_radar_canvas_commands,
    build_loudness_radar_canvas_commands_with_stats, build_loudness_radar_canvas_view,
    handle_pointer_event,
};
pub use state::{
    CHROME_MAX_PRIMITIVES, HISTORY_CHART_MAX_PRIMITIVES, LOUDNESS_RADAR_CANVAS_MAX_PRIMITIVES,
    LoudnessHistorySample, LoudnessRadarCanvasAction, LoudnessRadarCanvasLayout,
    LoudnessRadarCanvasRenderStats, LoudnessRadarCanvasState, LoudnessRadarRingSlice,
    LoudnessReadoutSnapshot, LoudnessTargetPreset, PointerPhase, RADAR_CANVAS_MAX_PRIMITIVES,
    READOUT_PANEL_MAX_PRIMITIVES, RadarSweepSpeed, apply_radar_action,
};
pub use theme_bridge::LoudnessRadarColors;
