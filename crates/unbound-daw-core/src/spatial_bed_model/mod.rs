pub mod adm_meta;
pub mod error;
pub mod persistence;
pub mod topology;
pub mod trajectory;

#[cfg(test)]
mod tests;

pub use adm_meta::{
    AdmContentMeta, AdmObjectMeta, AdmPackFormatMeta, AdmProgrammeMeta, LfeManagementSpec,
    SPATIAL_STUDIO_SCHEMA_VERSION_V1, SpatialNodeKind, SpatialStudioProjectState,
    validate_spatial_studio_state,
};
pub use error::SpatialBedError;
pub use persistence::{
    SPATIAL_STUDIO_EXTENSION_KEY, load_spatial_studio_state, save_spatial_studio_state,
};
pub use topology::{
    ALLOWED_LFE_CUTOFF_HZ, BedLayoutKind, CartesianPosition, DEFAULT_LFE_CUTOFF_HZ,
    MAX_AZIMUTH_DEG, MAX_DISTANCE_M, MAX_ELEVATION_DEG, MAX_GAIN_LINEAR, MAX_LFE_GAIN_DB,
    MAX_SPREAD, MIN_AZIMUTH_DEG, MIN_DISTANCE_M, MIN_ELEVATION_DEG, MIN_GAIN_LINEAR,
    MIN_LFE_GAIN_DB, MIN_SPREAD, SpeakerChannelId, SpeakerSpec, SphericalPosition,
    cartesian_to_spherical, normalize_azimuth_deg, shortest_azimuth_delta_deg,
    spherical_to_cartesian, spherical_to_unit_cartesian,
};
pub use trajectory::{
    EvaluatedSpatialPose, TrajectoryInterpolation, TrajectoryKeyframe, evaluate_keyframes_at_tick,
    evaluate_node_pose_at_tick, evaluate_object_pose_at_tick,
};
