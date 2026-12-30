pub mod copy;
pub mod render;
pub mod state;
pub mod types;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    WorkspaceErgonomicsHarnessApp, build_ergonomics_grid_canvas_commands,
    build_workspace_ergonomics_view,
};
pub use state::WorkspaceErgonomicsState;
pub use types::{
    ERGO_MAX_FRAME_PRIMITIVES, KEY_ERGO_BODY_ROW, KEY_ERGO_DOCK_PANEL, KEY_ERGO_GESTURE_MATRIX,
    KEY_ERGO_GRID_CAPSULE, KEY_ERGO_MAIN_CANVAS, KEY_ERGO_MAIN_CANVAS_PANEL, KEY_ERGO_ROOT,
    KEY_ERGO_SIDE_PANEL, KEY_ERGO_STATUS_BAR, KEY_ERGO_TOP_TOOLBAR, KEY_ERGO_ZOOM_BAR,
    WorkspaceErgonomicsAction, WorkspaceErgonomicsPalette, WorkspaceErgonomicsTheme,
    WorkspaceErgonomicsViewportMetrics,
};
