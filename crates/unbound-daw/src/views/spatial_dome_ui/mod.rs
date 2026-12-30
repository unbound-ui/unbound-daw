pub mod canvas;
pub mod copy;
pub mod projection;
pub mod state;
pub mod theme_bridge;

#[cfg(test)]
mod tests;

pub use canvas::{
    KEY_SPATIAL_DOME_CANVAS, KEY_SPATIAL_DOME_ROOT, SpatialDomeView, build_spatial_dome_view,
};
pub use copy::UI_COPY_CATALOG;
pub use projection::{
    DomeViewMode, cartesian_to_spherical, interpolate_azimuth_deg, interpolate_scalar,
    project_dome_point, shortest_arc_delta_deg, spherical_to_cartesian, unproject_dome_point,
    wrap_azimuth_deg,
};
pub use state::{
    BedLayoutKind, Draw2dContext, Draw2dRect, MAX_DOME_GRID_AND_ANCHORS_PRIMITIVES,
    MAX_OBJECTS_AND_DROPS_PRIMITIVES, MAX_SPATIAL_OBJECTS, MAX_TRAJECTORY_AND_TIMELINE_PRIMITIVES,
    SPATIAL_DOME_MAX_PRIMITIVES, SpatialDomeEvent, SpatialDomeLayoutMetrics, SpatialDomeObject,
    SpatialDomeRenderStats, SpatialDomeUiState, SpatialNodeKind, SpeakerAnchor, SphericalPosition,
    TrajectoryInterpMode, TrajectoryKeyframe, apply_dome_event,
};
pub use theme_bridge::{SpatialDomeColors, blend_rgba8};
