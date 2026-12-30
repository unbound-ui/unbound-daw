pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::render_interp_compliance_view;
pub use state::{
    BoothComplianceRowVm, ComplianceBadgeLevel, ComplianceViewport, INTERP_COMBINED_HARD_CEILING,
    INTERP_COMBINED_MAX_DRAW_COMMANDS, INTERP_COMPLIANCE_MAX_DRAW_COMMANDS,
    INTERP_CONSOLE_MAX_DRAW_COMMANDS, InterpComplianceViewState, MAX_VISIBLE_BOOTHS, RenderStats,
};
