use thiserror::Error;

pub const COALSEAM_RT_MAX_BLOCK_FRAMES: usize = 512;
pub const COALSEAM_SPECTRUM_BINS: usize = 32;
pub const COALSEAM_DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoalseamRtConfig {
    pub sample_rate_hz: f32,
    pub roof_low_band_high_hz: f32,
    pub fracture_band_high_hz: f32,
    pub ae_precursor_high_hz: f32,
    pub sta_alpha: f32,
    pub lta_alpha: f32,
    pub sta_lta_trigger_ratio: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CoalseamRtTelemetry {
    pub roof_pressure_rms: f32,
    pub coal_fracture_rms: f32,
    pub ae_precursor_rms: f32,
    pub sta_lta_ratio: f32,
    pub burst_triggered: bool,
    pub block_energy_accum: f32,
    pub spectrum_bins_db: [f32; COALSEAM_SPECTRUM_BINS],
    pub sanitized_sample_count: u32,
    pub overrun_count: u64,
    pub processed_samples: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum CoalseamRtDspError {
    #[error("采样率超出有效区间")]
    InvalidSampleRate,
    #[error("微震分频带上限参数顺序非法")]
    InvalidFrequencyBands,
    #[error("触发平滑系数或门限参数非法")]
    InvalidDetectorConfig,
    #[error("实时微震输入缓冲为空")]
    EmptyInputBuffer,
}

pub fn validate_config(config: &CoalseamRtConfig) -> Result<(), CoalseamRtDspError> {
    if !config.sample_rate_hz.is_finite() || !(100.0..=96_000.0).contains(&config.sample_rate_hz) {
        return Err(CoalseamRtDspError::InvalidSampleRate);
    }
    let nyquist = config.sample_rate_hz * 0.5;
    if !config.roof_low_band_high_hz.is_finite()
        || !config.fracture_band_high_hz.is_finite()
        || !config.ae_precursor_high_hz.is_finite()
        || config.roof_low_band_high_hz <= 0.0
        || config.fracture_band_high_hz <= config.roof_low_band_high_hz
        || config.ae_precursor_high_hz <= config.fracture_band_high_hz
        || config.ae_precursor_high_hz >= nyquist
    {
        return Err(CoalseamRtDspError::InvalidFrequencyBands);
    }
    if !config.sta_alpha.is_finite()
        || !config.lta_alpha.is_finite()
        || !config.sta_lta_trigger_ratio.is_finite()
        || !(0.0005..=0.8).contains(&config.sta_alpha)
        || !(0.00005..=0.4).contains(&config.lta_alpha)
        || config.lta_alpha >= config.sta_alpha
        || config.sta_lta_trigger_ratio <= 1.0
    {
        return Err(CoalseamRtDspError::InvalidDetectorConfig);
    }
    Ok(())
}
