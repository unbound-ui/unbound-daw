mod copy;
mod render;
mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::render_hydro_lofar_waterfall_view;
pub use state::{
    HYDRO_LOFAR_MAX_DRAW_COMMANDS, HydroLofarViewState, LofarRenderStats, TonalMarkerVm,
    WaterfallViewport,
};
