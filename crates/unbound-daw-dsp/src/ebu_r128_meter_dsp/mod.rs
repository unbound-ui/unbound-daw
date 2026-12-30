pub mod config;
pub mod engine;
pub mod error;
pub mod gating;
pub mod k_weighting;
pub mod true_peak;

#[cfg(test)]
mod tests;

pub use config::{
    ABSOLUTE_GATE_LUFS, BS1770_OFFSET_DB, DEFAULT_HISTORY_CAPACITY, DEFAULT_MAX_EXACT_GATE_BLOCKS,
    DEFAULT_MAX_MOMENTARY_LUFS, DEFAULT_MAX_SAMPLE_PEAK_DBFS, DEFAULT_MAX_SHORT_TERM_LUFS,
    DEFAULT_MAX_TRUE_PEAK_DBTP, DEFAULT_TARGET_LOUDNESS_LUFS, EbuR128MeterConfig,
    HOP_DURATION_SECS, INTEGRATED_RELATIVE_GATE_LU, LRA_RELATIVE_GATE_LU, LoudnessExceedFlags,
    LoudnessHistoryRing, LoudnessHistorySample, LoudnessMeterSnapshot, LoudnessThresholds,
    MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ, MOMENTARY_HOPS, OversamplingFactor, SHORT_TERM_HOPS,
    SILENCE_FLOOR_DBFS, SILENCE_FLOOR_DBTP, SILENCE_FLOOR_LUFS, STEREO_CHANNEL_WEIGHT_L,
    STEREO_CHANNEL_WEIGHT_R, SUPPORTED_STANDARD_SAMPLE_RATES_HZ,
};
pub use engine::EbuR128MeterDsp;
pub use error::EbuR128MeterError;
pub use gating::{DualGateIntegrated, EbuTech3342Lra, energy_to_lufs, lufs_to_energy};
pub use k_weighting::{
    BiquadCoeffs, Bs1770KWeightingChannel, KWeightingBiquad, StereoKWeightingFilter,
};
pub use true_peak::{
    KAISER_BETA, MAX_OVERSAMPLING_PHASES, PolyphaseTruePeakDetector, TRUE_PEAK_TAPS_PER_PHASE,
    linear_peak_to_dbtp,
};
