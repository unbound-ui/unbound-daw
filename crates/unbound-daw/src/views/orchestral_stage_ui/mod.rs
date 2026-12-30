pub mod copy;
pub mod geometry;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use geometry::{
    HALL_DEPTH_METERS, HALL_HEIGHT_METERS, HALL_WIDTH_METERS, MIC_ARRAY_SPECS, MicNodeSpec,
    SPEED_OF_SOUND_MPS, STAGE_MAX_PRIMITIVES, STAGE_MAX_SECTIONS, STAGE_X_MAX_METERS,
    STAGE_X_MIN_METERS, STAGE_Y_MAX_METERS, STAGE_Y_MIN_METERS, StageViewportGeometry,
    compute_early_reflection_ms,
};
pub use render::{
    handle_stage_pointer_down, handle_stage_pointer_drag, handle_stage_pointer_up,
    render_orchestral_stage_view,
};
pub use state::{
    OrchestralStageAction, OrchestralStageUiState, StageLayoutMode, StageSectionNodeVm,
};
pub use theme_bridge::OrchestralStageColors;
