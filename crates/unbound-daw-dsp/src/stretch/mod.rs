pub mod engine;
pub mod fade;
pub mod transient;
pub mod warp;

use thiserror::Error;

pub use engine::{ElasticStretchConfig, ElasticStretchEngine, render_elastic_offline};
pub use fade::{
    CrossfadeConfig, DEFAULT_LOG_STEEPNESS, FadeCurveKind, FadeShapeConfig, MAX_LOG_STEEPNESS,
    MIN_LOG_STEEPNESS, apply_fade_envelope_in_place, evaluate_clip_envelope,
    evaluate_crossfade_gains, evaluate_curve_gain, render_crossfade_block,
    splice_clips_with_crossfade,
};
pub use transient::{TransientDetectorConfig, TransientMarker, detect_transients};
pub use warp::{WarpMap, WarpMarker};

#[derive(Debug, Clone, PartialEq, Error)]
pub enum StretchError {
    #[error("invalid sample rate {sample_rate_hz} Hz; expected 8000..=192000 Hz")]
    InvalidSampleRate { sample_rate_hz: u32 },
    #[error("invalid stretch ratio {ratio}; expected finite value within 0.25..=4.0")]
    InvalidRatio { ratio: f64 },
    #[error("invalid window length {window_len}; expected even value within 256..=4096")]
    InvalidWindowLen { window_len: usize },
    #[error("invalid parameter '{name}': {value}")]
    InvalidParameter { name: &'static str, value: f64 },
    #[error("audio source must contain at least one frame")]
    EmptySource,
    #[error("invalid warp markers: {reason}")]
    InvalidWarpMarkers { reason: String },
}
