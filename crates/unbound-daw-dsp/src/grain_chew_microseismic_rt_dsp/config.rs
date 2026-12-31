use thiserror::Error;

pub const SILO_SPECTRUM_BINS: usize = 32;
pub const SILO_DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SiloRtDspConfig {
    pub sample_rate_hz: f32,
    pub chew_band_low_hz: f32,
    pub chew_band_high_hz: f32,
    pub wall_seismic_high_hz: f32,
    pub chew_threshold_factor: f32,
    pub stick_slip_accel_threshold: f32,
    pub noise_floor_ema_alpha: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SiloRtTelemetry {
    pub chew_band_rms: f32,
    pub chew_noise_floor: f32,
    pub chew_pulse_count_block: u32,
    pub chew_pulse_rate_per_min: f32,
    pub wall_microseismic_rms: f32,
    pub wall_peak_accel: f32,
    pub stick_slip_event_count: u32,
    pub arching_alert_active: bool,
    pub spectrum_bins_db: [f32; SILO_SPECTRUM_BINS],
    pub sanitized_sample_count: u32,
    pub processed_samples: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum SiloRtDspError {
    #[error("采样率必须为有限正数且位于 1000 至 48000 赫兹之间")]
    InvalidSampleRate,
    #[error("咀嚼声带与仓壁微震频带参数非法")]
    InvalidBandConfig,
    #[error("脉冲检出门限或噪声跟踪系数非法")]
    InvalidThresholdConfig,
    #[error("害虫声学与仓壁微震双通道缓冲为空或长度不一致")]
    InvalidDualChannelBuffer,
}

impl SiloRtDspConfig {
    pub fn validate(&self) -> Result<(), SiloRtDspError> {
        if !self.sample_rate_hz.is_finite() || !(1_000.0..=48_000.0).contains(&self.sample_rate_hz)
        {
            return Err(SiloRtDspError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        if !self.chew_band_low_hz.is_finite()
            || !self.chew_band_high_hz.is_finite()
            || !self.wall_seismic_high_hz.is_finite()
            || self.wall_seismic_high_hz <= 0.0
            || self.chew_band_low_hz <= self.wall_seismic_high_hz
            || self.chew_band_high_hz <= self.chew_band_low_hz
            || self.chew_band_high_hz >= nyquist
        {
            return Err(SiloRtDspError::InvalidBandConfig);
        }
        if !self.chew_threshold_factor.is_finite()
            || self.chew_threshold_factor < 1.5
            || !self.stick_slip_accel_threshold.is_finite()
            || self.stick_slip_accel_threshold <= 0.0
            || !self.noise_floor_ema_alpha.is_finite()
            || !(0.0001..=0.25).contains(&self.noise_floor_ema_alpha)
        {
            return Err(SiloRtDspError::InvalidThresholdConfig);
        }
        Ok(())
    }
}
