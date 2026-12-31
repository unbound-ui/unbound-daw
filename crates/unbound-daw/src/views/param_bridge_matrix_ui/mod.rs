pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_PARAM_BRIDGE_MATRIX_CANVAS, KEY_PARAM_BRIDGE_MATRIX_ROOT, ParamBridgeMatrixRenderStats,
    build_bridge_matrix_layout_metrics, build_param_bridge_matrix_commands,
    build_param_bridge_matrix_commands_with_stats, build_param_bridge_matrix_view,
};
pub use state::{
    BridgeMatrixRowModel, BridgePointerPhase, CURVE_PREVIEW_POINTS_LEN, MAX_VISIBLE_BRIDGE_ROWS,
    PARAM_BRIDGE_MATRIX_PRIMITIVE_BUDGET, ParamBridgeMatrixAction, ParamBridgeMatrixLayout,
    ParamBridgeMatrixThemeColors, ParamBridgeMatrixUiState, RowGeometry,
    apply_bridge_matrix_action, clamp_curve_points, count_clamped, count_conflicts,
    hit_test_bridge_matrix, is_curve_monotone_non_decreasing, sample_exp_curve,
    sample_linear_curve, sample_log_curve, sample_stepped_curve, visible_rows,
};
