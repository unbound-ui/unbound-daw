pub mod copy;
pub mod filter_phase_panel;
pub mod render;
pub mod state;
pub mod tap_timeline;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use render::{
    MultiTapDelayCanvasHarnessApp, MultiTapDelayCanvasLayout, MultiTapDelayCanvasRenderStats,
    build_multitap_delay_canvas_view, hit_test_multitap_delay_canvas, render_multitap_delay_canvas,
    render_multitap_delay_canvas_with_stats,
};
pub use state::{
    CanvasRhythmPreset, CanvasTapNodeState, CanvasTimeDisplayMode, DelayCanvasIntent,
    KEY_MODFX_CANVAS_DRAW, KEY_MODFX_CANVAS_ROOT, MODFX_CANVAS_FREQ_BINS,
    MODFX_CANVAS_LISSAJOUS_POINTS, MODFX_CANVAS_MAX_PRIMITIVES, MODFX_CANVAS_TAP_COUNT,
    MultiTapDelayCanvasState, apply_multitap_delay_canvas_intent, build_rhythm_taps,
};
pub use theme_bridge::DelayCanvasColors;
