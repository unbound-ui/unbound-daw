pub mod copy;
pub mod drawbar_bank_canvas;
pub mod render;
pub mod rotary_cabinet_canvas;
pub mod state;
pub mod theme_bridge;
pub mod tube_crossover_canvas;

#[cfg(test)]
mod tests;

pub use render::{
    OrganCanvasHarnessApp, OrganCanvasLayout, OrganCanvasRenderStats, build_organ_canvas_commands,
    build_organ_canvas_commands_with_stats, build_organ_drawbar_rotary_canvas_view,
    hit_test_organ_canvas,
};
pub use state::{
    ORGAN_CANVAS_CURVE_POINTS, ORGAN_CANVAS_DRAWBAR_COUNT, OrganCanvasAction,
    OrganCanvasRotarySpeed, OrganCanvasViewState, W4_MAX_PRIMITIVES, apply_organ_canvas_action,
};
pub use theme_bridge::OrganCanvasColors;
