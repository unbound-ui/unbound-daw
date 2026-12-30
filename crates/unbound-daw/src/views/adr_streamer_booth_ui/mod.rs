pub mod copy;
pub mod layout;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{
    UI_COPY_CATALOG, beep_lamp_label_zh, beep_status_label_zh, format_lip_sync_offset_zh,
    format_progress_percent_zh, format_rating_label_zh, format_take_label_zh,
    lip_sync_status_label_zh,
};
pub use layout::{
    AdrBoothLayoutMetrics, build_streamer_draw_commands, build_streamer_draw_commands_for_state,
    build_streamer_layout_budget, hit_test_booth_action,
};
pub use state::{
    ADR_STREAMER_PRIMITIVE_BUDGET, AdrBoothAction, AdrBoothState, AdrBoothTheme,
    AdrBoothThemeColors, AdrDrawPrimitiveBudgetReport, AdrStreamerSnapshot, MAX_BEEP_INDEX,
    MAX_DIALOGUE_DISPLAY_CHARS, MAX_TAKE_RATING, STREAMER_TICK_COUNT, clamped_beep_index,
    clamped_progress, clamped_rating_from_snapshot, truncated_dialogue_line,
};
