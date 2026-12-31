pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::render_cmp_endpoint_monitor_view;
pub use state::{
    CMP_MONITOR_MAX_DRAW_COMMANDS, CmpEndpointDisplayState, CmpEndpointMonitorViewState,
    CmpLayerDisplayKind, CmpMonitorRenderStats, CmpMonitorTab, CmpMonitorViewport,
    MAX_ENDPOINT_TREND_POINTS_RENDERED, MAX_SPECTRUM_BARS_RENDERED, MAX_WAFER_ZONES_RENDERED,
};
