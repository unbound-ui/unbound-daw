pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, VehicleSdvcChimeHudCopy};
pub use render::{
    render_vehicle_sdvc_chime_hud_commands, render_vehicle_sdvc_chime_hud_primitives,
};
pub use state::{
    AdasActiveAlertVm, MAX_ADAS_ALERTS_VISIBLE, MAX_SDVC_CURVE_SAMPLES, MAX_SIMULATED_SPEED_KMH,
    MIN_SIMULATED_SPEED_KMH, SdvcCurveSampleVm, VEHICLE_SDVC_CHIME_HUD_DRAW2D_BUDGET,
    VehicleSdvcChimeHudEvent, VehicleSdvcChimeHudRenderStats, VehicleSdvcChimeHudState,
    W4_CABIN_STAGE_BUDGET_REF, W4_W5_COMBINED_DRAW2D_BUDGET, apply_vehicle_sdvc_chime_hud_event,
};
