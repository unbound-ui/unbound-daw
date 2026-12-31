mod copy;
mod render;
mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::render_cetacean_pam_detector_view;
pub use state::{
    CETACEAN_PAM_VIEW_MAX_DRAW_COMMANDS, CetaceanPamDetectorViewState, PamDetectorRenderStats,
    PamDetectorViewport, PamTargetBlipVm,
};
