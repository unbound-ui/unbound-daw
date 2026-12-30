pub mod allpass_comp;
pub mod crossfeed;
pub mod processor;
pub mod response_eval;
pub mod speaker_sim;

#[cfg(test)]
mod tests;

pub use allpass_comp::{AllpassCompConfig, AllpassCompensator};
pub use crossfeed::{
    BauerMeierCrossfeed, CrossfeedConfig, CrossfeedPreset, DEFAULT_ITD_US, DEFAULT_SHADOW_HZ,
    MAX_FEED_LEVEL_DB, MAX_ITD_US, MAX_SHADOW_HZ, MIN_FEED_LEVEL_DB, MIN_ITD_US, MIN_SHADOW_HZ,
};
pub use processor::{HeadphoneCrossfeedProcessor, HeadphoneSuiteConfig, HeadphoneSuiteTelemetry};
pub use response_eval::{
    Complex64, FreqResponsePoint, ResponseCurveTarget, evaluate_biquad, evaluate_biquad_cascade,
    evaluate_crossfeed_contralateral, evaluate_crossfeed_ipsilateral, evaluate_crossfeed_mono_sum,
    evaluate_early_reflections, evaluate_log_grid, evaluate_log_grid_into,
    evaluate_speaker_sim_response, evaluate_suite_mono_response, generate_log_frequencies_into,
};
pub use speaker_sim::{
    BiquadCoeffs, BiquadSection, EarlyReflectionTap, MAX_EARLY_REFLECTION_DELAY_SAMPLES,
    MonitorSimMode, SPEAKER_SIM_STAGES, SpeakerSimConfig, SpeakerSimulator,
    monitor_mode_biquad_coeffs, monitor_mode_early_reflections,
};

use thiserror::Error;

pub const FTZ_THRESHOLD_F32: f32 = 1e-24;
pub const FTZ_THRESHOLD_F64: f64 = 1e-24;
pub const SAFETY_CEILING_DBFS: f32 = 18.0;
pub const SAFETY_CEILING_LINEAR: f32 = 7.943_282;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const DEFAULT_SMOOTHING_TAU_MS: f64 = 5.0;
pub const MODE_CROSSFADE_MS: f64 = 15.0;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum HeadphoneCrossfeedError {
    #[error("invalid sample rate: {0} Hz (must be finite and in 8000..=384000 Hz)")]
    InvalidSampleRate(f64),
    #[error("stereo buffer length mismatch: left={left}, right={right}")]
    StereoLengthMismatch { left: usize, right: usize },
    #[error("interleaved buffer length must be even, got {0}")]
    OddInterleavedLength(usize),
    #[error("invalid frequency range: min={min_hz}, max={max_hz}")]
    InvalidFrequencyRange { min_hz: f64, max_hz: f64 },
}

#[inline]
pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<f64, HeadphoneCrossfeedError> {
    if sample_rate_hz.is_finite()
        && (MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        Ok(sample_rate_hz)
    } else {
        Err(HeadphoneCrossfeedError::InvalidSampleRate(sample_rate_hz))
    }
}

#[inline]
pub fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < FTZ_THRESHOLD_F32 {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < FTZ_THRESHOLD_F64 {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn clamp_safe_output(value: f32) -> f32 {
    sanitize_f32(value).clamp(-SAFETY_CEILING_LINEAR, SAFETY_CEILING_LINEAR)
}

#[inline]
pub fn db_to_linear_f64(db: f64) -> f64 {
    if !db.is_finite() {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

#[inline]
pub fn linear_to_db_f64(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 1e-12 {
        -240.0
    } else {
        20.0 * linear.log10()
    }
}

#[inline]
pub fn exp_smoothing_alpha(tau_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (tau_ms.max(0.1) * 0.001 * sample_rate_hz.max(1.0)).max(1.0);
    (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0)
}
