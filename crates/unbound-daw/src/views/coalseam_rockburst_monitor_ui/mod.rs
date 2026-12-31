pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, copy_text};
pub use render::{COALSEAM_W4_MAX_DRAW2D_OPS, render_coalseam_rockburst_monitor_view};
pub use state::{
    CoalseamMonitorRenderStats, CoalseamMonitorTab, CoalseamMonitorViewport,
    CoalseamRockburstMonitorViewState,
};
