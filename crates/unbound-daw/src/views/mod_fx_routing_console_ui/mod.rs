pub mod color_section;
pub mod copy;
pub mod ducking_preset_bar;
pub mod mod_routing_matrix;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use render::{
    KEY_MODFX_CONSOLE_CANVAS, KEY_MODFX_CONSOLE_ROOT, ModFxConsoleHarnessApp,
    ModFxConsoleRenderStats, build_mod_fx_routing_console_view, hit_test_mod_fx_routing_console,
    render_mod_fx_routing_console, render_mod_fx_routing_console_with_stats,
};
pub use state::{
    ConsoleColorMode, ConsoleDuckingState, ConsoleModInsertion, ConsoleModKind,
    ConsoleModStageState, MODFX_COMBINED_BUDGET_CAP, MODFX_CONSOLE_MAX_PRIMITIVES,
    MODFX_CONSOLE_MOD_STAGES, MODFX_CONSOLE_PRESET_CATEGORIES, MODFX_CONSOLE_PRESET_COUNT,
    ModConsoleIntent, ModFxConsoleLayout, ModFxRoutingConsoleState, apply_mod_console_intent,
};
pub use theme_bridge::ModFxThemeColors;
