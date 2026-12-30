pub mod copy;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_SESSION_LAUNCH_INSPECTOR_CANVAS, KEY_SESSION_LAUNCH_INSPECTOR_ROOT,
    SessionLaunchInspectorView, build_session_launch_inspector_commands,
    build_session_launch_inspector_view,
};
pub use state::{
    ARRANGEMENT_BAR_MAX_PRIMITIVES, ArrangementRecorderVm, ClipLaunchModeOption,
    ClipPlaybackStatus, Draw2dContext, Draw2dRect, FollowActionConfig, FollowActionKind,
    GLOBAL_BAR_MAX_PRIMITIVES, LAUNCH_INSPECTOR_MAX_PRIMITIVES, LaunchQuantizeOption,
    MAX_SETLIST_ENTRIES, MAX_SNAPSHOT_SLOTS, PerformanceSnapshotSlotVm, PhaseLockStatus,
    SESSION_CLIP_MATRIX_BUDGET_PRIMITIVES, SESSION_LAUNCH_INSPECTOR_MAX_PRIMITIVES,
    SESSION_STUDIO_COMBINED_MAX_PRIMITIVES, SETLIST_SNAPSHOT_MAX_PRIMITIVES,
    SelectedClipInspectorVm, SessionLaunchInspectorAction, SessionLaunchInspectorLayoutMetrics,
    SessionLaunchInspectorRenderStats, SessionLaunchInspectorState, SetlistEntryVm,
    TapTempoStatusVm, apply_session_launch_inspector_action,
};
pub use theme_bridge::SessionLaunchInspectorColors;
