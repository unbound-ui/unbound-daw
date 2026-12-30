pub mod copy;
pub mod graph;
pub mod live_announce;
pub mod ring_render;
pub mod router;
pub mod types;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use graph::FocusGraph;
pub use live_announce::{
    AnnouncePoliteness, LiveAnnounceQueue, LiveAnnouncement, MAX_ANNOUNCEMENT_HISTORY,
};
pub use ring_render::{
    FocusDiagnosticViewportMetrics, FocusOrchestratorHarnessApp, FocusRingStyle,
    HIGH_CONTRAST_MIN_RING_RATIO, MAX_DIAGNOSTIC_CANVAS_PRIMITIVES, MAX_OVERLAY_RING_PRIMITIVES,
    STANDARD_MIN_RING_RATIO, build_focus_orchestrator_diagnostic_view,
    build_focus_ring_overlay_commands, build_focus_topology_canvas_commands,
};
pub use router::FocusOrchestrator;
pub use types::{
    FOCUS_WORKSPACE_COUNT, FocusControlRole, FocusKey, FocusKeyEvent, FocusNode, FocusWorkspace,
    GridCoord, GridDirection, KeyModifiers, MIN_FOCUS_TARGET_PX, ModalTrapFrame, NumericStepSpec,
    RouteDisposition, enforce_min_focus_target,
};
