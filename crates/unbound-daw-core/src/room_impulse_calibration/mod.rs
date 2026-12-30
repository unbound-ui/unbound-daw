pub mod codec;
pub mod curve;
pub mod model;

#[cfg(test)]
mod tests;

pub use codec::{
    decode_room_profile_json, encode_room_profile_json, read_room_profile_extra,
    write_room_profile_extra,
};
pub use curve::{
    DeviationStats, apply_octave_smoothing, build_default_target_curve,
    compute_clamped_correction_curve, compute_response_deviation_stats,
    compute_weighted_average_response,
};
pub use model::{
    FrequencyBin, MAX_CALIBRATION_HZ, MAX_CORRECTION_BOOST_DB, MAX_CORRECTION_CUT_DB,
    MAX_MEASUREMENT_POINTS, MAX_RESPONSE_BINS, MAX_TARGET_CURVE_POINTS, MIN_CALIBRATION_HZ,
    MeasurementPoint, ROOM_IR_CALIBRATION_EXTRA_KEY, RoomIrCalibrationError,
    RoomIrCalibrationProfile, RoomTargetProfile, SUPPORTED_SCHEMA_VERSION, SmoothingOctave,
    TargetCurvePoint, validate_room_profile,
};
