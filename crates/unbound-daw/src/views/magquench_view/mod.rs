pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, copy_text};
pub use render::{MAGQUENCH_VIEW_MAX_DRAW_COMMANDS, render_magquench_monitor_view};
pub use state::{
    MagquenchMonitorRenderStats, MagquenchMonitorTab, MagquenchMonitorViewState,
    MagquenchMonitorViewport,
};
