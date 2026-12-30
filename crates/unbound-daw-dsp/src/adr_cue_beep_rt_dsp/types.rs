use thiserror::Error;

pub const MAX_ALIGN_DELAY_SAMPLES: usize = 16_384;
pub const DEFAULT_BEEP_FREQ_HZ: f32 = 1000.0;
pub const DEFAULT_BEEP_DURATION_MS: f32 = 50.0;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const Q15_ONE: u16 = 32_768;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdrBeepConfig {
    pub sample_rate_hz: f32,
    pub tone_freq_hz: f32,
    pub beep_duration_ms: f32,
    pub gain_linear: f32,
    pub ramp_ms: f32,
}

impl Default for AdrBeepConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            tone_freq_hz: DEFAULT_BEEP_FREQ_HZ,
            beep_duration_ms: DEFAULT_BEEP_DURATION_MS,
            gain_linear: 0.5,
            ramp_ms: 5.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueBeepKind {
    Countdown,
    RecordIn,
    TwoPop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreRollGateState {
    pub active: bool,
    pub duck_gain_q15: u16,
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum AdrDspError {
    #[error("采样率非法")]
    InvalidSampleRate,
    #[error("提示音频率非法或超过奈奎斯特频率")]
    InvalidToneFrequency,
    #[error("提示音时长非法")]
    InvalidDuration,
    #[error("延迟样本数超出静态缓冲容量: max={max}")]
    DelayOutOfRange { max: usize },
}

pub(crate) fn validate_sample_rate(sample_rate_hz: f32) -> Result<f32, AdrDspError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(AdrDspError::InvalidSampleRate);
    }
    Ok(sample_rate_hz)
}

#[inline]
pub(crate) fn flush_denormal_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < 1.0e-30 {
        0.0
    } else {
        value
    }
}
