pub mod copy;
pub mod render;
pub mod state;
pub mod theme;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_PHYSICAL_RESONATOR_CANVAS, KEY_PHYSICAL_RESONATOR_ROOT, PhysicalResonatorHarnessApp,
    build_physical_resonator_canvas_commands, build_physical_resonator_canvas_commands_with_stats,
    build_physical_resonator_view, handle_resonator_pointer,
};
pub use state::{
    MATERIAL_ANCHOR_COUNT, MAX_PHYSICAL_RESONATOR_PRIMITIVES, MODAL_PARTIAL_COUNT,
    MaterialAnchorKind, PhysicalResonatorLayout, PhysicalResonatorRenderStats,
    PhysicalResonatorUiAction, PhysicalResonatorUiState, PointerPhase, ResonatorDragTarget,
    ResonatorGeometryKind, ResonatorStatusNotice, apply_resonator_action,
};
pub use theme::PhysicalResonatorColors;
