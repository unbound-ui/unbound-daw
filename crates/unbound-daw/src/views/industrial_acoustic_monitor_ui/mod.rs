pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::render_industrial_monitor_view;
pub use state::{
    INDACOUSTIC_MONITOR_MAX_DRAW_COMMANDS, IndustrialMonitorViewState, MachineCardVm,
    MachineHealthBadge, MonitorRenderStats, MonitorViewport,
};
