mod csv_export;
mod doppler;
mod mackenzie;
mod sonar_equation;
mod types;

pub use csv_export::{TRACK_CSV_HEADER, export_tracks_csv};
pub use doppler::{
    STATIONARY_VELOCITY_THRESHOLD_M_S, classify_target_motion, compute_radial_velocity_m_s,
};
pub use mackenzie::{mackenzie_sound_speed_m_s, thorp_absorption_db_per_km};
pub use sonar_equation::{compute_transmission_loss_db, evaluate_targets};
pub use types::{
    MAX_TRACK_TARGETS, OCEAN_PROPAGATION_EXTRA_KEY, OCEAN_PROPAGATION_SCHEMA_VERSION,
    OceanAcousticPropagationModel, OceanEnvironmentSpec, OceanPropagationError,
    SonarTargetObservation, SpreadingLaw, TargetMotionKind, TargetTrackEvaluation, fnv1a_64,
};

#[cfg(test)]
mod tests;
