pub mod config;
pub mod engine;
pub mod error;
pub mod phase_align;
pub mod sub_impact_synth;
pub mod tp_limiter;
pub mod transient_shaper;

#[cfg(test)]
mod tests;

pub use config::{
    BrickwallLimiterConfig, DENORMAL_ZERO_THRESHOLD, FOLEY_DSP_LAYER_COUNT, FoleyImpactDspConfig,
    FoleyImpactTelemetry, LIMITER_LOOKAHEAD_MAX_SAMPLES, LayerPhaseConfig, LayerToneConfig,
    MAX_PHASE_SHIFT_SAMPLES, MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ, MultibandTransientConfig,
    PhaseAlignEstimate, SubImpactSynthConfig, db_to_linear, linear_to_db, sanitize_f32,
    sanitize_f64,
};
pub use engine::FoleyImpactEngine;
pub use error::FoleyDspError;
pub use phase_align::estimate_layer_phase_alignment;
pub use sub_impact_synth::SubImpactSynthesizer;
pub use tp_limiter::{TruePeakBrickwallLimiter, measure_stereo_true_peak_dbtp};
pub use transient_shaper::MultibandTransientShaper;
