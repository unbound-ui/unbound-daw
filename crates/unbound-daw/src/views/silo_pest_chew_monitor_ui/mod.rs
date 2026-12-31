pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{SILO_PEST_MONITOR_MAX_DRAW_COMMANDS, render_silo_pest_monitor_view};
pub use state::{
    SiloPestMonitorTab, SiloPestMonitorViewState, SiloPestRenderStats, SiloPestViewport,
    SiloProbeBadgeVm,
};
