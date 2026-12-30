pub mod copy;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use render::{
    KEY_ORCHESTRAL_CONDUCTOR_CANVAS, KEY_ORCHESTRAL_CONDUCTOR_ROOT, OrchestralConductorView,
    build_orchestral_conductor_view, render_orchestral_conductor_panel,
};
pub use state::{
    ConductorMicFadersVm, ConflictCardVm, DivisiMonitorRowVm, Draw2dContext, Draw2dRect,
    MAX_VISIBLE_CONFLICT_CARDS, MAX_VISIBLE_DIVISI_ROWS, MIC_FADER_CHANNEL_COUNT,
    ORCHESTRAL_COMBINED_MAX_PRIMITIVES, ORCHESTRAL_CONDUCTOR_MAX_PRIMITIVES,
    ORCHESTRAL_STAGE_MAX_PRIMITIVES, OrchestralConductorAction, OrchestralConductorLayoutMetrics,
    OrchestralConductorRenderStats, OrchestralConductorUiState, apply_conductor_action,
    hit_test_conductor_panel,
};
pub use theme_bridge::OrchestralConductorColors;
