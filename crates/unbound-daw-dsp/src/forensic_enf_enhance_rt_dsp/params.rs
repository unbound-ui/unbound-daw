use thiserror::Error;

pub const MAX_FORENSIC_NOTCH_HARMONICS: usize = 4;
pub const MAX_FORENSIC_RT_BLOCK_FRAMES: usize = 2048;
pub const FORENSIC_LIMITER_CEILING_DBFS: f32 = -1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForensicAuditionMode {
    OriginalReadOnly,
    EnhancedSpeech,
    IsolatedEnfHumMonitor,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForensicEnfEnhanceRtConfig {
    pub sample_rate_hz: f32,
    pub nominal_grid_hz: f32,
    pub notch_harmonics: usize,
    pub notch_q: f32,
    pub notch_enabled: bool,
    pub speech_hpf_hz: f32,
    pub speech_lpf_hz: f32,
    pub presence_boost_db: f32,
    pub limiter_enabled: bool,
    pub audition_mode: ForensicAuditionMode,
    pub ab_crossfade_ms: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ForensicEnfEnhanceRtTelemetry {
    pub estimated_enf_hz: f32,
    pub enf_deviation_mhz: f32,
    pub enf_carrier_snr_db: f32,
    pub input_rms_dbfs: f32,
    pub output_rms_dbfs: f32,
    pub limiter_gain_reduction_db: f32,
    pub sanitized_sample_count: u32,
    pub processed_frames: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ForensicEnfDspError {
    #[error("采样率非法：必须位于 8000 至 192000 赫兹之间")]
    InvalidSampleRate,
    #[error("电网标称频率非法：仅支持 50 赫兹或 60 赫兹标准")]
    InvalidNominalGridFrequency,
    #[error("陷波阶数、滤波器截止频率或交叉淡化参数非法")]
    InvalidFilterParameter,
    #[error("输入输出缓冲区长度不匹配或超出单块最大帧数上限")]
    BufferShapeMismatch,
}

pub fn validate_config(config: ForensicEnfEnhanceRtConfig) -> Result<(), ForensicEnfDspError> {
    if !config.sample_rate_hz.is_finite()
        || config.sample_rate_hz < 8_000.0
        || config.sample_rate_hz > 192_000.0
    {
        return Err(ForensicEnfDspError::InvalidSampleRate);
    }

    let is_50 = (config.nominal_grid_hz - 50.0).abs() <= 1.0e-3;
    let is_60 = (config.nominal_grid_hz - 60.0).abs() <= 1.0e-3;
    if !config.nominal_grid_hz.is_finite() || (!is_50 && !is_60) {
        return Err(ForensicEnfDspError::InvalidNominalGridFrequency);
    }

    if config.notch_harmonics > MAX_FORENSIC_NOTCH_HARMONICS {
        return Err(ForensicEnfDspError::InvalidFilterParameter);
    }

    if !config.notch_q.is_finite() || config.notch_q < 0.5 || config.notch_q > 100.0 {
        return Err(ForensicEnfDspError::InvalidFilterParameter);
    }

    let max_cutoff = config.sample_rate_hz * 0.45;
    if !config.speech_hpf_hz.is_finite()
        || !config.speech_lpf_hz.is_finite()
        || config.speech_hpf_hz < 20.0
        || config.speech_lpf_hz > max_cutoff
        || config.speech_hpf_hz >= config.speech_lpf_hz
    {
        return Err(ForensicEnfDspError::InvalidFilterParameter);
    }

    if !config.presence_boost_db.is_finite()
        || config.presence_boost_db < -12.0
        || config.presence_boost_db > 12.0
    {
        return Err(ForensicEnfDspError::InvalidFilterParameter);
    }

    if !config.ab_crossfade_ms.is_finite()
        || config.ab_crossfade_ms < 0.0
        || config.ab_crossfade_ms > 500.0
    {
        return Err(ForensicEnfDspError::InvalidFilterParameter);
    }

    Ok(())
}

pub fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample != 0.0 && sample.abs() < 1.0e-20 {
        return (0.0, true);
    }
    (sample, false)
}

pub fn linear_to_dbfs(linear: f32) -> f32 {
    if linear <= 1.0e-12 || !linear.is_finite() {
        -120.0
    } else {
        (20.0 * linear.log10()).max(-120.0)
    }
}
