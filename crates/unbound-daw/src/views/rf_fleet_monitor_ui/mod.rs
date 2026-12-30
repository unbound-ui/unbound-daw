pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, lookup_copy};
pub use render::{
    Draw2dScene, RF_COMBINED_UI_MAX_PRIMITIVES, RF_FLEET_UI_MAX_PRIMITIVES,
    render_rf_fleet_monitor_scene,
};
pub use state::{
    FleetGridLayout, FleetSlotCardVm, RfFleetMonitorViewModel, RfFleetRenderStats,
    compute_grid_layout,
};
