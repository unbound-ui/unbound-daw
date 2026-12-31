mod copy;
mod render;
mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::render_hydro_bearing_target_view;
pub use state::{
    BearingSectorVm, BearingTargetRenderStats, BearingTargetViewport,
    HYDRO_BEARING_TARGET_MAX_DRAW_COMMANDS, HYDROSONAR_COMBINED_MAX_DRAW_COMMANDS,
    HydroBearingTargetViewState, TargetTrackRowVm,
};
