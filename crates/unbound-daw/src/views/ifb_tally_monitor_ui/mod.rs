pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use copy::{UI_COPY_CATALOG, lookup_copy};
pub use render::{
    Draw2dScene, IFB_TALLY_UI_MAX_PRIMITIVES, INTERCOM_COMBINED_UI_MAX_PRIMITIVES,
    render_ifb_tally_monitor_scene,
};
pub use state::{IfbMonitorCardVm, IfbTallyMonitorViewModel, IfbTallyRenderStats, TallyBadgeKind};
