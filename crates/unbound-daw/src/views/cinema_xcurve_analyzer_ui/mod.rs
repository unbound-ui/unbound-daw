pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::build_cinema_xcurve_analyzer_commands;
pub use state::{
    CINEMA_XCURVE_UI_BAND_COUNT, CINEMA_XCURVE_UI_DRAW2D_BUDGET, CinemaXCurveAnalyzerState,
    CinemaXCurveRenderStats, CinemaXCurveUiAction, XCurveBandBarVm, reduce_cinema_xcurve_action,
};
