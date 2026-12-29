pub mod copy;
pub mod render;
pub mod state;
pub mod types;

#[cfg(test)]
mod tests;

pub use copy::{
    COPY_ARRANGER_TITLE, UI_COPY_CATALOG, format_bar_length_label, format_section_block_label,
    format_section_count_badge, section_kind_label,
};
pub use render::{build_arranger_track_draw_commands, build_arranger_track_panel};
pub use state::{
    ArrangerTrackViewState, apply_arranger_track_action, cancel_pointer_drag, commit_pointer_drag,
};
pub use types::{
    ARRANGER_BLOCK_INSET_Y_PX, ARRANGER_EDGE_HANDLE_PX, ARRANGER_LANE_HEIGHT_PX,
    ARRANGER_MIN_BLOCK_WIDTH_PX, ArrangerDragState, ArrangerHitTarget, ArrangerLaneViewport,
    ArrangerTrackAction, KEY_ARRANGER_ADD_BTN, KEY_ARRANGER_CONTEXT_STRIP,
    KEY_ARRANGER_CYCLE_KIND_BTN, KEY_ARRANGER_DELETE_BTN, KEY_ARRANGER_DUPLICATE_BTN,
    KEY_ARRANGER_LOOP_BTN, KEY_ARRANGER_REDO_BTN, KEY_ARRANGER_TRACK_CANVAS,
    KEY_ARRANGER_TRACK_HEADER, KEY_ARRANGER_TRACK_PANEL, KEY_ARRANGER_UNDO_BTN,
    compute_reorder_preview, hit_test_arranger_lane, section_block_x_bounds,
    section_palette_accent, section_palette_fill,
};
