use thiserror::Error;

pub const CRYO_SPECTRUM_BINS: usize = 32;
pub const CRYO_DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CryoRtDspConfig {
    pub sample_rate_hz: f32,
    pub calving_band_low_hz: f32,
    pub calving_band_high_hz: f32,
    pub icequake_band_high_hz: f32,
    pub permafrost_ae_high_hz: f32,
    pub sta_alpha: f32,
    pub lta_alpha: f32,
    pub sta_lta_trigger_threshold: f32,
    pub tremor_flatness_threshold: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CryoRtTelemetry {
    pub calving_band_rms_dbfs: f32,
    pub tremor_band_rms_dbfs: f32,
    pub icequake_band_rms_dbfs: f32,
    pub permafrost_ae_rms_dbfs: f32,
    pub sta_lta_ratio: f32,
    pub spectral_centroid_hz: f32,
    pub spectral_flatness: f32,
    pub icequake_impulse_detected: bool,
    pub calving_energy_accumulator: f32,
    pub tremor_active: bool,
    pub spectrum_bins_dbfs: [f32; CRYO_SPECTRUM_BINS],
    pub sanitized_sample_count: u32,
    pub processed_samples: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum CryoRtDspError {
    #[error("采样率必须为有限正数且位于 200 至 48000 赫兹之间")]
    InvalidSampleRate,
    #[error("冰川与冻土分频带上下限参数非法")]
    InvalidFrequencyBands,
    #[error("短长窗比平滑系数或检测门限超出合法区间")]
    InvalidDetectorConfig,
    #[error("实时地震声学输入缓冲不能为空")]
    EmptyInputBuffer,
}

pub fn validate_config(config: &CryoRtDspConfig) -> Result<(), CryoRtDspError> {
    if !config.sample_rate_hz.is_finite() || !(200.0..=48_000.0).contains(&config.sample_rate_hz) {
        return Err(CryoRtDspError::InvalidSampleRate);
    }
    let nyquist = config.sample_rate_hz * 0.5;
    if !config.calving_band_low_hz.is_finite()
        || !config.calving_band_high_hz.is_finite()
        || !config.icequake_band_high_hz.is_finite()
        || !config.permafrost_ae_high_hz.is_finite()
        || config.calving_band_low_hz <= 0.0
        || config.calving_band_high_hz <= config.calving_band_low_hz
        || config.icequake_band_high_hz <= config.calving_band_high_hz
        || config.permafrost_ae_high_hz <= config.icequake_band_high_hz
        || config.permafrost_ae_high_hz >= nyquist
    {
        return Err(CryoRtDspError::InvalidFrequencyBands);
    }
    if !config.sta_alpha.is_finite()
        || !config.lta_alpha.is_finite()
        || !(0.001..=0.5).contains(&config.sta_alpha)
        || !(0.0001..=0.2).contains(&config.lta_alpha)
        || config.lta_alpha >= config.sta_alpha
        || !config.sta_lta_trigger_threshold.is_finite()
        || config.sta_lta_trigger_threshold <= 1.0
        || !config.tremor_flatness_threshold.is_finite()
        || !(0.0..=1.0).contains(&config.tremor_flatness_threshold)
    {
        return Err(CryoRtDspError::InvalidDetectorConfig);
    }
    Ok(())
}
