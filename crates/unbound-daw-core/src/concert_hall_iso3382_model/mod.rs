pub mod codec;
pub mod modal;
pub mod types;

#[cfg(test)]
mod tests;

pub use codec::fnv1a_64;
pub use modal::{
    DEGENERATE_MODE_CLUSTER_HZ, INR_VALID_MIN_DB, analyze_room_eigenmodes,
    compute_schroeder_frequency_hz, summarize_hall_spatial_metrics,
};
pub use types::{
    CONCERT_HALL_ISO3382_SCHEMA_KEY, CONCERT_HALL_ISO3382_SCHEMA_VERSION, ConcertHallIso3382Model,
    HallGeometry, HallMeasurementPoint, HallModelError, HallSpatialSummary, HallUsageClass,
    ModalFieldSummary, OCTAVE_BAND_COUNT, OCTAVE_CENTER_FREQS_HZ, OctaveBandIso3382Metrics,
    RoomEigenMode, RoomModeKind, SPEED_OF_SOUND_MPS,
};
