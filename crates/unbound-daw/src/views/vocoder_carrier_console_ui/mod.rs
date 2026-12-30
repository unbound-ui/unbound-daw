pub mod carrier_knobs;
pub mod copy;
pub mod preset_mode_bar;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use render::{
    KEY_VOCODER_CONSOLE_CANVAS, KEY_VOCODER_CONSOLE_ROOT, VocoderConsoleHarnessApp,
    VocoderConsoleRenderStats, build_vocoder_console_commands,
    build_vocoder_console_commands_with_stats, build_vocoder_console_view,
    hit_test_vocoder_console,
};
pub use state::{
    CONSOLE_BAND_PRESET_COUNT, CONSOLE_CARRIER_COUNT, CONSOLE_CATEGORY_COUNT, CONSOLE_KNOB_COUNT,
    CONSOLE_MODE_COUNT, CONSOLE_OCTAVE_COUNT, CONSOLE_PRESET_COUNT, CONSOLE_SIBILANCE_COUNT,
    VocoderConsoleAction, VocoderConsoleLayout, VocoderConsoleViewState, VocoderKnobKind,
    W4_W5_COMBINED_BUDGET, W5_MAX_PRIMITIVES, apply_vocoder_console_action,
    knob_double_click_reset_action, knob_drag_action,
};
pub use theme_bridge::VocoderConsoleThemeColors;
