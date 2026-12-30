pub mod copy;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    GranularModMatrixHarnessApp, GranularModMatrixView, KEY_GRANULAR_MOD_MATRIX_CANVAS,
    KEY_GRANULAR_MOD_MATRIX_ROOT, build_granular_mod_matrix_commands,
    build_granular_mod_matrix_view, hit_test_action,
};
pub use state::{
    FOOTER_BAR_MAX_PRIMITIVES, GRANULAR_MOD_MATRIX_MAX_PRIMITIVES,
    GRANULAR_SYNTH_COMBINED_MAX_PRIMITIVES, GrainQuickSummary, GrainWindowKind,
    GranularModMatrixAction, GranularModMatrixLayoutMetrics, GranularModMatrixRenderStats,
    GranularModMatrixState, HEADER_BAR_MAX_PRIMITIVES, MACRO_CARD_MAX_PRIMITIVES, MACRO_COUNT,
    MACRO_PANEL_MAX_PRIMITIVES, MATRIX_PANEL_MAX_PRIMITIVES, MOD_SLOT_COUNT, MacroKnobSlot,
    MatrixPage, ModMatrixSlot, ModSource, ModTarget, SLOTS_PER_PAGE,
    WAVETABLE_GRAIN_CANVAS_BUDGET_PRIMITIVES, apply_granular_mod_matrix_action, compute_fnv1a_64,
};
pub use theme_bridge::GranularModMatrixColors;
