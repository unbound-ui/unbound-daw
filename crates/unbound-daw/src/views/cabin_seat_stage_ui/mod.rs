pub mod copy;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::{CabinSeatStageUiCopy, UI_COPY_CATALOG};
pub use render::{build_cabin_seat_stage_commands, render_cabin_seat_stage_primitives};
pub use state::{
    CABIN_SEAT_STAGE_DRAW2D_BUDGET, CabinSeatStageRenderStats, CabinSeatStageUiEvent,
    CabinSeatStageViewState, CabinStageLayout, CabinStageSpeakerNodeVm, CabinStageZoneVm,
    MAX_AUTO_DELAY_MS, MAX_STAGE_SPEAKERS, MAX_STAGE_ZONES, MAX_TRIM_DB, MIN_TRIM_DB,
    apply_cabin_seat_stage_event,
};
pub use theme_bridge::CabinSeatStageThemeBridge;
