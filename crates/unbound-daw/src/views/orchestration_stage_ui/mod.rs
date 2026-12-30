pub mod copy;
pub mod geometry;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use geometry::{
    STAGE_MAX_X_METERS, STAGE_MAX_Y_METERS, STAGE_MIN_X_METERS, STAGE_MIN_Y_METERS,
    canvas_to_stage, clamp_stage_coords, estimate_early_reflection_ms, handle_stage_pointer_drag,
    hit_test_section, stage_distance_meters, stage_to_canvas,
};
pub use render::{
    KEY_ORCHESTRATION_STAGE_CANVAS, KEY_ORCHESTRATION_STAGE_ROOT,
    build_orchestration_stage_commands, build_orchestration_stage_commands_with_stats,
    build_orchestration_stage_view,
};
pub use state::{
    HallMicKind, MAX_ORCHESTRAL_STAGE_SECTIONS, MicArrayPlacementVm,
    ORCHESTRATION_STAGE_MAX_PRIMITIVES, OrchestrationStageAction, OrchestrationStageLayout,
    OrchestrationStageRenderStats, OrchestrationStageUiState, SectionFamilyKind, StageLayoutMode,
    StageSectionNodeVm, apply_stage_action,
};
pub use theme_bridge::OrchestrationStageColors;
