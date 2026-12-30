pub mod batch_matrix;
pub mod copy;
pub mod randomizer_controls;
pub mod render;
pub mod state;
pub mod theme_bridge;
pub mod ucs_selector;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    build_foley_variation_panel_view, count_foley_variation_panel_primitives,
    hit_test_foley_variation_panel,
};
pub use state::{
    BATCH_COUNT_OPTIONS, FOLEY_TIMELINE_BUDGET_RESERVE, FOLEY_VARIATION_PANEL_MAX_PRIMITIVES,
    FOLEY_WORKBENCH_COMBINED_MAX_PRIMITIVES, FoleyVariationPanelAction, FoleyVariationPanelState,
    FoleyVariationRenderStats, MAX_DISPLAYED_MATRIX_VARIATIONS, RangeSliderVm,
    VariationMatrixCellVm,
};
pub use theme_bridge::FoleyVariationColors;
