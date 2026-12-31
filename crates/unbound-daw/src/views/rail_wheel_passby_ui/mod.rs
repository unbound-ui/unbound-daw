pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, copy_text};
pub use render::{W4_MAX_DRAW2D_OPS, render_rail_wheel_passby_view};
pub use state::{
    CorrugationBandBarVm, PassbyImpactBarVm, PassbyRenderStats, PassbySeverityTier,
    PassbyUiFrameBudget, PassbyUiViewport, RailWheelPassbyViewState,
};
