pub mod copy;
pub mod model;
pub mod render;
pub mod theme;

#[cfg(test)]
mod tests;

pub use copy::{
    UI_COPY_CATALOG, UiCopyEntry, copy_text, format_scene_label, format_track_label, state_label,
};
pub use model::{
    CellPlaybackState, SCENE_GRID_MAX_DRAW_PRIMITIVES, SCENE_GRID_VISIBLE_SCENE_CAP,
    SCENE_GRID_VISIBLE_TRACK_CAP, SceneGridCellView, SceneGridRenderReport, SceneGridSnapshot,
    SceneGridUiError, canonical_state_key, clamp_countdown, classify_cell_state,
    track_indicator_counts,
};
pub use render::{build_scene_grid_draw_commands, render_scene_grid_metrics};
pub use theme::{ALL_DAW_THEMES, SceneGridThemeTokens, all_theme_tokens};
