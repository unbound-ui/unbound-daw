use thiserror::Error;

pub const OAE_DENORMAL_FLOOR: f32 = 1.0e-20;
pub const MAX_PROBE_FREQ_HZ: f32 = 12_000.0;
pub const MIN_SAMPLE_RATE_HZ: f32 = 16_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudiometryOaeDspConfig {
    pub sample_rate_hz: f32,
    pub f1_hz: f32,
    pub f2_hz: f32,
    pub l1_amplitude: f32,
    pub l2_amplitude: f32,
    pub envelope_smoothing_alpha: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OaeProbeTelemetry {
    pub dp_freq_hz: f32,
    pub dp_level_dbfs: f32,
    pub noise_floor_dbfs: f32,
    pub snr_db: f32,
    pub teoae_reproducibility: f32,
    pub sanitized_sample_count: u32,
    pub processed_samples: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum AudiometryOaeDspError {
    #[error("采样率必须为有限正数且位于 16000 至 192000 赫兹之间")]
    InvalidSampleRate,
    #[error("双音刺激频率关系非法：必须满足第一频率小于第二频率且低于奈奎斯特频率")]
    InvalidStimulusFrequencies,
    #[error("刺激输出缓冲区与采集输入缓冲区长度不一致")]
    BufferLengthMismatch,
}

pub(crate) fn validate_config(config: AudiometryOaeDspConfig) -> Result<(), AudiometryOaeDspError> {
    if !config.sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&config.sample_rate_hz)
    {
        return Err(AudiometryOaeDspError::InvalidSampleRate);
    }
    let nyquist = config.sample_rate_hz * 0.5;
    if !config.f1_hz.is_finite()
        || !config.f2_hz.is_finite()
        || config.f1_hz <= 0.0
        || config.f2_hz <= config.f1_hz
        || config.f2_hz >= nyquist
        || config.f2_hz > MAX_PROBE_FREQ_HZ
    {
        return Err(AudiometryOaeDspError::InvalidStimulusFrequencies);
    }
    Ok(())
}

pub(crate) fn sanitize_amplitude(raw: f32) -> f32 {
    if raw.is_finite() {
        raw.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub(crate) fn sanitize_alpha(raw: f32) -> f32 {
    if raw.is_finite() {
        raw.clamp(1.0e-4, 0.25)
    } else {
        0.005
    }
}
