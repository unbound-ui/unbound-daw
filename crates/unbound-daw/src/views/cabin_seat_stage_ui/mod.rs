pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{CabinSeatStageUiCopy, UI_COPY_CATALOG};
pub use render::{build_cabin_seat_stage_commands, render_cabin_seat_stage_primitives};
pub use state::{
    CABIN_SEAT_STAGE_DRAW2D_BUDGET, CabinSeatStageEventOutcome, CabinSeatStageRenderStats,
    CabinSeatStageUiEvent, CabinSeatStageViewState, CabinStageSpeakerNodeVm, CabinStageZoneVm,
    MAX_TRIM_DB, MAX_VIEW_SPEAKERS, MAX_VIEW_ZONES, MIN_TRIM_DB,
};
