pub mod copy;
pub mod decay_spectrum;
pub mod floorplan;
pub mod render;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use copy::UI_COPY_CATALOG;
pub use render::{
    AcousticRoomFloorplanHarnessApp, AcousticRoomFloorplanView, KEY_ACOUSTIC_FLOORPLAN_CANVAS,
    KEY_ACOUSTIC_FLOORPLAN_ROOT, build_acoustic_room_floorplan_commands,
    build_acoustic_room_floorplan_view,
};
pub use state::{
    AcousticPlacementMirror, AcousticRoomFloorplanIntent, AcousticRoomFloorplanRenderStats,
    AcousticRoomFloorplanState, DECAY_SPECTRUM_BANDS, DecaySpectrumSliceMirror,
    EarlyLateTelemetryMirror, FloorplanDragTarget, FloorplanLayoutMetrics, FloorplanViewMode,
    MAX_ACOUSTIC_FLOORPLAN_PRIMITIVES, MAX_DECAY_SPECTRUM_PRIMITIVES, MAX_DECAY_SPECTRUM_SLICES,
    MAX_EARLY_REFLECTION_RAYS, MAX_FLOORPLAN_PRIMITIVES, MAX_HEADER_FOOTER_PRIMITIVES,
    MAX_TELEMETRY_PRIMITIVES, ReflectionRayMirror, RoomGeometryMirror, WALL_SAFETY_MARGIN_M,
    WallFace, WallMaterialPreset,
};
pub use theme_bridge::AcousticFloorplanColors;
