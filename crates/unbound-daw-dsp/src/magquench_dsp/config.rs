use thiserror::Error;

pub const MAGQUENCH_RT_SPECTRUM_BINS: usize = 32;
pub const MAGQUENCH_RT_MAX_FRAMES: usize = 512;
pub const MAGQUENCH_DENORMAL_FLOOR: f32 = 1.0e-20;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const NYQUIST_MARGIN_RATIO: f32 = 0.98;
const MIN_BOILING_FLOOR_DB: f32 = -120.0;
const MAX_BOILING_FLOOR_DB: f32 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MagquenchRtConfig {
    pub sample_rate_hz: f32,
    pub ae_bp_low_hz: f32,
    pub ae_bp_high_hz: f32,
    pub boiling_band_high_hz: f32,
    pub burst_crest_threshold: f32,
    pub boiling_floor_threshold_db: f32,
    pub floor_ema_alpha: f32,
}

impl Default for MagquenchRtConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            ae_bp_low_hz: 4_000.0,
            ae_bp_high_hz: 18_000.0,
            boiling_band_high_hz: 2_500.0,
            burst_crest_threshold: 3.2,
            boiling_floor_threshold_db: -35.0,
            floor_ema_alpha: 0.15,
        }
    }
}

impl MagquenchRtConfig {
    pub fn validate(&self) -> Result<(), MagquenchRtDspError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(MagquenchRtDspError::InvalidSampleRate);
        }

        let max_band_hz = 0.5 * self.sample_rate_hz * NYQUIST_MARGIN_RATIO;
        if !self.ae_bp_low_hz.is_finite()
            || !self.ae_bp_high_hz.is_finite()
            || !self.boiling_band_high_hz.is_finite()
            || self.ae_bp_low_hz <= 0.0
            || self.ae_bp_high_hz <= self.ae_bp_low_hz
            || self.ae_bp_high_hz >= max_band_hz
            || self.boiling_band_high_hz <= 0.0
            || self.boiling_band_high_hz >= max_band_hz
        {
            return Err(MagquenchRtDspError::InvalidBandConfig);
        }

        if !self.burst_crest_threshold.is_finite()
            || self.burst_crest_threshold <= 1.0
            || !self.boiling_floor_threshold_db.is_finite()
            || self.boiling_floor_threshold_db < MIN_BOILING_FLOOR_DB
            || self.boiling_floor_threshold_db > MAX_BOILING_FLOOR_DB
            || !self.floor_ema_alpha.is_finite()
            || self.floor_ema_alpha <= 0.0
            || self.floor_ema_alpha >= 1.0
        {
            return Err(MagquenchRtDspError::InvalidThresholdConfig);
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MagquenchRtTelemetry {
    pub ae_band_rms: f32,
    pub ae_peak_amplitude: f32,
    pub ae_crest_factor: f32,
    pub burst_count_block: u32,
    pub boiling_floor_db: f32,
    pub boiling_onset_flag: bool,
    pub spectrum_bins_db: [f32; MAGQUENCH_RT_SPECTRUM_BINS],
    pub sanitized_sample_count: u32,
    pub overrun_count: u64,
    pub processed_samples: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum MagquenchRtDspError {
    #[error("采样率必须为有限正数且位于 8000 至 192000 赫兹之间")]
    InvalidSampleRate,
    #[error("声发射带通或沸腾监测频带参数非法")]
    InvalidBandConfig,
    #[error("突波门限或底噪平滑系数非法")]
    InvalidThresholdConfig,
    #[error("主备双通道采集缓冲为空或长度不一致")]
    InvalidDualChannelBuffer,
}
