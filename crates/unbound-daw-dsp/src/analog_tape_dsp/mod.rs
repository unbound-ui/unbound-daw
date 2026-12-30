pub mod config;
pub mod engine;
pub mod error;
pub mod head_model;
pub mod hysteresis;
pub mod noise_floor;
pub mod oversampler;
pub mod vu_ballistics;
pub mod wow_flutter;

#[cfg(test)]
mod tests;

pub use config::{
    AnalogTapeConfig, MAX_BIAS_TRIM, MAX_DRY_WET, MAX_HEAD_BUMP_DB, MAX_INPUT_DRIVE_DB,
    MAX_MODULATION_AMOUNT, MAX_NOISE_LEVEL_DB, MAX_OUTPUT_TRIM_DB, MAX_SATURATION_AMOUNT,
    MIN_BIAS_TRIM, MIN_DRY_WET, MIN_HEAD_BUMP_DB, MIN_INPUT_DRIVE_DB, MIN_MODULATION_AMOUNT,
    MIN_NOISE_LEVEL_DB, MIN_OUTPUT_TRIM_DB, MIN_SATURATION_AMOUNT, TapeCalibrationLevel,
    TapeEqStandard, TapeFormulaKind, TapeFormulaPhysics, TapeHumFrequency, TapeMeterTelemetry,
    TapeOversamplingMode, TapeSpeedIps,
};
pub use engine::AnalogTapeEngine;
pub use error::{
    AnalogTapeDspError, MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ, db_to_linear, linear_to_db,
    sanitize_f32, sanitize_f64, validate_finite_range, validate_sample_rate,
};
pub use head_model::{BiquadFilter, HeadResponseModel, TapeEmphasisPair, emphasis_params};
pub use hysteresis::{JilesAthertonCore, langevin, langevin_derivative};
pub use noise_floor::TapeNoiseFloor;
pub use oversampler::HalfBandOversampler4x;
pub use vu_ballistics::{StereoVuBallistics, VuBallisticsChannel};
pub use wow_flutter::StereoWowFlutter;
