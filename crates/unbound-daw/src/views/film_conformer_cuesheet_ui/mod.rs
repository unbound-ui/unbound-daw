pub mod conformer_table;
pub mod copy;
pub mod cuesheet_panel;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use conformer_table::{
    ConformerTableLayoutMetrics, build_conformer_table_draw_commands, hit_test_conformer_table,
};
pub use copy::{
    UI_COPY_CATALOG, compliance_status_label_zh, format_bpm_readout, format_deviation_ms,
    format_downbeat_ratio, format_frame_rate_badge, format_score_percent, usage_label_zh,
};
pub use cuesheet_panel::{
    CuesheetPanelLayoutMetrics, build_cuesheet_panel_draw_commands, hit_test_cuesheet_panel,
};
pub use render::{
    KEY_FILM_CONFORMER_FOOTER, KEY_FILM_CONFORMER_HEADER, KEY_FILM_CONFORMER_ROOT,
    KEY_FILM_CONFORMER_TABLE, KEY_FILM_CUESHEET_PANEL, build_film_conformer_cuesheet_view,
    count_film_conformer_cuesheet_primitives, hit_test_film_conformer_cuesheet_panel,
};
pub use state::{
    ComplianceCheckItem, ComplianceSeverity, ConformerCandidateRowVm, CueSheetRowVm,
    ExportFormatKind, FILM_CONFORMER_CUESHEET_MAX_PRIMITIVES, FILM_STUDIO_COMBINED_MAX_PRIMITIVES,
    FILM_TIMELINE_BUDGET_RESERVE, FilmConformerCuesheetState, FilmConformerPanelAction,
    FilmConformerRenderStats, MAX_CONFORMER_TABLE_PRIMITIVES, MAX_CUESHEET_PANEL_PRIMITIVES,
    MAX_PREVIEW_LINES, MAX_VISIBLE_CANDIDATES, MAX_VISIBLE_CUES,
};
pub use theme_bridge::FilmConformerCuesheetColors;
