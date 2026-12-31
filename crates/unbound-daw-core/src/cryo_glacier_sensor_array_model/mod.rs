pub mod codec;
pub mod locator;
pub mod types;
pub mod velocity;

#[cfg(test)]
mod tests;

pub use codec::fnv1a_64;
pub use locator::solve_ps_hypocentral_distance;
pub use types::{
    CRYO_ARRAY_EXTRA_KEY, CRYO_ARRAY_SCHEMA_VERSION, CryoArrayModelError,
    CryoEventDistanceEstimate, CryoGlacierSensorArrayModel, CryoMediumZone, CryoSensorModality,
    CryoStationNode, CryoStratumSpec, CryoWaveVelocityProfile, MAX_CRYO_STATIONS, MAX_ICE_STRATA,
};
pub use velocity::compute_stratum_wave_velocity;
