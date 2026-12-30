pub mod config;
pub mod crosstalk;
pub mod dynamics;
pub mod engine;
pub mod error;
pub mod filters_eq;
pub mod transformer;

#[cfg(test)]
mod tests;

pub use config::{
    ConsoleCalibrationLevel, ConsoleCompMode, ConsoleEqConfig, ConsoleEqTopology,
    ConsoleSignalOrder, ConsoleStripConfig, ConsoleStripTelemetry, ConsoleTopologyKind,
    CrosstalkConfig, DEFAULT_CONSOLE_STRIP_SEED, DynamicsConfig, EqBandConfig, EqBandShape,
    FetRatioStep, FilterSectionConfig, MAX_ATTACK_MS, MAX_CROSSTALK_ISOLATION_DB, MAX_DRIVE_DB,
    MAX_EQ_FREQ_HZ, MAX_EQ_GAIN_DB, MAX_EQ_Q, MAX_GATE_ATTACK_MS, MAX_GATE_RANGE_DB,
    MAX_GATE_RELEASE_MS, MAX_GATE_THRESHOLD_DB, MAX_HPF_HZ, MAX_KNEE_DB, MAX_LPF_HZ,
    MAX_MAKEUP_GAIN_DB, MAX_RATIO, MAX_RELEASE_MS, MAX_SIDECHAIN_HPF_HZ, MAX_THRESHOLD_DB,
    MAX_TRIM_DB, MIN_ATTACK_MS, MIN_CROSSTALK_ISOLATION_DB, MIN_DRIVE_DB, MIN_EQ_FREQ_HZ,
    MIN_EQ_GAIN_DB, MIN_EQ_Q, MIN_GATE_ATTACK_MS, MIN_GATE_RANGE_DB, MIN_GATE_RELEASE_MS,
    MIN_GATE_THRESHOLD_DB, MIN_HPF_HZ, MIN_KNEE_DB, MIN_LPF_HZ, MIN_MAKEUP_GAIN_DB, MIN_RATIO,
    MIN_RELEASE_MS, MIN_SIDECHAIN_HPF_HZ, MIN_THRESHOLD_DB, MIN_TRIM_DB, ORDER_CROSSFADE_FRAMES,
    TransformerConfig,
};
pub use crosstalk::{
    BusCrosstalkProcessor, CROSSTALK_HPF_HZ, CROSSTALK_REF_FREQ_HZ, ChannelToleranceProfile,
};
pub use dynamics::{DynamicsProcessor, compute_gain_reduction_db};
pub use engine::{ConsoleStripEngine, ConsoleStripOfflineOutput, render_console_strip_offline};
pub use error::{ConsoleStripError, validate_finite_range, validate_sample_rate};
pub use filters_eq::{
    BiquadCoeffs, ConsoleEqProcessor, ConsoleFilterSection, build_eq_band_coeffs, effective_band_q,
    evaluate_composite_magnitude_db,
};
pub use transformer::{ConsoleTransformer, TRANSFORMER_OVERSAMPLE_LATENCY_SAMPLES};
