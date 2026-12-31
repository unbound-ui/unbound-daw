pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::render_bearing_diag_report_view;
pub use state::{
    BEARING_REPORT_MAX_DRAW_COMMANDS, BearingDiagReportViewState, FaultMatchRowVm,
    INDACOUSTIC_COMBINED_MAX_DRAW_COMMANDS, ReportRenderStats, ReportViewport,
};
