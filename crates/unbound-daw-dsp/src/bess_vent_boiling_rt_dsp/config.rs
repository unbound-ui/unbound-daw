use thiserror::Error;

pub const BESS_AE_WINDOW_LEN: usize = 256;
pub const BESS_AE_BAND_COUNT: usize = 4;
pub const BESS_DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BessRtDspConfig {
    pub sample_rate_hz: f32,
    pub boiling_hf_low_hz: f32,
    pub boiling_ratio_threshold: f32,
    pub venting_crest_threshold: f32,
    pub venting_kurtosis_threshold: f32,
    pub floor_ema_alpha: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BessRtDspMetrics {
    pub rms_energy: f32,
    pub peak_abs: f32,
    pub crest_factor: f32,
    pub kurtosis: f32,
    pub band_energy: [f32; BESS_AE_BAND_COUNT],
    pub boiling_hf_lf_ratio: f32,
    pub boiling_triggered: bool,
    pub valve_vent_triggered: bool,
    pub sanitized_sample_count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum BessRtDspError {
    #[error("采样率必须为有限正数且位于有效范围内")]
    InvalidSampleRate,
    #[error("沸腾频带或告警门限参数非法")]
    InvalidThresholdConfig,
    #[error("实时采集输入缓冲为空")]
    EmptyInputBuffer,
}

pub fn validate_config(config: &BessRtDspConfig) -> Result<(), BessRtDspError> {
    if !config.sample_rate_hz.is_finite()
        || config.sample_rate_hz < 100.0
        || config.sample_rate_hz > 2_000_000.0
    {
        return Err(BessRtDspError::InvalidSampleRate);
    }

    let nyquist = config.sample_rate_hz * 0.5;
    if !config.boiling_hf_low_hz.is_finite()
        || config.boiling_hf_low_hz <= 0.0
        || config.boiling_hf_low_hz >= nyquist
    {
        return Err(BessRtDspError::InvalidThresholdConfig);
    }

    if !config.boiling_ratio_threshold.is_finite() || config.boiling_ratio_threshold <= 0.0 {
        return Err(BessRtDspError::InvalidThresholdConfig);
    }

    if !config.venting_crest_threshold.is_finite() || config.venting_crest_threshold <= 1.0 {
        return Err(BessRtDspError::InvalidThresholdConfig);
    }

    if !config.venting_kurtosis_threshold.is_finite() || config.venting_kurtosis_threshold <= 1.0 {
        return Err(BessRtDspError::InvalidThresholdConfig);
    }

    if !config.floor_ema_alpha.is_finite()
        || config.floor_ema_alpha <= 0.0
        || config.floor_ema_alpha > 1.0
    {
        return Err(BessRtDspError::InvalidThresholdConfig);
    }

    Ok(())
}
