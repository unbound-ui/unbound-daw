pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    render_glacier_rift_monitor_draw2d, render_glacier_rift_monitor_draw2d_with_theme,
    render_glacier_rift_monitor_with_stats,
};
pub use state::{
    GlacierRiftMonitorViewModel, GlacierRiftRenderStats, MAX_BUBBLE_SPECTRUM_BINS,
    MAX_CRYOSEISM_SPECTRUM_BINS, MAX_DRAW2D_COMMANDS_W4, MAX_GLACIER_STATIONS_RENDERED,
};
