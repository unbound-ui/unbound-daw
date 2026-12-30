pub mod copy;
pub mod render;
pub mod spectrum_canvas;
pub mod state;
pub mod theme_bridge;
pub mod transfer_thd_canvas;

#[cfg(test)]
mod tests;

pub use render::{
    ExciterCanvasHarnessApp, ExciterCanvasLayout, ExciterCanvasRenderStats,
    build_exciter_canvas_commands, build_exciter_canvas_commands_with_stats,
    build_multiband_exciter_canvas_view, hit_test_exciter_canvas,
};
pub use state::{
    EXCITER_CANVAS_BAND_COUNT, EXCITER_CANVAS_CURVE_POINTS, EXCITER_CANVAS_HARMONIC_BINS,
    EXCITER_CANVAS_SPECTRUM_BINS, EXCITER_CANVAS_SPLIT_COUNT, ExciterBandOverlayState,
    ExciterCanvasAction, ExciterCanvasViewState, W4_MAX_PRIMITIVES, apply_exciter_canvas_action,
};
pub use theme_bridge::ExciterCanvasColors;
