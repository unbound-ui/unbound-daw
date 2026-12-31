use thiserror::Error;

pub const MAX_RT_COMBUSTOR_MODES: usize = 8;
pub const COMBUSTOR_SPECTRUM_BINS: usize = 32;
pub const THERMOACOUST_DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThermoacousticRtConfig {
    pub sample_rate_hz: f32,
    pub active_mode_count: usize,
    pub mode_center_freqs_hz: [f32; MAX_RT_COMBUSTOR_MODES],
    pub iq_smoothing_alpha: f32,
    pub rayleigh_window_alpha: f32,
    pub pressure_warn_kpa_rms: f32,
    pub pressure_trip_kpa_rms: f32,
    pub rayleigh_alert_threshold: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ThermoacousticRtTelemetry {
    pub broadband_pressure_kpa_rms: f32,
    pub dominant_mode_index: usize,
    pub dominant_mode_kpa_rms: f32,
    pub mode_amplitudes_kpa_rms: [f32; MAX_RT_COMBUSTOR_MODES],
    pub mode_rayleigh_index: [f32; MAX_RT_COMBUSTOR_MODES],
    pub mode_phase_lag_deg: [f32; MAX_RT_COMBUSTOR_MODES],
    pub global_rayleigh_index: f32,
    pub lco_growth_rate_per_s: f32,
    pub precursor_alert_active: bool,
    pub trip_alert_active: bool,
    pub spectrum_bins_db: [f32; COMBUSTOR_SPECTRUM_BINS],
    pub sanitized_sample_count: u32,
    pub processed_samples: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum ThermoacousticDspError {
    #[error("采样率必须为有限正数且位于 2000 至 96000 赫兹之间")]
    InvalidSampleRate,
    #[error("实时追踪模态数量必须位于 1 至 8 之间且频率低于奈奎斯特上限")]
    InvalidModeConfig,
    #[error("平滑系数或压力保护门限参数非法")]
    InvalidThresholdConfig,
    #[error("动态压力与释热率双通道缓冲为空或长度不一致")]
    InvalidDualChannelBuffer,
}

pub(crate) fn validate_config(
    config: &ThermoacousticRtConfig,
) -> Result<(), ThermoacousticDspError> {
    if !config.sample_rate_hz.is_finite() || !(2_000.0..=96_000.0).contains(&config.sample_rate_hz)
    {
        return Err(ThermoacousticDspError::InvalidSampleRate);
    }
    if !(1..=MAX_RT_COMBUSTOR_MODES).contains(&config.active_mode_count) {
        return Err(ThermoacousticDspError::InvalidModeConfig);
    }
    let nyquist = config.sample_rate_hz * 0.5;
    for &freq in config
        .mode_center_freqs_hz
        .iter()
        .take(config.active_mode_count)
    {
        if !freq.is_finite() || freq <= 0.0 || freq >= nyquist {
            return Err(ThermoacousticDspError::InvalidModeConfig);
        }
    }
    if !config.iq_smoothing_alpha.is_finite()
        || !(0.001..=0.5).contains(&config.iq_smoothing_alpha)
        || !config.rayleigh_window_alpha.is_finite()
        || !(0.001..=0.5).contains(&config.rayleigh_window_alpha)
        || !config.pressure_warn_kpa_rms.is_finite()
        || !config.pressure_trip_kpa_rms.is_finite()
        || config.pressure_warn_kpa_rms <= 0.0
        || config.pressure_trip_kpa_rms <= config.pressure_warn_kpa_rms
        || !config.rayleigh_alert_threshold.is_finite()
        || !(0.0..=1.0).contains(&config.rayleigh_alert_threshold)
    {
        return Err(ThermoacousticDspError::InvalidThresholdConfig);
    }
    Ok(())
}

#[inline]
pub(crate) fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample != 0.0 && sample.abs() < THERMOACOUST_DENORMAL_FLOOR {
        return (0.0, true);
    }
    (sample, false)
}
