pub mod copy;
pub mod metronome;
pub mod state;
pub mod status_bar;
pub mod tap_tempo;
pub mod timecode;
pub mod transport_bar;

#[cfg(test)]
mod tests;

use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::{DARK_STUDIO_TOKENS, LIGHT_STUDIO_TOKENS, StudioThemeTokens};

pub(crate) const fn transport_theme_tokens(dark: bool) -> &'static StudioThemeTokens {
    if dark {
        &DARK_STUDIO_TOKENS
    } else {
        &LIGHT_STUDIO_TOKENS
    }
}

pub(crate) const fn transparent_draw2d(tokens: &StudioThemeTokens) -> Draw2dColor {
    tokens.surface.canvas.with_alpha(0).to_draw2d()
}

pub use copy::UI_COPY_CATALOG;
pub use metronome::{
    CountInBars, DEFAULT_METRONOME_VOLUME_PERCENT, METRONOME_VOLUME_STEP_PERCENT,
    MetronomeBeatKind, MetronomeState, build_metronome_control_strip, build_metronome_led_commands,
};
pub use state::{
    DEFAULT_STUDIO_BUFFER_FRAMES, KEY_STUDIO_BPM_DOWN_BTN, KEY_STUDIO_BPM_UP_BTN,
    KEY_STUDIO_COUNT_IN_BTN, KEY_STUDIO_LCD_CANVAS, KEY_STUDIO_LCD_GROUP,
    KEY_STUDIO_LCD_TOGGLE_BTN, KEY_STUDIO_LOOP_BTN, KEY_STUDIO_METRONOME_GROUP,
    KEY_STUDIO_METRONOME_LED_CANVAS, KEY_STUDIO_METRONOME_TOGGLE_BTN,
    KEY_STUDIO_METRONOME_VOL_DOWN_BTN, KEY_STUDIO_METRONOME_VOL_SLIDER,
    KEY_STUDIO_METRONOME_VOL_UP_BTN, KEY_STUDIO_PLAY_BTN, KEY_STUDIO_PLAYBACK_GROUP,
    KEY_STUDIO_RECORD_BTN, KEY_STUDIO_RETURN_ZERO_BTN, KEY_STUDIO_STATUS_AUDIO_CAPSULE,
    KEY_STUDIO_STATUS_BAR, KEY_STUDIO_STATUS_CMD_PALETTE_BTN, KEY_STUDIO_STATUS_LOAD_CANVAS,
    KEY_STUDIO_STATUS_PERF_BTN, KEY_STUDIO_STATUS_SR_CAPSULE, KEY_STUDIO_STATUS_VOICE_CAPSULE,
    KEY_STUDIO_STOP_BTN, KEY_STUDIO_TAP_APPLY_BTN, KEY_STUDIO_TAP_RESET_BTN,
    KEY_STUDIO_TAP_TEMPO_BTN, KEY_STUDIO_TEMPO_GROUP, KEY_STUDIO_TRANSPORT_BAR,
    LOAD_CRITICAL_THRESHOLD_PERCENT, LOAD_WARNING_THRESHOLD_PERCENT, LoadAlertTier,
    STUDIO_NARROW_VIEWPORT_PX, StudioStatusBarProps, StudioTransportAction, StudioTransportProps,
    StudioTransportState, studio_transport_key,
};
pub use status_bar::{
    StudioStatusBarLayoutSpec, build_load_capsule_commands, build_studio_status_bar,
    classify_load_alert, load_tier_label,
};
pub use tap_tempo::{
    TAP_TEMPO_MAX_BPM_MILLI, TAP_TEMPO_MIN_BPM_MILLI, TAP_TEMPO_TIMEOUT_MS,
    TAP_TEMPO_WINDOW_CAPACITY, TapTempoEngine,
};
pub use timecode::{
    DualTimecodeReadout, MusicalTimecode, PhysicalTimecode, TimebaseDisplayPriority,
    build_dual_timecode_lcd_commands,
};
pub use transport_bar::{StudioTransportLayoutSpec, build_studio_transport_bar};
