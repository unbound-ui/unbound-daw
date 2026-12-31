pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, format_cell_status_zh};
pub use render::{
    KEY_AOIP_ROUTING_MATRIX_CANVAS, KEY_AOIP_ROUTING_MATRIX_ROOT, TRANSPARENT_BORDER_TOKEN,
    build_aoip_routing_matrix_commands, build_aoip_routing_matrix_view,
};
pub use state::{
    AOIP_ROUTING_MATRIX_PRIMITIVE_BUDGET, AoipRoutingMatrixViewState, MAX_VISIBLE_COLS,
    MAX_VISIBLE_ROWS, MatrixCellStatus, RoutingMatrixAxisItem, RoutingMatrixCellItem,
    RoutingMatrixDrawBudget, RoutingMatrixHitRect, RoutingMatrixLayout,
    estimate_routing_matrix_primitives, hit_test_routing_cell, layout_routing_matrix_hit_rects,
};
