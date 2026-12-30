pub mod copy;
pub mod fader_console;
pub mod preset_bar;
pub mod render;
pub mod rt60_curve;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use fader_console::hit_test_fader_console;
pub use preset_bar::hit_test_preset_bar;
pub use render::{
    KEY_REVERB_DECAY_CONSOLE_CANVAS, KEY_REVERB_DECAY_CONSOLE_ROOT, ReverbDecayConsoleHarnessApp,
    ReverbDecayConsoleView, build_reverb_decay_console_commands, build_reverb_decay_console_view,
    hit_test_action,
};
pub use rt60_curve::{
    evaluate_rt60_curve_s, freq_to_x, hit_test_rt60_curve, rt60_to_y, x_to_freq, y_to_rt60,
};
pub use state::{
    AcousticIrPreset, BUILTIN_PRESET_COUNT, CROSSOVER_MIN_GAP_HZ, CompareSlot, ConsoleFaderId,
    FADER_CONSOLE_MAX_PRIMITIVES, FADER_COUNT, FLOORPLAN_BUDGET_PRIMITIVES,
    FOOTER_BAR_MAX_PRIMITIVES, MAX_REVERB_DECAY_CONSOLE_PRIMITIVES, PRESET_BAR_MAX_PRIMITIVES,
    RT60_CURVE_MAX_PRIMITIVES, RT60_MAX_HZ, RT60_MAX_S, RT60_MIN_HZ, RT60_MIN_S,
    ReverbDecayConsoleAction, ReverbDecayConsoleLayoutMetrics, ReverbDecayConsoleRenderStats,
    ReverbDecayConsoleState, ReverbDecayParams, ReverbDecaySlotSnapshot, Rt60DragHandle,
    SHIFT_FINE_SCALE, SPATIALREV_COMBINED_MAX_PRIMITIVES, apply_reverb_decay_console_action,
    builtin_presets, compute_fnv1a_64,
};
pub use theme_bridge::ReverbDecayConsoleColors;
