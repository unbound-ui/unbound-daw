pub mod copy;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use render::{
    KEY_VOCAL_CONSOLE_CANVAS, KEY_VOCAL_CONSOLE_ROOT, VocalHarmonyConsoleHarnessApp,
    VocalHarmonyConsoleRenderStats, build_vocal_harmony_console_view, hit_test_console_pointer,
    render_vocal_harmony_console, render_vocal_harmony_console_with_stats,
};
pub use state::{
    AlignAuditionMode, ConsoleScalePreset, ConsoleVoiceStripState, MultitrackAlignPanelState,
    VOCAL_CONSOLE_MAX_PRIMITIVES, VOCAL_CONSOLE_VOICE_COUNT, VocalHarmonyConsoleAction,
    VocalHarmonyConsoleLayout, VocalHarmonyConsoleState, apply_console_action,
};
pub use theme_bridge::VocalHarmonyConsoleColors;
