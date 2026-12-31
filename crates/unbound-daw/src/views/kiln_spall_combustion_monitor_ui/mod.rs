pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::render_kiln_spall_combustion_view;
pub use state::{
    KILN_MONITOR_MAX_DRAW_COMMANDS, KilnMonitorRenderStats, KilnMonitorTab, KilnMonitorViewport,
    KilnSpallCombustionViewState, MAX_SHELL_ZONES_RENDERED, MAX_SPECTRUM_BARS_RENDERED,
};
