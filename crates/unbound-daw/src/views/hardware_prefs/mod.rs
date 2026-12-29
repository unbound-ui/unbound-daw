pub mod a11y;
pub mod copy;
pub mod state;
#[cfg(test)]
mod tests;
pub mod types;
pub mod view;

pub use a11y::{HardwarePrefsFocusRing, build_hardware_prefs_a11y_bar};
pub use copy::UI_COPY_CATALOG;
pub use state::{HardwarePrefsViewState, apply_hardware_prefs_action};
pub use types::{
    HardwarePrefsNavKey, HardwarePrefsViewAction, HardwarePrefsViewEvent,
    HardwarePrefsViewportMetrics, KEY_HW_PREFS_AUDIO_CARD, KEY_HW_PREFS_LATENCY_CANVAS,
    KEY_HW_PREFS_MIDI_CARD, KEY_HW_PREFS_REFRESH_BTN, KEY_HW_PREFS_RESET_BTN, KEY_HW_PREFS_ROOT,
    KEY_HW_PREFS_SAVE_BTN, KEY_HW_PREFS_TONE_CARD, KEY_HW_PREFS_TONE_METER_CANVAS,
    KEY_HW_PREFS_TONE_TRIGGER_BTN,
};
pub use view::{build_hardware_prefs_view, build_latency_bar_commands, build_tone_meter_commands};
