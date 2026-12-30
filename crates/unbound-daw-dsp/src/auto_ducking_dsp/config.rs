use serde::{Deserialize, Serialize};

use super::error::AutoDuckingDspError;

pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 192_000.0;

pub const MIN_THRESHOLD_DBFS: f64 = -80.0;
pub const MAX_THRESHOLD_DBFS: f64 = 0.0;
pub const MIN_DUCK_DEPTH_DB: f64 = -36.0;
pub const MAX_DUCK_DEPTH_DB: f64 = 0.0;
pub const MIN_LOOKAHEAD_MS: f64 = 0.0;
pub const MAX_LOOKAHEAD_MS: f64 = 50.0;
pub const MIN_ATTACK_MS: f64 = 0.5;
pub const MAX_ATTACK_MS: f64 = 500.0;
pub const MIN_HOLD_MS: f64 = 0.0;
pub const MAX_HOLD_MS: f64 = 2_000.0;
pub const MIN_RELEASE_MS: f64 = 5.0;
pub const MAX_RELEASE_MS: f64 = 5_000.0;
pub const MIN_BAND_WEIGHT: f64 = 0.0;
pub const MAX_BAND_WEIGHT: f64 = 2.0;

pub const MIN_SILENCE_THRESHOLD_DBFS: f64 = -90.0;
pub const MAX_SILENCE_THRESHOLD_DBFS: f64 = -6.0;
pub const MIN_REOPEN_MARGIN_DB: f64 = 0.0;
pub const MAX_REOPEN_MARGIN_DB: f64 = 24.0;
pub const MIN_SILENCE_DURATION_MS: u32 = 50;
pub const MAX_SILENCE_DURATION_MS: u32 = 60_000;

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), AutoDuckingDspError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(AutoDuckingDspError::InvalidSampleRate {
            sample_rate_hz,
            min_hz: MIN_SAMPLE_RATE_HZ,
            max_hz: MAX_SAMPLE_RATE_HZ,
        });
    }
    Ok(())
}

fn validate_range(
    param: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), AutoDuckingDspError> {
    if !value.is_finite() || !(min..=max).contains(&value) {
        return Err(AutoDuckingDspError::InvalidParameterRange {
            param,
            value,
            min,
            max,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AutoDuckingConfig {
    pub threshold_dbfs: f64,
    pub duck_depth_db: f64,
    pub lookahead_ms: f64,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub low_band_weight: f64,
    pub voice_band_weight: f64,
    pub high_band_weight: f64,
    pub bypass: bool,
}

impl Default for AutoDuckingConfig {
    fn default() -> Self {
        Self {
            threshold_dbfs: -30.0,
            duck_depth_db: -12.0,
            lookahead_ms: 15.0,
            attack_ms: 15.0,
            hold_ms: 350.0,
            release_ms: 250.0,
            low_band_weight: 0.25,
            voice_band_weight: 1.0,
            high_band_weight: 0.35,
            bypass: false,
        }
    }
}

impl AutoDuckingConfig {
    pub fn validate(&self) -> Result<(), AutoDuckingDspError> {
        validate_range(
            "threshold_dbfs",
            self.threshold_dbfs,
            MIN_THRESHOLD_DBFS,
            MAX_THRESHOLD_DBFS,
        )?;
        validate_range(
            "duck_depth_db",
            self.duck_depth_db,
            MIN_DUCK_DEPTH_DB,
            MAX_DUCK_DEPTH_DB,
        )?;
        validate_range(
            "lookahead_ms",
            self.lookahead_ms,
            MIN_LOOKAHEAD_MS,
            MAX_LOOKAHEAD_MS,
        )?;
        validate_range("attack_ms", self.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS)?;
        validate_range("hold_ms", self.hold_ms, MIN_HOLD_MS, MAX_HOLD_MS)?;
        validate_range(
            "release_ms",
            self.release_ms,
            MIN_RELEASE_MS,
            MAX_RELEASE_MS,
        )?;
        validate_range(
            "low_band_weight",
            self.low_band_weight,
            MIN_BAND_WEIGHT,
            MAX_BAND_WEIGHT,
        )?;
        validate_range(
            "voice_band_weight",
            self.voice_band_weight,
            MIN_BAND_WEIGHT,
            MAX_BAND_WEIGHT,
        )?;
        validate_range(
            "high_band_weight",
            self.high_band_weight,
            MIN_BAND_WEIGHT,
            MAX_BAND_WEIGHT,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SilenceDetectorConfig {
    pub silence_threshold_dbfs: f64,
    pub reopen_margin_db: f64,
    pub zcr_speech_min: f64,
    pub zcr_speech_max: f64,
    pub min_silence_ms: u32,
    pub keep_pause_ms: u32,
}

impl Default for SilenceDetectorConfig {
    fn default() -> Self {
        Self {
            silence_threshold_dbfs: -45.0,
            reopen_margin_db: 4.0,
            zcr_speech_min: 0.005,
            zcr_speech_max: 0.45,
            min_silence_ms: 500,
            keep_pause_ms: 200,
        }
    }
}

impl SilenceDetectorConfig {
    pub fn validate(&self) -> Result<(), AutoDuckingDspError> {
        validate_range(
            "silence_threshold_dbfs",
            self.silence_threshold_dbfs,
            MIN_SILENCE_THRESHOLD_DBFS,
            MAX_SILENCE_THRESHOLD_DBFS,
        )?;
        validate_range(
            "reopen_margin_db",
            self.reopen_margin_db,
            MIN_REOPEN_MARGIN_DB,
            MAX_REOPEN_MARGIN_DB,
        )?;
        validate_range("zcr_speech_min", self.zcr_speech_min, 0.0, 1.0)?;
        validate_range("zcr_speech_max", self.zcr_speech_max, 0.0, 1.0)?;
        if self.zcr_speech_min >= self.zcr_speech_max {
            return Err(AutoDuckingDspError::InvalidParameterRelation {
                detail: "zcr_speech_min 必须严格小于 zcr_speech_max",
            });
        }
        validate_range(
            "min_silence_ms",
            f64::from(self.min_silence_ms),
            f64::from(MIN_SILENCE_DURATION_MS),
            f64::from(MAX_SILENCE_DURATION_MS),
        )?;
        if self.keep_pause_ms > self.min_silence_ms {
            return Err(AutoDuckingDspError::InvalidParameterRelation {
                detail: "keep_pause_ms 不能大于 min_silence_ms",
            });
        }
        Ok(())
    }
}
