use thiserror::Error;

pub const DENORMAL_FLOOR: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaultDiagDspConfig {
    pub sample_rate_hz: f32,
    pub bandpass_low_hz: f32,
    pub bandpass_high_hz: f32,
    pub envelope_lpf_hz: f32,
    pub impact_threshold_linear: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FaultDiagBlockMetrics {
    pub rms_linear: f32,
    pub rms_dbfs: f32,
    pub peak_linear: f32,
    pub crest_factor: f32,
    pub kurtosis: f32,
    pub impact_event_count: u32,
    pub sanitized_sample_count: u32,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum FaultDiagDspError {
    #[error("采样率必须有限且位于 8000 Hz 至 384000 Hz 之间")]
    InvalidSampleRate,
    #[error("带通滤波器频率参数无效")]
    InvalidBandpassRange,
    #[error("包络低通截止频率无效")]
    InvalidEnvelopeCutoff,
    #[error("输入与输出缓冲区长度不一致")]
    BufferLengthMismatch,
}

pub(crate) fn validate_config(config: &FaultDiagDspConfig) -> Result<(), FaultDiagDspError> {
    if !config.sample_rate_hz.is_finite()
        || config.sample_rate_hz < 8000.0
        || config.sample_rate_hz > 384000.0
    {
        return Err(FaultDiagDspError::InvalidSampleRate);
    }
    let nyquist = config.sample_rate_hz * 0.45;
    if !config.bandpass_low_hz.is_finite()
        || !config.bandpass_high_hz.is_finite()
        || config.bandpass_low_hz <= 0.0
        || config.bandpass_high_hz <= config.bandpass_low_hz
        || config.bandpass_high_hz >= nyquist
    {
        return Err(FaultDiagDspError::InvalidBandpassRange);
    }
    if !config.envelope_lpf_hz.is_finite()
        || config.envelope_lpf_hz <= 0.0
        || config.envelope_lpf_hz >= nyquist
    {
        return Err(FaultDiagDspError::InvalidEnvelopeCutoff);
    }
    Ok(())
}

#[inline]
pub(crate) fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample != 0.0 && sample.abs() < DENORMAL_FLOOR {
        return (0.0, true);
    }
    (sample, false)
}

#[inline]
pub(crate) fn flush_state(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}
