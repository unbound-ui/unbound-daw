pub mod copy;
pub mod header_and_tabs;
pub mod iso_sidebar_renderer;
pub mod render;
pub mod room_geometry_renderer;
pub mod state;
pub mod tabs_renderer;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    KEY_ROOM_DESIGNER_CANVAS, KEY_ROOM_DESIGNER_ROOT, ReverbRoomDesignerView,
    build_reverb_room_designer_view,
};
pub use state::{
    Draw2dContext, Draw2dRect, MAX_ACTIVE_TAB_PRIMITIVES, MAX_HEADER_AND_TABS_PRIMITIVES,
    MAX_ISO_SIDEBAR_PRIMITIVES, REVERB_ROOM_DESIGNER_MAX_PRIMITIVES, ReverbRoomDesignerUiState,
    RoomDesignerDemoBundle, RoomDesignerEvent, RoomDesignerLayoutMetrics, RoomDesignerRenderStats,
    RoomDesignerTab, WallMaterialPreset, apply_room_designer_event, wall_material_presets,
};
pub use theme_bridge::{RoomDesignerColors, blend_rgba8};
