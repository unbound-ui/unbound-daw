pub mod adaptive_grid;
pub mod dock_registry;
pub mod gesture_bus;
pub mod zoom_history;

#[cfg(test)]
mod tests;

pub use adaptive_grid::{
    AdaptiveDensityPreset, AdaptiveGridConfig, DEFAULT_MIN_GRID_SPACING_PX, GridDivision,
    GridLineKind, GridLineSpec, GridMode, MAX_PIXELS_PER_TICK, MIN_PIXELS_PER_TICK, ResolvedGrid,
    SnapEvalResult, SnapMode, compute_adaptive_grid, evaluate_snap, generate_visible_grid_lines,
};
pub use dock_registry::{
    COMPACT_VIEWPORT_COLLAPSE_WIDTH_PX, DockSlotKind, DockViewState, PrimaryWorkspaceMode,
    WorkflowDockRegistry, WorkflowIslandView,
};
pub use gesture_bus::{
    CanvasSurface, GestureBinding, GestureBus, GestureConflictError, GestureIntent,
    GestureResolution, ModifierHintItem, ModifierState, MouseTrigger,
};
pub use zoom_history::{
    DEFAULT_TRACK_HEIGHT_PX, DEFAULT_ZOOM_HISTORY_CAPACITY, MAX_TRACK_HEIGHT_PX,
    MAX_ZOOM_HISTORY_CAPACITY, MIN_TRACK_HEIGHT_PX, ViewportSnapshot, ZoomHistoryStack,
};
