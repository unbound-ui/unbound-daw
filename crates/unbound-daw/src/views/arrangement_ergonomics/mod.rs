pub mod canvas;
pub mod copy;
pub mod panel;
pub mod state;
pub mod types;

#[cfg(test)]
mod tests;

pub use canvas::{
    MAX_ARRANGEMENT_CANVAS_PRIMITIVES, build_arranger_chain_commands,
    build_crossfade_curve_commands, build_ripple_timeline_commands,
};
pub use copy::{
    COPY_ACC_CHAIN_CANVAS, COPY_ACC_CROSSFADE_CANVAS, COPY_ACC_RIPPLE_CANVAS, COPY_ACC_ROOT,
    COPY_BTN_APPLY_AUTO_FADE, COPY_BTN_BIAS_CENTER, COPY_BTN_BIAS_LEFT, COPY_BTN_BIAS_RIGHT,
    COPY_BTN_CHAIN_MUTE, COPY_BTN_CHAIN_UNMUTE, COPY_BTN_FLATTEN_CHAIN, COPY_BTN_MICRO_FADE,
    COPY_BTN_MOVE_DOWN, COPY_BTN_MOVE_UP, COPY_BTN_REDO, COPY_BTN_REPEAT_DEC, COPY_BTN_REPEAT_INC,
    COPY_BTN_RIPPLE_DELETE, COPY_BTN_RIPPLE_INSERT, COPY_BTN_THEME_DARK, COPY_BTN_THEME_LIGHT,
    COPY_BTN_TRACK_LOCK, COPY_BTN_TRACK_UNLOCK, COPY_BTN_UNDO, COPY_CHAIN_EMPTY,
    COPY_CHAIN_SUBTITLE, COPY_CHAIN_TITLE, COPY_CROSSFADE_CLICK_FREE, COPY_CROSSFADE_SUBTITLE,
    COPY_CROSSFADE_TITLE, COPY_CURVE_EQUAL_POWER, COPY_CURVE_LINEAR, COPY_CURVE_S_CURVE,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_RIPPLE_MODE_ALL, COPY_RIPPLE_MODE_OFF,
    COPY_RIPPLE_MODE_SINGLE, COPY_RIPPLE_SUBTITLE, COPY_RIPPLE_TITLE, COPY_STATUS_AUTO_FADE_DONE,
    COPY_STATUS_FLATTEN_DONE, COPY_STATUS_MICRO_FADE_DONE, COPY_STATUS_READY,
    COPY_STATUS_REDO_DONE, COPY_STATUS_RIPPLE_DONE, COPY_STATUS_UNDO_DONE, COPY_TAB_CHAIN,
    COPY_TAB_CROSSFADE, COPY_TAB_RIPPLE, UI_COPY_CATALOG, crossfade_curve_label,
    format_chain_summary, format_crossfade_summary, format_ripple_summary, ripple_mode_label,
    section_kind_label,
};
pub use panel::build_arrangement_ergonomics_panel;
pub use state::{ArrangementErgonomicsViewState, sample_demo_workspace};
pub use types::{
    ArrangementErgonomicsAction, ArrangementErgonomicsTab, ArrangementErgonomicsViewportMetrics,
    KEY_AE_CHAIN_CANVAS, KEY_AE_CROSSFADE_CANVAS, KEY_AE_HEADER, KEY_AE_RIPPLE_CANVAS, KEY_AE_ROOT,
    KEY_AE_TAB_CHAIN, KEY_AE_TAB_CROSSFADE, KEY_AE_TAB_RIPPLE, arrangement_ergonomics_key,
    indexed_arrangement_ergonomics_key,
};
