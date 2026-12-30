pub mod copy;
pub mod lock_guard;
pub mod render;
pub mod setlist;
pub mod state;
pub mod types;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use lock_guard::{StageLockGuard, UNLOCK_HOLD_DURATION_MS, UNLOCK_HOLD_TOLERANCE_MS};
pub use render::{
    StageModeHarnessApp, build_hud_canvas_commands, build_macro_card_canvas_commands,
    build_master_meter_canvas_commands, build_stage_mode_view,
};
pub use setlist::{
    MAX_SETLIST_SONGS, SetlistSong, SetlistState, SongPreloadState, StageSceneEntry,
};
pub use state::{StageModeState, default_stage_macros};
pub use types::{
    DestructiveStageCommand, KEY_STAGE_BODY_ROW, KEY_STAGE_CENTER_COLUMN, KEY_STAGE_HUD_CANVAS,
    KEY_STAGE_LOCK_BTN, KEY_STAGE_MACRO_DECK, KEY_STAGE_METER_CANVAS, KEY_STAGE_METER_PANEL,
    KEY_STAGE_PANIC_BTN, KEY_STAGE_ROOT, KEY_STAGE_SAFETY_BAR, KEY_STAGE_SCENE_BTN_BASE,
    KEY_STAGE_SCENES_ROW, KEY_STAGE_SETLIST_PANEL, STAGE_MACRO_COUNT, STAGE_MAX_FRAME_PRIMITIVES,
    STAGE_MIN_SCENE_HIT_PX, StageCommandOutcome, StageCpuAlertLevel, StageMacroSlot,
    StageMeterSnapshot, StageModeAction, StagePalette, StageTransportReadout, StageViewportMetrics,
    StageVisualTheme, indexed_stage_key, stage_key,
};
