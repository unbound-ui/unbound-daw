pub mod copy_catalog;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy_catalog::{LpbfMonitorCopyCatalog, UI_COPY_CATALOG};
pub use render::render_lpbf_meltpool_monitor_view;
pub use state::{
    LPBF_BAND_COUNT, LPBF_MONITOR_MAX_DRAW2D_OPS, LpbfMeltPoolRegimeView, LpbfMonitorRenderOutput,
    LpbfMonitorViewState, LpbfRecoaterSeverityView, MAX_SCAN_TRACKS_HEATMAP, StudioThemeKind,
    ViewportRect,
};
