pub const MAX_NOTCH_BANDS: usize = 4;
pub const MAX_CROSSFADE_MS: f32 = 10.0;
pub const DEFAULT_HPF_HZ: f32 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorRouteTarget {
    Floor,
    Relay,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotchBandConfig {
    pub enabled: bool,
    pub center_hz: f32,
    pub q_factor: f32,
    pub attenuation_db: f32,
}

impl Default for NotchBandConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            center_hz: 1000.0,
            q_factor: 8.0,
            attenuation_db: 12.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InterpDspConfig {
    pub sample_rate_hz: f32,
    pub crossfade_ms: f32,
    pub cough_ramp_ms: f32,
    pub hpf_cutoff_hz: f32,
    pub shock_ceiling_dbfs: f32,
    pub shock_release_ms: f32,
    pub notch_bands: [NotchBandConfig; MAX_NOTCH_BANDS],
}

impl Default for InterpDspConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            crossfade_ms: 5.0,
            cough_ramp_ms: 10.0,
            hpf_cutoff_hz: DEFAULT_HPF_HZ,
            shock_ceiling_dbfs: -1.0,
            shock_release_ms: 80.0,
            notch_bands: [NotchBandConfig::default(); MAX_NOTCH_BANDS],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InterpDspMeterSnapshot {
    pub output_peak_dbfs: f32,
    pub output_rms_dbfs: f32,
    pub shock_gain_reduction_db: f32,
    pub shock_trigger_count: u32,
    pub cough_gain_linear: f32,
    pub crossfade_position: f32,
    pub sanitized_sample_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InterpDspError {
    InvalidSampleRate,
    CrossfadeDurationOutOfRange,
    CoughRampOutOfRange,
    ShockCeilingOutOfRange,
    BufferLengthMismatch { expected: usize, actual: usize },
}

impl std::fmt::Display for InterpDspError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                write!(f, "采样率必须在 8000 Hz 至 192000 Hz 之间")
            }
            Self::CrossfadeDurationOutOfRange => {
                write!(f, "中继交叉淡变时长必须在 0.5 ms 至 10.0 ms 之间")
            }
            Self::CoughRampOutOfRange => {
                write!(f, "咳嗽静音斜坡时长必须在 1.0 ms 至 25.0 ms 之间")
            }
            Self::ShockCeilingOutOfRange => {
                write!(f, "防声震限幅门限必须在 -24.0 dBFS 至 -0.1 dBFS 之间")
            }
            Self::BufferLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "音频缓冲区长度不一致：期望 {} 采样点，实际 {}",
                    expected, actual
                )
            }
        }
    }
}

impl std::error::Error for InterpDspError {}

pub fn validate_config(config: &InterpDspConfig) -> Result<(), InterpDspError> {
    if !config.sample_rate_hz.is_finite()
        || config.sample_rate_hz < 8000.0
        || config.sample_rate_hz > 192000.0
    {
        return Err(InterpDspError::InvalidSampleRate);
    }
    if !config.crossfade_ms.is_finite()
        || config.crossfade_ms < 0.5
        || config.crossfade_ms > MAX_CROSSFADE_MS
    {
        return Err(InterpDspError::CrossfadeDurationOutOfRange);
    }
    if !config.cough_ramp_ms.is_finite()
        || config.cough_ramp_ms < 1.0
        || config.cough_ramp_ms > 25.0
    {
        return Err(InterpDspError::CoughRampOutOfRange);
    }
    if !config.shock_ceiling_dbfs.is_finite()
        || config.shock_ceiling_dbfs < -24.0
        || config.shock_ceiling_dbfs > -0.1
    {
        return Err(InterpDspError::ShockCeilingOutOfRange);
    }
    Ok(())
}
