pub mod config;
pub mod crossfader;
pub mod engine;
pub mod error;
pub mod layer_mixer;
pub mod scheduler;
pub mod stinger_pool;

#[cfg(test)]
mod tests;

pub use config::{
    ADAPTIVE_MAX_ACTIVE_STINGERS, ADAPTIVE_MAX_PENDING_COMMANDS, ADAPTIVE_MAX_RTPC_CURVE_POINTS,
    ADAPTIVE_MAX_RTPC_SLOTS, ADAPTIVE_MAX_SEGMENTS, ADAPTIVE_MAX_STINGER_SLOTS,
    ADAPTIVE_MAX_VERTICAL_LAYERS, ADAPTIVE_NO_SEGMENT_ID, CrossfadeCurveKind,
    DEFAULT_DUCK_SMOOTH_MS, DEFAULT_LAYER_SMOOTH_MS, DEFAULT_STINGER_DUCK_DB, LayerRtpcMapping,
    MAX_SAMPLE_RATE_HZ, MAX_STINGER_DUCK_DB, MIN_SAMPLE_RATE_HZ, MIN_STINGER_DUCK_DB,
    RtpcCurveInterpolation, RtpcCurvePoint, SegmentTimingConfig, StingerDuckConfig,
    db_to_linear_f64, linear_to_db_f32, sanitize_sample_f32, sanitize_sample_f64,
    validate_sample_rate,
};
pub use crossfader::{CrossfadeGains, CrossfaderState, evaluate_crossfade_gains};
pub use engine::{AdaptiveMusicRtEngine, RtAdaptiveMusicTelemetry};
pub use error::AdaptiveDspError;
pub use layer_mixer::{LayerMixer, VerticalLayerState};
pub use scheduler::{RtAdaptiveCommand, RtAdaptiveCommandKind, RtCommandScheduler};
pub use stinger_pool::{StingerBuffer, StingerPool};
