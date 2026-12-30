use crate::numeric_stability::sanitize_and_clamp_f64;
use crate::smoother::flush_denormal;
use thiserror::Error;

pub const MAX_HUM_HARMONICS: usize = 10;
pub const MAX_AR_ORDER: usize = 16;
pub const DENOISE_FFT_SIZE: usize = 1024;
pub const DENOISE_BINS: usize = 513;
pub const DENOISE_HOP_SIZE: usize = 256;
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const MAX_CHANNELS: usize = 2;
pub const DENORMAL_THRESHOLD_F64: f64 = 1.0e-30;
pub const OUTPUT_SAFETY_CEILING: f64 = 4.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum RestorationDspError {
    #[error("invalid sample rate: {0}")]
    InvalidSampleRate(f64),
    #[error("channel buffer length mismatch: left={left}, right={right}")]
    ChannelLengthMismatch { left: usize, right: usize },
    #[error("invalid config parameter '{field}': {value}")]
    InvalidParameter { field: &'static str, value: f64 },
    #[error("invalid noise fingerprint bin count: expected {expected}, got {actual}")]
    InvalidFingerprintLength { expected: usize, actual: usize },
    #[error("invalid noise fingerprint value at bin {index}: {value}")]
    InvalidFingerprintValue { index: usize, value: f64 },
    #[error("processing buffer exceeds maximum supported size: {0}")]
    BufferTooLarge(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeClickConfig {
    pub enabled: bool,
    pub sensitivity: f64,
    pub threshold_sigma: f64,
    pub max_click_width: usize,
    pub window_radius: usize,
    pub ar_order: usize,
}

impl Default for DeClickConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            sensitivity: 0.65,
            threshold_sigma: 6.0,
            max_click_width: 12,
            window_radius: 24,
            ar_order: 8,
        }
    }
}

