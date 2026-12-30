pub mod copy;
pub mod preset_ab_bar;
pub mod render;
pub mod state;
pub mod theme_bridge;
pub mod topology_knobs;

#[cfg(test)]
mod tests;

pub use render::{
    KEY_SATURATOR_CONSOLE_CANVAS, KEY_SATURATOR_CONSOLE_ROOT, SaturatorConsoleHarnessApp,
    SaturatorConsoleRenderStats, build_saturator_console_commands,
    build_saturator_console_commands_with_stats, build_saturator_console_view,
    hit_test_saturator_console,
};
pub use state::{
    CONSOLE_BAND_COUNT, CONSOLE_CATEGORY_COUNT, CONSOLE_KNOB_COUNT, CONSOLE_PRESET_COUNT,
    CONSOLE_TOPOLOGY_COUNT, ConsoleBandControlState, ConsoleKnobKind, SaturatorConsoleAction,
    SaturatorConsoleLayout, SaturatorConsoleViewState, W4_W5_COMBINED_BUDGET, W5_MAX_PRIMITIVES,
    apply_saturator_console_action, knob_double_click_reset_action, knob_drag_action,
};
pub use theme_bridge::SaturatorConsoleThemeColors;
