pub mod budget;
pub mod solver;
pub mod tier;

#[cfg(test)]
mod tests;

pub use budget::{
    ACTIVE_STUDIO_PRIMITIVE_CEILING, NAV_CHROME_PRIMITIVE_CEILING, OVERLAY_PRIMITIVE_CEILING,
    StudioSlotViewportBudget, WORKSPACE_TOTAL_PRIMITIVE_CEILING, allocate_slot_viewport_budget,
};
pub use solver::{
    AdaptiveLayoutSolverPort, AdaptiveViewportInput, CommercialAdaptiveLayoutSolver, LayoutRect,
    SolvedWorkspaceGrid, snap_hidpi_px,
};
pub use tier::{
    COMPACT_NARROW_MAX_WIDTH_PX, STANDARD_DESKTOP_MAX_WIDTH_PX, StudioLayoutMode, ViewportTier,
    classify_viewport_tier, sanitize_scale_factor,
};
