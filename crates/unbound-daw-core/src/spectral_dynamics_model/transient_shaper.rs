use serde::{Deserialize, Serialize};

use super::error::{SpectralDynamicsModelError, validate_finite_in_range};
use super::types::{
    MAX_FREQ_HZ, MAX_UNIT_RATIO, MIN_FREQ_HZ, MIN_UNIT_RATIO, TRANSIENT_BAND_COUNT,
};

pub const MIN_TRANSIENT_GAIN_DB: f64 = -18.0;
pub const MAX_TRANSIENT_GAIN_DB: f64 = 18.0;
pub const MIN_SUSTAIN_GAIN_DB: f64 = -18.0;
pub const MAX_SUSTAIN_GAIN_DB: f64 = 18.0;
pub const MIN_FAST_ATTACK_MS: f64 = 0.5;
pub const MAX_FAST_ATTACK_MS: f64 = 6.0;
pub const MIN_SLOW_RELEASE_MS: f64 = 25.0;
pub const MAX_SLOW_RELEASE_MS: f64 = 300.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransientBandSpec {
    pub enabled: bool,
    pub solo: bool,
    pub mute: bool,
    pub transient_gain_db: f64,
    pub sustain_gain_db: f64,
    pub sensitivity: f64,
    pub fast_attack_ms: f64,
    pub slow_release_ms: f64,
}

impl Default for TransientBandSpec {
    fn default() -> Self {
        Self {
            enabled: true,
            solo: false,
            mute: false,
            transient_gain_db: 0.0,
            sustain_gain_db: 0.0,
            sensitivity: 0.5,
            fast_attack_ms: 2.0,
            slow_release_ms: 90.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultibandTransientConfig {
    pub enabled: bool,
    pub crossover_hz: [f64; TRANSIENT_BAND_COUNT - 1],
    pub bands: [TransientBandSpec; TRANSIENT_BAND_COUNT],
    pub wet_mix: f64,
}

impl Default for MultibandTransientConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            crossover_hz: [180.0, 1200.0, 5000.0],
            bands: [
                TransientBandSpec::default(),
                TransientBandSpec::default(),
                TransientBandSpec::default(),
                TransientBandSpec::default(),
            ],
            wet_mix: 1.0,
        }
    }
}

pub fn validate_transient_band(band: &TransientBandSpec) -> Result<(), SpectralDynamicsModelError> {
    validate_finite_in_range(
        "transient.band.transient_gain_db",
        band.transient_gain_db,
        MIN_TRANSIENT_GAIN_DB,
        MAX_TRANSIENT_GAIN_DB,
    )?;
    validate_finite_in_range(
        "transient.band.sustain_gain_db",
        band.sustain_gain_db,
        MIN_SUSTAIN_GAIN_DB,
        MAX_SUSTAIN_GAIN_DB,
    )?;
    validate_finite_in_range(
        "transient.band.sensitivity",
        band.sensitivity,
        MIN_UNIT_RATIO,
        MAX_UNIT_RATIO,
    )?;
    validate_finite_in_range(
        "transient.band.fast_attack_ms",
        band.fast_attack_ms,
        MIN_FAST_ATTACK_MS,
        MAX_FAST_ATTACK_MS,
    )?;
    validate_finite_in_range(
        "transient.band.slow_release_ms",
        band.slow_release_ms,
        MIN_SLOW_RELEASE_MS,
        MAX_SLOW_RELEASE_MS,
    )?;
    Ok(())
}

pub fn validate_multiband_transient_config(
    config: &MultibandTransientConfig,
) -> Result<(), SpectralDynamicsModelError> {
    for freq in config.crossover_hz {
        validate_finite_in_range("transient.crossover_hz", freq, MIN_FREQ_HZ, MAX_FREQ_HZ)?;
    }
    for pair in config.crossover_hz.windows(2) {
        if pair[0] >= pair[1] {
            return Err(SpectralDynamicsModelError::NonMonotonicCrossover {
                left_hz: pair[0],
                right_hz: pair[1],
            });
        }
    }
    for band in &config.bands {
        validate_transient_band(band)?;
    }
    validate_finite_in_range(
        "transient.wet_mix",
        config.wet_mix,
        MIN_UNIT_RATIO,
        MAX_UNIT_RATIO,
    )?;
    Ok(())
}
