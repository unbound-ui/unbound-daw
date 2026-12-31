pub const MAX_ARRAY_CHANNELS: usize = 8;
pub const MAX_DELAY_BUFFER_LEN: usize = 256;
pub const MAX_RT_TRIGGER_CAPACITY: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerConfigError {
    InvalidSampleRate,
    InvalidChannelCount,
    InvalidWindowLength,
    InvalidHysteresis,
    InvalidBandpass,
}

impl TriggerConfigError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为正且为有限浮点数",
            Self::InvalidChannelCount => "阵元通道数必须在 1 至 8 之间",
            Self::InvalidWindowLength => "短时窗长度必须大于零且严格小于长时窗长度",
            Self::InvalidHysteresis => "触发比值门限必须严格大于解除比值门限",
            Self::InvalidBandpass => "带通截止频率必须满足 0 < 低频 < 高频 < 奈奎斯特频率",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InfrasoundDetectorConfig {
    pub sample_rate_hz: f32,
    pub channel_count: usize,
    pub bandpass_low_hz: f32,
    pub bandpass_high_hz: f32,
    pub sta_samples: usize,
    pub lta_samples: usize,
    pub trigger_ratio: f32,
    pub detrigger_ratio: f32,
    pub min_event_samples: u32,
    pub array_spacing_m: f32,
}

impl Default for InfrasoundDetectorConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 100.0,
            channel_count: 4,
            bandpass_low_hz: 0.05,
            bandpass_high_hz: 12.0,
            sta_samples: 100,
            lta_samples: 2000,
            trigger_ratio: 4.0,
            detrigger_ratio: 1.8,
            min_event_samples: 150,
            array_spacing_m: 120.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtInfrasoundTrigger {
    pub start_sample: u64,
    pub duration_samples: u32,
    pub peak_stalta_ratio: f32,
    pub estimated_azimuth_deg: f32,
    pub estimated_slowness_s_per_km: f32,
    pub coherence_score: f32,
    pub peak_abs_amplitude: f32,
}

impl RtInfrasoundTrigger {
    pub(crate) const fn empty() -> Self {
        Self {
            start_sample: 0,
            duration_samples: 0,
            peak_stalta_ratio: 0.0,
            estimated_azimuth_deg: 0.0,
            estimated_slowness_s_per_km: 0.0,
            coherence_score: 0.0,
            peak_abs_amplitude: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtArrayTelemetry {
    pub stalta_ratio: f32,
    pub rms_amplitude: f32,
    pub coherence_score: f32,
    pub azimuth_deg: f32,
    pub slowness_s_per_km: f32,
    pub in_trigger: bool,
    pub queued_trigger_count: u32,
    pub dropped_trigger_count: u32,
}

pub(crate) fn validate_config(config: &InfrasoundDetectorConfig) -> Result<(), TriggerConfigError> {
    if !config.sample_rate_hz.is_finite() || config.sample_rate_hz <= 0.0 {
        return Err(TriggerConfigError::InvalidSampleRate);
    }
    if config.channel_count == 0 || config.channel_count > MAX_ARRAY_CHANNELS {
        return Err(TriggerConfigError::InvalidChannelCount);
    }
    if config.sta_samples == 0 || config.sta_samples >= config.lta_samples {
        return Err(TriggerConfigError::InvalidWindowLength);
    }
    if !config.trigger_ratio.is_finite()
        || !config.detrigger_ratio.is_finite()
        || config.trigger_ratio <= config.detrigger_ratio
        || config.detrigger_ratio <= 0.0
    {
        return Err(TriggerConfigError::InvalidHysteresis);
    }
    let nyquist = config.sample_rate_hz * 0.5;
    if !config.bandpass_low_hz.is_finite()
        || !config.bandpass_high_hz.is_finite()
        || config.bandpass_low_hz <= 0.0
        || config.bandpass_low_hz >= config.bandpass_high_hz
        || config.bandpass_high_hz >= nyquist
    {
        return Err(TriggerConfigError::InvalidBandpass);
    }
    Ok(())
}
