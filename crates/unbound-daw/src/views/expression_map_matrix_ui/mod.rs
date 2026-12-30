pub mod copy;
pub mod render;
pub mod state;
pub mod theme;

#[cfg(test)]
mod tests;

pub use copy::{
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, UI_COPY_CATALOG, format_cc_percent,
    format_lookahead_readout, format_midi_note_name, format_smooth_ms,
};
pub use render::{
    KEY_EXPMAP_MATRIX_CANVAS, KEY_EXPMAP_MATRIX_FOOTER, KEY_EXPMAP_MATRIX_HEADER,
    KEY_EXPMAP_MATRIX_ROOT, MatrixWorkspaceLayout, build_expression_map_matrix_draw_commands,
    build_expression_map_matrix_view, count_expression_map_matrix_primitives,
    hit_test_expression_map_matrix,
};
pub use state::{
    ArticulationModeKind, EXPMAP_LANE_BUDGET_RESERVE, EXPMAP_MATRIX_MAX_PRIMITIVES,
    EXPMAP_STUDIO_COMBINED_MAX_PRIMITIVES, ExpressionMapMatrixAction, ExpressionMapMatrixState,
    ExpressionMapPresetItem, ExpressionMapRenderStats, LiveRemoteTelemetry, LookaheadUnitKind,
    MAX_MUTEX_GROUPS, MatrixArticulationSlot, MatrixTriggerAction, MutexGroupSpec,
    OrchestralSectionKind, ParsedExpressionMapXml, fnv1a_64_bytes, parse_expressionmap_xml,
};
pub use theme::ExpressionMapMatrixColors;
