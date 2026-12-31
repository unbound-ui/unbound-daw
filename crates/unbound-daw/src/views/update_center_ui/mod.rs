pub mod copy;
pub mod layout;
pub mod view_model;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use layout::{
    Draw2dPrimitive, RectBounds, UpdateCenterLayoutMetrics, build_update_center_metrics,
    render_update_center_drawer,
};
pub use view_model::{
    MAX_ROLLBACK_SLOTS, ReleaseChannelOption, RollbackSlotItem, UpdateCenterAction,
    UpdateCenterViewModel,
};

pub const UPDATE_CENTER_MAX_PRIMITIVES: usize = 1150;