impl DeClickConfig {
    pub fn validate(&self) -> Result<(), RestorationDspError> {
        check_finite_range("de_click.sensitivity", self.sensitivity, 0.0, 1.0)?;
        check_finite_range("de_click.threshold_sigma", self.threshold_sigma, 1.0, 30.0)?;
        if !(1..=64).contains(&self.max_click_width) {
            return Err(RestorationDspError::InvalidParameter {
                field: "de_click.max_click_width",
                value: self.max_click_width as f64,
            });
        }
        if !(4..=128).contains(&self.window_radius) {
            return Err(RestorationDspError::InvalidParameter {
                field: "de_click.window_radius",
                value: self.window_radius as f64,
            });
        }
        if !(1..=MAX_AR_ORDER).contains(&self.ar_order) {
            return Err(RestorationDspError::InvalidParameter {
                field: "de_click.ar_order",
                value: self.ar_order as f64,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeClipConfig {
    pub enabled: bool,
    pub auto_threshold: bool,
    pub threshold_linear: f64,
    pub flat_slope_epsilon: f64,
    pub min_run_length: usize,
    pub max_run_length: usize,
    pub makeup_headroom_db: f64,
}

impl Default for DeClipConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_threshold: true,
            threshold_linear: 0.98,
            flat_slope_epsilon: 1.0e-3,
            min_run_length: 2,
            max_run_length: 128,
            makeup_headroom_db: 0.0,
        }
    }
}

impl DeClipConfig {
    pub fn validate(&self) -> Result<(), RestorationDspError> {
        check_finite_range("de_clip.threshold_linear", self.threshold_linear, 0.05, 1.0)?;
        check_finite_range(
            "de_clip.flat_slope_epsilon",
            self.flat_slope_epsilon,
            0.0,
            0.1,
        )?;
        if !(2..=64).contains(&self.min_run_length) {
            return Err(RestorationDspError::InvalidParameter {
                field: "de_clip.min_run_length",
                value: self.min_run_length as f64,
            });
        }
        if !(2..=512).contains(&self.max_run_length) || self.max_run_length < self.min_run_length {
            return Err(RestorationDspError::InvalidParameter {
                field: "de_clip.max_run_length",
                value: self.max_run_length as f64,
            });
        }
        check_finite_range(
            "de_clip.makeup_headroom_db",
            self.makeup_headroom_db,
            -24.0,
            0.0,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeHumConfig {
    pub enabled: bool,
    pub fundamental_hz: f64,
    pub num_harmonics: usize,
    pub q_factor: f64,
    pub adaptive_tracking: bool,
    pub max_drift_hz: f64,
    pub tracking_alpha: f64,
}

impl Default for DeHumConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            fundamental_hz: 50.0,
            num_harmonics: 6,
            q_factor: 35.0,
            adaptive_tracking: false,
            max_drift_hz: 2.5,
            tracking_alpha: 0.05,
        }
    }
}

impl DeHumConfig {
    pub fn validate(&self) -> Result<(), RestorationDspError> {
        check_finite_range("de_hum.fundamental_hz", self.fundamental_hz, 40.0, 70.0)?;
        if !(1..=MAX_HUM_HARMONICS).contains(&self.num_harmonics) {
            return Err(RestorationDspError::InvalidParameter {
                field: "de_hum.num_harmonics",
                value: self.num_harmonics as f64,
            });
        }
        check_finite_range("de_hum.q_factor", self.q_factor, 5.0, 200.0)?;
        check_finite_range("de_hum.max_drift_hz", self.max_drift_hz, 0.0, 5.0)?;
        check_finite_range("de_hum.tracking_alpha", self.tracking_alpha, 0.001, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpectralDeNoiseConfig {
    pub enabled: bool,
    pub learn_mode: bool,
    pub reduction_db: f64,
    pub over_subtraction: f64,
    pub smoothing_alpha: f64,
    pub floor_gain: f64,
}

impl Default for SpectralDeNoiseConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            learn_mode: false,
            reduction_db: 24.0,
            over_subtraction: 1.0,
            smoothing_alpha: 0.98,
            floor_gain: 0.01,
        }
    }
}

impl SpectralDeNoiseConfig {
    pub fn validate(&self) -> Result<(), RestorationDspError> {
        check_finite_range("de_noise.reduction_db", self.reduction_db, 0.0, 60.0)?;
        check_finite_range("de_noise.over_subtraction", self.over_subtraction, 0.5, 4.0)?;
        check_finite_range("de_noise.smoothing_alpha", self.smoothing_alpha, 0.5, 0.999)?;
        check_finite_range("de_noise.floor_gain", self.floor_gain, 1.0e-4, 1.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoiseFingerprint {
    pub sample_rate_hz: f64,
    pub frame_count: u64,
    pub power_spectrum: [f64; DENOISE_BINS],
}

impl NoiseFingerprint {
    pub fn new(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            frame_count: 0,
            power_spectrum: [0.0; DENOISE_BINS],
        }
    }

    pub fn validate(&self) -> Result<(), RestorationDspError> {
        validate_sample_rate(self.sample_rate_hz)?;
        for (index, &value) in self.power_spectrum.iter().enumerate() {
            if !value.is_finite() || value < 0.0 {
                return Err(RestorationDspError::InvalidFingerprintValue { index, value });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RestorationRackTelemetry {
    pub frames_processed: u64,
    pub clicks_detected: u64,
    pub click_samples_repaired: u64,
    pub clip_runs_detected: u64,
    pub clip_samples_repaired: u64,
    pub hum_detected_hz: f64,
    pub hum_notch_gain_db: f64,
    pub denoise_noise_frames: u64,
    pub denoise_avg_gain: f64,
    pub input_peak_linear: f64,
    pub output_peak_linear: f64,
    pub sanitized_non_finite_count: u64,
    pub denormal_flush_count: u64,
}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), RestorationDspError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(RestorationDspError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

pub fn check_finite_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), RestorationDspError> {
    if !value.is_finite() || value < min || value > max {
        return Err(RestorationDspError::InvalidParameter { field, value });
    }
    Ok(())
}

#[inline]
pub fn flush_denormal_f64(value: f64) -> (f64, bool) {
    if value != 0.0 && value.abs() < DENORMAL_THRESHOLD_F64 {
        (0.0, true)
    } else {
        (value, false)
    }
}

#[inline]
pub fn sanitize_f32_to_f64(sample: f32) -> (f64, bool, bool) {
    if !sample.is_finite() {
        return (0.0, true, false);
    }
    let raw = sample as f64;
    let clamped = sanitize_and_clamp_f64(raw, OUTPUT_SAFETY_CEILING);
    let (flushed, was_denormal) = flush_denormal_f64(clamped);
    (flushed, false, was_denormal)
}

#[inline]
pub fn sanitize_f64_to_f32(sample: f64) -> (f32, bool, bool) {
    if !sample.is_finite() {
        return (0.0, true, false);
    }
    let clamped = sanitize_and_clamp_f64(sample, OUTPUT_SAFETY_CEILING);
    let (flushed, was_denormal) = flush_denormal_f64(clamped);
    let as_f32 = flush_denormal(flushed) as f32;
    if !as_f32.is_finite() {
        return (0.0, true, was_denormal);
    }
    (as_f32, false, was_denormal)
}
