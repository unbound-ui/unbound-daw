use thiserror::Error;

pub const DAM_SEEPAGE_LOW_HZ: f32 = 200.0;
pub const DAM_SEEPAGE_HIGH_HZ: f32 = 8_000.0;
pub const DAM_RT_RING_CAPACITY: usize = 512;
pub const DAM_SPECTRUM_BINS: usize = 32;
pub const DAM_DENORMAL_FLOOR: f32 = 1.0e-20;
pub const DAM_MIN_LEVEL_DB: f32 = -120.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamRtDspConfig {
    pub sample_rate_hz: f32,
    pub sta_window_samples: usize,
    pub lta_window_samples: usize,
    pub trigger_ratio: f32,
    pub seepage_alert_rms: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DamRtTelemetry {
    pub seepage_band_rms: f32,
    pub microseismic_rms: f32,
    pub sta_lta_ratio: f32,
    pub ra_value_estimate: f32,
    pub af_khz_estimate: f32,
    pub ae_event_triggered: bool,
    pub seepage_piping_active: bool,
    pub spectrum_bins_db: [f32; DAM_SPECTRUM_BINS],
    pub sanitized_sample_count: u32,
    pub processed_samples: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum DamRtDspError {
    #[error("采样率必须为有限正数")]
    InvalidSampleRate,
    #[error("短时与长时触发窗口参数非法")]
    InvalidWindowConfig,
    #[error("实时输入缓冲为空")]
    EmptyInputBuffer,
}

#[inline]
pub fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample != 0.0 && (sample.is_subnormal() || sample.abs() < DAM_DENORMAL_FLOOR) {
        return (0.0, true);
    }
    (sample, false)
}

#[inline]
pub fn flush_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.is_subnormal() || value.abs() < DAM_DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

pub fn validate_config(config: &DamRtDspConfig) -> Result<(), DamRtDspError> {
    if !config.sample_rate_hz.is_finite() || config.sample_rate_hz <= 0.0 {
        return Err(DamRtDspError::InvalidSampleRate);
    }
    if config.sta_window_samples == 0
        || config.lta_window_samples == 0
        || config.sta_window_samples >= config.lta_window_samples
        || !config.trigger_ratio.is_finite()
        || config.trigger_ratio <= 0.0
        || !config.seepage_alert_rms.is_finite()
        || config.seepage_alert_rms <= 0.0
    {
        return Err(DamRtDspError::InvalidWindowConfig);
    }
    Ok(())
}
