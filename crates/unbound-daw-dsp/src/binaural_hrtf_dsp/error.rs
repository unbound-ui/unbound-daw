use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum BinauralHrtfError {
    #[error("invalid sample rate: {value}")]
    InvalidSampleRate { value: f64 },
    #[error("invalid head radius: {value}")]
    InvalidHeadRadius { value: f64 },
    #[error("invalid speed of sound: {value}")]
    InvalidSpeedOfSound { value: f64 },
    #[error("invalid pinna strength: {value}")]
    InvalidPinnaStrength { value: f64 },
    #[error("invalid externalization: {value}")]
    InvalidExternalization { value: f64 },
    #[error("invalid room absorption: {value}")]
    InvalidRoomAbsorption { value: f64 },
    #[error("invalid smoothing tau ms: {value}")]
    InvalidSmoothingTauMs { value: f64 },
    #[error("invalid LFE cutoff hz: {value}")]
    InvalidLfeCutoffHz { value: f64 },
    #[error("invalid LFE gain db: {value}")]
    InvalidLfeGainDb { value: f64 },
    #[error("invalid downmix gain db: {value}")]
    InvalidDownmixGainDb { value: f64 },
    #[error("invalid room dimension: {value}")]
    InvalidRoomDimension { value: f64 },
    #[error("invalid azimuth deg: {value}")]
    InvalidAzimuthDeg { value: f64 },
    #[error("invalid elevation deg: {value}")]
    InvalidElevationDeg { value: f64 },
    #[error("invalid distance m: {value}")]
    InvalidDistanceM { value: f64 },
    #[error("invalid buffer length: expected {expected}, actual {actual}")]
    InvalidBufferLength { expected: usize, actual: usize },
}

#[inline]
pub(crate) fn sanitize_sample(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

#[inline]
pub(crate) fn validate_sample_rate(sample_rate_hz: f64) -> Result<f64, BinauralHrtfError> {
    if sample_rate_hz.is_finite() && (8_000.0..=384_000.0).contains(&sample_rate_hz) {
        Ok(sample_rate_hz)
    } else {
        Err(BinauralHrtfError::InvalidSampleRate {
            value: sample_rate_hz,
        })
    }
}
