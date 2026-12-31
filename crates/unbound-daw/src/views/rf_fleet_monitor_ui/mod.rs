pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::render_rf_fleet_monitor_scene;
pub use state::{
    Draw2dScene, FleetSlotCardVm, RF_COMBINED_UI_MAX_PRIMITIVES, RF_FLEET_UI_MAX_PRIMITIVES,
    RF_SPECTRUM_UI_BUDGET_REF, RfFleetMonitorViewModel, RfFleetRenderStats,
};
