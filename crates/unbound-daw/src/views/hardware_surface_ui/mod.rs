pub mod copy;
pub mod hit_test;
pub mod layout;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use layout::HardwareSurfaceLayout;
pub use render::{
    KEY_HARDWARE_SURFACE_UI_CANVAS, KEY_HARDWARE_SURFACE_UI_ROOT, build_hardware_surface_view,
};
pub use state::{
    CalibrationStep, Draw2dFrameOutput, HARDWARE_SURFACE_UI_MAX_PRIMITIVES,
    HardwareSurfaceUiCommand, HardwareSurfaceUiSnapshot, HardwareSurfaceView,
    HardwareUiProtocolTab, StripMappingRowSnapshot,
};
pub use theme_bridge::HardwareSurfaceColors;
