pub mod copy;
pub mod model_preset_bar;
pub mod render;
pub mod state;
pub mod theme_bridge;
pub mod voicing_knobs;

#[cfg(test)]
mod tests;

pub use model_preset_bar::{MODEL_PRESET_BAR_MAX_PRIMITIVES, SWITCH_TREMOLO_BAR_MAX_PRIMITIVES};
pub use render::{
    EpnoConsoleHarnessApp, EpnoConsoleRenderStats, KEY_EPNO_CONSOLE_CANVAS, KEY_EPNO_CONSOLE_ROOT,
    build_epno_voicing_console_commands, build_epno_voicing_console_commands_with_stats,
    build_epno_voicing_console_view, hit_test_epno_voicing_console,
};
pub use state::{
    EPNO_CATEGORY_COUNT, EPNO_KNOB_COUNT, EPNO_MODEL_COUNT, EPNO_PICKUP_SWITCH_COUNT,
    EPNO_PRESET_COUNT, EPNO_TREMOLO_MODE_COUNT, EPNO_W4_PRIMITIVE_BUDGET,
    EPNO_W4_W5_COMBINED_BUDGET, EPNO_W5_PRIMITIVE_BUDGET, EpnoAbSlot, EpnoConsoleIntent,
    EpnoConsoleLayout, EpnoConsolePresetItem, EpnoConsoleState, EpnoKnobId, EpnoModelKind,
    EpnoPickupSwitchMode, EpnoTremoloMode, EpnoVoicingSlotState, apply_epno_console_intent,
    commercial_epno_presets, knob_double_click_reset_intent, knob_drag_intent,
};
pub use theme_bridge::EpnoConsoleThemeColors;
pub use voicing_knobs::VOICING_KNOBS_MAX_PRIMITIVES;
