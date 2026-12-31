pub mod codec;
pub mod geometry;
pub mod types;

#[cfg(test)]
mod tests;

pub use codec::fnv1a_64;
pub use geometry::classify_zone_occupancy;
pub use types::{
    CETACEAN_PAM_EXTRA_KEY, CETACEAN_PAM_SCHEMA_VERSION, CetaceanPamArrayModel,
    CetaceanPamModelError, CetaceanSpeciesProfile, HydrophoneNode, MAX_HYDROPHONES,
    MAX_SPECIES_PROFILES, MarineHearingGroup, MitigationZoneGeometry, VocalizationKind,
    ZoneOccupancy,
};
