use thiserror::Error;

pub const KILN_RT_SPECTRUM_BINS: usize = 32;
pub const KILN_RT_MAX_FRAMES: usize = 512;
pub const KILN_DENORMAL_FLOOR: f32 = 1.0e-20;
pub const KILN_MIN_SAMPLE_RATE_HZ: f32 = 2_000.0;
pub const KILN_MAX_SAMPLE_RATE_HZ: f32 = 96_000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KilnRtDspConfig {
    pub sample_rate_hz: f32,
    pub spall_bp_low_hz: f32,
    pub spall_bp_high_hz: f32,
    pub burner_rumble_high_hz: f32,
    pub spall_crest_threshold: f32,
    pub burner_surge_rms_threshold: f32,
    pub noise_floor_alpha: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct KilnRtTelemetry {
    pub spall_band_rms: f32,
    pub spall_peak_impact: f32,
    pub spall_crest_factor: f32,
    pub spall_event_count_block: u32,
    pub burner_band_rms: f32,
    pub burner_surge_flag: bool,
    pub spectrum_bins_db: [f32; KILN_RT_SPECTRUM_BINS],
    pub sanitized_sample_count: u32,
    pub overrun_count: u64,
    pub processed_samples: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum KilnRtDspError {
    #[error("采样率必须为有限正数且位于 2000 至 96000 赫兹之间")]
    InvalidSampleRate,
    #[error("剥落声带与燃烧脉动频带参数非法")]
    InvalidBandConfig,
    #[error("冲击门限或噪声跟踪系数非法")]
    InvalidThresholdConfig,
    #[error("壳体声发射与燃烧声学双通道缓冲为空或长度不一致")]
    InvalidDualChannelBuffer,
}

pub fn validate_config(config: &KilnRtDspConfig) -> Result<(), KilnRtDspError> {
    if !config.sample_rate_hz.is_finite()
        || !(KILN_MIN_SAMPLE_RATE_HZ..=KILN_MAX_SAMPLE_RATE_HZ).contains(&config.sample_rate_hz)
    {
        return Err(KilnRtDspError::InvalidSampleRate);
    }

    let nyquist_limit = config.sample_rate_hz * 0.48;
    if !config.spall_bp_low_hz.is_finite()
        || !config.spall_bp_high_hz.is_finite()
        || !config.burner_rumble_high_hz.is_finite()
        || config.spall_bp_low_hz <= 0.0
        || config.spall_bp_low_hz >= config.spall_bp_high_hz
        || config.spall_bp_high_hz >= nyquist_limit
        || config.burner_rumble_high_hz <= 0.0
        || config.burner_rumble_high_hz >= nyquist_limit
    {
        return Err(KilnRtDspError::InvalidBandConfig);
    }

    if !config.spall_crest_threshold.is_finite()
        || !config.burner_surge_rms_threshold.is_finite()
        || !config.noise_floor_alpha.is_finite()
        || config.spall_crest_threshold <= 1.0
        || config.burner_surge_rms_threshold <= 0.0
        || config.noise_floor_alpha <= 0.0
        || config.noise_floor_alpha > 1.0
    {
        return Err(KilnRtDspError::InvalidThresholdConfig);
    }

    Ok(())
}
