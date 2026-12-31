pub mod copy;
pub mod layout;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{
    COPY_ACC_CONFORM_TABLE, COPY_ACC_MARKER_PANEL, COPY_ACC_PANEL_ROOT, COPY_ALIGNED_BADGE,
    COPY_BTN_CONFIRM, COPY_BTN_CONFIRMED, COPY_BTN_DRY_RUN_EXPORT, COPY_COL_CHANGE, COPY_COL_CLIP,
    COPY_COL_CONFIRM, COPY_COL_EVENT_NO, COPY_COL_LAYER, COPY_COL_REC_TC, COPY_COL_SRC_TC,
    COPY_COL_TC, COPY_COL_UCS, COPY_DRY_RUN_BLOCKED, COPY_DRY_RUN_READY, COPY_EMPTY_CONFORM,
    COPY_EMPTY_MARKERS, COPY_FILTER_ALL, COPY_FILTER_CLOTH, COPY_FILTER_FOOTSTEPS,
    COPY_FILTER_IMPACTS, COPY_FILTER_PROPS, COPY_FILTER_UNCONFIRMED, COPY_FOOTER_HINT,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_SECTION_CONFORM, COPY_SECTION_MARKERS,
    COPY_SECTION_STRIP, COPY_UNALIGNED_BADGE, UI_COPY_CATALOG, format_alignment_summary_zh,
    format_marker_count_zh, format_overflow_zh, marker_filter_label_zh,
};
pub use layout::{
    EdlFoleyColors, EdlFoleyLayoutMetrics, MAX_STRIP_MARKERS, MAX_VISIBLE_CONFORM_ROWS,
    MAX_VISIBLE_MARKER_ROWS, build_edl_foley_draw_commands, build_edl_foley_layout_budget,
    build_edl_foley_marker_view, hit_test_edl_foley_panel,
};
pub use state::{
    ConformRowSummary, EDL_FOLEY_MARKER_PRIMITIVE_BUDGET, EdlFoleyBudgetReport,
    EdlFoleyPanelAction, EdlFoleyPanelSnapshot, FoleyMarkerRowSummary, MarkerFilterKind,
    aligned_conform_count, apply_edl_foley_action, confirmed_marker_count, filtered_markers,
    unaligned_conform_count,
};
