mod copy;
mod render;
mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::render_borehole_cbl_vdl_log_view;
pub use state::{
    BOREHOLE_LOG_MAX_DRAW_COMMANDS, BoreholeCblVdlLogViewState, BoreholeLogRenderStats,
    BoreholeLogTab, BoreholeLogViewport, DepthLogSampleVm,
};
