mod codec;
mod types;
mod xcurve;

#[cfg(test)]
mod tests;

pub use codec::{compute_xcurve_plan_checksum, deserialize_xcurve_plan, serialize_xcurve_plan};
pub use types::{
    BandDeviationAudit, CINEMA_XCURVE_SCHEMA_KEY, CINEMA_XCURVE_SCHEMA_VERSION,
    CinemaAuditoriumGeometry, CinemaBChainXCurvePlan, CinemaCurveStandard, CinemaXCurveError,
    ProjectionScreenKind, THIRD_OCTAVE_BAND_COUNT, THIRD_OCTAVE_CENTERS_HZ, ThirdOctaveBandPoint,
    XCurveComplianceReport,
};
pub use xcurve::{
    auditorium_volume_m3, estimate_screen_perforation_loss_db, evaluate_channel_xcurve_compliance,
    generate_xcurve_target_bands, validate_xcurve_plan,
};
