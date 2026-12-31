use thiserror::Error;

pub const UAV_RT_FFT_SIZE: usize = 256;
pub const UAV_RT_HARMONIC_BINS: usize = 8;
pub const UAV_RT_SPECTRUM_COLS: usize = 48;
pub const UAV_RT_MAX_LAG_SAMPLES: usize = 64;
pub const UAV_RT_DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UavCombDoaDspConfig {
    pub sample_rate_hz: f32,
    pub baseline_m: f32,
    pub speed_of_sound_m_s: f32,
    pub bandpass_low_hz: f32,
    pub bandpass_high_hz: f32,
    pub target_bpf_min_hz: f32,
    pub target_bpf_max_hz: f32,
    pub harmonic_count: usize,
    pub comb_snr_alert_db: f32,
    pub doa_smoothing_alpha: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UavCombDoaTelemetry {
    pub detected_bpf_hz: f32,
    pub comb_snr_db: f32,
    pub matched_harmonics: u8,
    pub estimated_tdoa_samples: f32,
    pub estimated_azimuth_deg: f32,
    pub uav_alert_active: bool,
    pub harmonic_levels_db: [f32; UAV_RT_HARMONIC_BINS],
    pub spectrum_preview_norm: [f32; UAV_RT_SPECTRUM_COLS],
    pub sanitized_sample_count: u32,
    pub processed_samples: u64,
}

impl Default for UavCombDoaTelemetry {
    fn default() -> Self {
        Self {
            detected_bpf_hz: 0.0,
            comb_snr_db: 0.0,
            matched_harmonics: 0,
            estimated_tdoa_samples: 0.0,
            estimated_azimuth_deg: 0.0,
            uav_alert_active: false,
            harmonic_levels_db: [0.0; UAV_RT_HARMONIC_BINS],
            spectrum_preview_norm: [0.0; UAV_RT_SPECTRUM_COLS],
            sanitized_sample_count: 0,
            processed_samples: 0,
        }
    }
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum UavCombDoaDspError {
    #[error("采样率必须为有限正数且位于 8000 至 192000 赫兹之间")]
    InvalidSampleRate,
    #[error("阵列基线孔径、声速或带通滤波范围参数非法")]
    InvalidArrayOrBandpassConfig,
    #[error("桨叶通过频率搜索区间或谐波阶数参数非法")]
    InvalidCombFilterConfig,
    #[error("双通道阵列输入缓冲长度不一致或为空")]
    InvalidDualChannelBuffer,
}

pub(crate) fn validate_config(config: &UavCombDoaDspConfig) -> Result<(), UavCombDoaDspError> {
    if !config.sample_rate_hz.is_finite() || !(8_000.0..=192_000.0).contains(&config.sample_rate_hz)
    {
        return Err(UavCombDoaDspError::InvalidSampleRate);
    }
    let nyquist = config.sample_rate_hz * 0.5;
    if !config.baseline_m.is_finite()
        || config.baseline_m <= 0.0
        || !config.speed_of_sound_m_s.is_finite()
        || config.speed_of_sound_m_s <= 200.0
        || !config.bandpass_low_hz.is_finite()
        || !config.bandpass_high_hz.is_finite()
        || config.bandpass_low_hz <= 0.0
        || config.bandpass_high_hz <= config.bandpass_low_hz
        || config.bandpass_high_hz >= nyquist
    {
        return Err(UavCombDoaDspError::InvalidArrayOrBandpassConfig);
    }
    if !config.target_bpf_min_hz.is_finite()
        || !config.target_bpf_max_hz.is_finite()
        || config.target_bpf_min_hz <= 0.0
        || config.target_bpf_max_hz <= config.target_bpf_min_hz
        || config.harmonic_count == 0
        || config.harmonic_count > UAV_RT_HARMONIC_BINS
        || !config.comb_snr_alert_db.is_finite()
        || config.comb_snr_alert_db <= 0.0
        || !config.doa_smoothing_alpha.is_finite()
        || !(0.01..=1.0).contains(&config.doa_smoothing_alpha)
    {
        return Err(UavCombDoaDspError::InvalidCombFilterConfig);
    }
    Ok(())
}
