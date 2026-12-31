use thiserror::Error;

pub const MAX_HYDRO_RT_CHANNELS: usize = 8;
pub const MAX_DELAY_LINE_SAMPLES: usize = 256;
pub const HYDRO_DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HydroSonarDspConfig {
    pub sample_rate_hz: f32,
    pub channel_count: usize,
    pub highpass_cutoff_hz: f32,
    pub transient_threshold_linear: f32,
    pub delay_samples: [usize; MAX_HYDRO_RT_CHANNELS],
    pub channel_weights: [f32; MAX_HYDRO_RT_CHANNELS],
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HydroSonarBlockMetrics {
    pub beam_rms_linear: f32,
    pub beam_rms_dbfs: f32,
    pub beam_peak_linear: f32,
    pub snr_estimate_db: f32,
    pub transient_event_count: u32,
    pub sanitized_sample_count: u32,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum HydroSonarDspError {
    #[error("采样率必须有限且位于 8000 Hz 至 384000 Hz 之间")]
    InvalidSampleRate,
    #[error("实时通道数必须位于 1 至 8 之间")]
    InvalidChannelCount,
    #[error("延迟样本数超出环形缓冲区上限（255）")]
    DelayOutOfRange,
    #[error("高通滤波截止频率参数无效")]
    InvalidFilterCutoff,
    #[error("多通道输入长度与输出缓冲区长度不一致")]
    BufferLengthMismatch,
}

impl HydroSonarDspConfig {
    pub(crate) fn validate(&self) -> Result<(), HydroSonarDspError> {
        if !self.sample_rate_hz.is_finite() || !(8000.0..=384000.0).contains(&self.sample_rate_hz) {
            return Err(HydroSonarDspError::InvalidSampleRate);
        }
        if self.channel_count == 0 || self.channel_count > MAX_HYDRO_RT_CHANNELS {
            return Err(HydroSonarDspError::InvalidChannelCount);
        }
        if self
            .delay_samples
            .iter()
            .any(|&d| d >= MAX_DELAY_LINE_SAMPLES)
        {
            return Err(HydroSonarDspError::DelayOutOfRange);
        }
        let nyquist = self.sample_rate_hz * 0.45;
        if !self.highpass_cutoff_hz.is_finite()
            || self.highpass_cutoff_hz <= 0.0
            || self.highpass_cutoff_hz >= nyquist
        {
            return Err(HydroSonarDspError::InvalidFilterCutoff);
        }
        Ok(())
    }
}
