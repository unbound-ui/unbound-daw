pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{PAVA_ZONE_MATRIX_DRAW2D_BUDGET, build_pava_zone_matrix_commands};
pub use state::{
    PAVA_ZONE_MATRIX_MAX_VISIBLE_ZONES, PavaZoneCardVm, PavaZoneMatrixAction,
    PavaZoneMatrixRenderStats, PavaZoneMatrixState, default_pava_zone_matrix_state,
    reduce_pava_zone_matrix_action,
};
