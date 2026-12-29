pub mod copy;
pub mod metronome;
pub mod state;
pub mod status_bar;
pub mod tap_tempo;
pub mod timecode;
pub mod transport_bar;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use metronome::{
    BeatLedSnapshot, CountInBars, MetronomeState, build_metronome_led_commands,
    compute_beat_led_snapshot,
};
pub use state::{
    KEY_STUDIO_BPM_DOWN_BTN, KEY_STUDIO_BPM_UP_BTN, KEY_STUDIO_CMD_PALETTE_BTN,
    KEY_STUDIO_COUNT_IN_BTN, KEY_STUDIO_LCD_CANVAS, KEY_STUDIO_LCD_TOGGLE_BTN,
    KEY_STUDIO_LOAD_CANVAS, KEY_STUDIO_LOOP_BTN, KEY_STUDIO_METRONOME_BTN,
    KEY_STUDIO_METRONOME_LED_CANVAS, KEY_STUDIO_METRONOME_VOL_SLIDER, KEY_STUDIO_PERF_DETAIL_BTN,
    KEY_STUDIO_PLAY_BTN, KEY_STUDIO_RECORD_BTN, KEY_STUDIO_REDO_BTN, KEY_STUDIO_STATUS_BAR,
    KEY_STUDIO_STOP_BTN, KEY_STUDIO_TAP_COMMIT_BTN, KEY_STUDIO_TAP_RESET_BTN,
    KEY_STUDIO_TAP_TEMPO_BTN, KEY_STUDIO_TRANSPORT_BAR, KEY_STUDIO_UNDO_BTN,
    KEY_STUDIO_WORKSPACE_PREVIEW, StudioStatusBarProps, StudioTransportAction,
    StudioTransportEvent, StudioTransportProps, StudioTransportState, StudioViewportMetrics,
    apply_studio_transport_action, studio_transport_key,
};
pub use status_bar::{
    StatusLoadLevel, build_status_load_bar_commands, build_studio_status_bar,
    build_studio_workspace_preview, classify_status_load,
};
pub use tap_tempo::{
    TAP_MAX_BPM_MILLI, TAP_MAX_SAMPLES, TAP_MIN_BPM_MILLI, TAP_TIMEOUT_MS, TapTempoEngine,
    TapTempoUpdate,
};
pub use timecode::{
    DualTimebaseReadout, MusicalPosition, PhysicalTimecode, PrimaryTimebase, TimeSignatureSpec,
    compute_dual_timebase_readout, compute_musical_position, compute_physical_timecode,
    format_loop_bar_range, format_musical_position, format_physical_timecode,
};
pub use transport_bar::{
    LcdRenderSpec, build_lcd_draw_commands, build_studio_transport_bar,
};
