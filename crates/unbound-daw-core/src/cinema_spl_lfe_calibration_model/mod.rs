mod calibrator;
mod codec;
mod types;

#[cfg(test)]
mod tests;

pub use calibrator::{
    default_cinema_calibration_plan, export_bchain_certification_csv, solve_cinema_spl_and_delays,
};
pub use codec::{
    compute_spl_plan_checksum, deserialize_spl_calibration_plan, serialize_spl_calibration_plan,
};
pub use types::{
    CINEMA_SPL_LFE_SCHEMA_KEY, CINEMA_SPL_LFE_SCHEMA_VERSION, ChannelCalibrationSolution,
    CinemaChannelCalibrationSpec, CinemaChannelRole, CinemaSpeakerLayout,
    CinemaSplCalibrationError, CinemaSplCertificationSummary, CinemaSplLfeCalibrationPlan,
    MAX_CINEMA_CHANNELS, MAX_MEASUREMENT_SEATS, REFERENCE_LFE_INBAND_OFFSET_DB,
    REFERENCE_SCREEN_SPL_DBC, REFERENCE_SURROUND_ARRAY_SPL_DBC, SeatSplProbeReading,
};
