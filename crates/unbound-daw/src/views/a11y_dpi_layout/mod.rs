pub mod copy;
pub mod degrade_plan;
pub mod dpi_profile;
pub mod overflow_bar;
pub mod text_ellipsis;
pub mod validator;

#[cfg(test)]
mod tests;

pub use degrade_plan::{
    ComputedWorkspaceLayout, DegradeStage, HitTargetRect, MIN_CENTER_CANVAS_HEIGHT_PX,
    MIN_CENTER_CANVAS_WIDTH_PX, SidePanePriority, TransportBarMode, WorkspacePaneRequest,
    compute_degraded_layout,
};
pub use dpi_profile::{
    DensityBreakpoint, DpiScalePreset, DpiViewportProfile, MIN_SAFE_HIT_TARGET_PX, ViewportPreset,
    pixel_snap, pixel_snap_ceil, pixel_snap_floor, snap_rect, snap_rect_inside,
};
pub use overflow_bar::{
    DRAWER_MORE_ITEM_ID, DrawerGroupKey, DrawerOverflowMenu, DrawerTabBarResult, DrawerTabSpec,
    OverflowBarResult, TOOLBAR_MORE_ITEM_ID, ToolbarItemSpec, ToolbarLayoutSlot,
    default_bottom_drawer_tabs, default_top_toolbar_items, solve_bottom_drawer_tabs,
    solve_toolbar_overflow,
};
pub use text_ellipsis::{
    ELLIPSIS_STR, TruncatedLabel, char_visual_width_units, estimate_text_width_px,
    is_east_asian_wide, truncate_cjk_safe,
};
pub use validator::{
    LayoutAuditReport, LayoutViolation, LayoutViolationKind, MAX_FRAME_DRAW2D_PRIMITIVES,
    audit_full_matrix, audit_layout, build_dpi_layout_inspector_view,
    build_layout_preview_draw_commands,
};
