use thiserror::Error;

pub const GCC_PHAT_FFT_SIZE: usize = 256;
pub const GCC_PHAT_MAX_LAG_SAMPLES: usize = 120;
pub const GCC_PHAT_CURVE_BINS: usize = 65;
pub const PIPE_LEAK_DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PipeGccPhatDspConfig {
    pub sample_rate_hz: f32,
    pub bandpass_low_hz: f32,
    pub bandpass_high_hz: f32,
    pub max_search_lag_samples: usize,
    pub phat_whitening_epsilon: f32,
    pub cross_spec_smoothing_alpha: f32,
    pub coherence_alert_threshold: f32,
    pub psr_alert_threshold_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PipeLeakCorrelatorTelemetry {
    pub estimated_lag_samples: f32,
    pub estimated_tdoa_ms: f32,
    pub peak_correlation_norm: f32,
    pub peak_to_sidelobe_db: f32,
    pub mean_band_coherence: f32,
    pub upstream_rms_dbfs: f32,
    pub downstream_rms_dbfs: f32,
    pub leak_alert_active: bool,
    pub correlation_curve_norm: [f32; GCC_PHAT_CURVE_BINS],
    pub sanitized_sample_count: u32,
    pub processed_samples: u64,
}

impl Default for PipeLeakCorrelatorTelemetry {
    fn default() -> Self {
        Self {
            estimated_lag_samples: 0.0,
            estimated_tdoa_ms: 0.0,
            peak_correlation_norm: 0.0,
            peak_to_sidelobe_db: 0.0,
            mean_band_coherence: 0.0,
            upstream_rms_dbfs: 0.0,
            downstream_rms_dbfs: 0.0,
            leak_alert_active: false,
            correlation_curve_norm: [0.0; GCC_PHAT_CURVE_BINS],
            sanitized_sample_count: 0,
            processed_samples: 0,
        }
    }
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum PipeCorrelatorDspError {
    #[error("采样率必须为有限正数且位于 2000 至 192000 赫兹之间")]
    InvalidSampleRate,
    #[error("带通预滤波上下限频率参数非法")]
    InvalidBandpassRange,
    #[error("互相关最大搜索时延点数或白化参数非法")]
    InvalidCorrelatorConfig,
    #[error("上下游双传感器输入缓冲长度不一致或为空")]
    InvalidDualChannelBuffer,
}

pub fn validate_config(config: &PipeGccPhatDspConfig) -> Result<(), PipeCorrelatorDspError> {
    if !config.sample_rate_hz.is_finite() || !(2_000.0..=192_000.0).contains(&config.sample_rate_hz)
    {
        return Err(PipeCorrelatorDspError::InvalidSampleRate);
    }
    let nyquist = config.sample_rate_hz * 0.5;
    if !config.bandpass_low_hz.is_finite()
        || !config.bandpass_high_hz.is_finite()
        || config.bandpass_low_hz <= 0.0
        || config.bandpass_high_hz <= config.bandpass_low_hz
        || config.bandpass_high_hz >= nyquist
    {
        return Err(PipeCorrelatorDspError::InvalidBandpassRange);
    }
    if config.max_search_lag_samples == 0
        || config.max_search_lag_samples > GCC_PHAT_MAX_LAG_SAMPLES
        || !config.phat_whitening_epsilon.is_finite()
        || config.phat_whitening_epsilon <= 0.0
        || !config.cross_spec_smoothing_alpha.is_finite()
        || !(0.01..=1.0).contains(&config.cross_spec_smoothing_alpha)
        || !config.coherence_alert_threshold.is_finite()
        || !(0.0..=1.0).contains(&config.coherence_alert_threshold)
        || !config.psr_alert_threshold_db.is_finite()
        || config.psr_alert_threshold_db <= 0.0
    {
        return Err(PipeCorrelatorDspError::InvalidCorrelatorConfig);
    }
    Ok(())
}
