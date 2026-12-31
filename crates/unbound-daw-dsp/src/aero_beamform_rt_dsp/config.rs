use thiserror::Error;

pub const MAX_AERO_RT_CHANNELS: usize = 16;
pub const MAX_AERO_DELAY_SAMPLES: usize = 256;
pub const AERO_DENORMAL_FLOOR: f32 = 1.0e-20;
pub const REF_PRESSURE_PA: f32 = 2.0e-5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AeroBeamformDspConfig {
    pub sample_rate_hz: f32,
    pub channel_count: usize,
    pub mach_number: f32,
    pub enable_diagonal_removal: bool,
    pub delay_samples: [usize; MAX_AERO_RT_CHANNELS],
    pub channel_weights: [f32; MAX_AERO_RT_CHANNELS],
    pub tone_prominence_threshold_db: f32,
}

impl Default for AeroBeamformDspConfig {
    fn default() -> Self {
        let default_channels = 8_usize;
        let mut weights = [0.0_f32; MAX_AERO_RT_CHANNELS];
        let uniform = 1.0_f32 / (default_channels as f32);
        for slot in weights.iter_mut().take(default_channels) {
            *slot = uniform;
        }
        Self {
            sample_rate_hz: 48_000.0,
            channel_count: default_channels,
            mach_number: 0.0,
            enable_diagonal_removal: true,
            delay_samples: [0; MAX_AERO_RT_CHANNELS],
            channel_weights: weights,
            tone_prominence_threshold_db: 6.0,
        }
    }
}

impl AeroBeamformDspConfig {
    pub fn validate(&self) -> Result<(), AeroBeamformDspError> {
        if !self.sample_rate_hz.is_finite() || !(8_000.0..=384_000.0).contains(&self.sample_rate_hz)
        {
            return Err(AeroBeamformDspError::InvalidSampleRate);
        }
        if !(2..=MAX_AERO_RT_CHANNELS).contains(&self.channel_count) {
            return Err(AeroBeamformDspError::InvalidChannelCount);
        }
        if !self.mach_number.is_finite() || !(0.0..0.85).contains(&self.mach_number) {
            return Err(AeroBeamformDspError::InvalidMachNumber);
        }
        if self
            .delay_samples
            .iter()
            .take(self.channel_count)
            .any(|&d| d >= MAX_AERO_DELAY_SAMPLES)
        {
            return Err(AeroBeamformDspError::DelayOutOfRange);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AeroBeamformTelemetry {
    pub beam_rms_pa: f32,
    pub oaspl_db: f32,
    pub diagonal_removed_power: f32,
    pub self_noise_power: f32,
    pub peak_pressure_pa: f32,
    pub tonal_alert_active: bool,
    pub sanitized_sample_count: u32,
    pub processed_samples: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum AeroBeamformDspError {
    #[error("采样率必须为有限正数且位于 8000 至 384000 赫兹之间")]
    InvalidSampleRate,
    #[error("相控阵实时传声器通道数必须位于 2 至 16 之间")]
    InvalidChannelCount,
    #[error("来流马赫数必须位于 0.0 至 0.85 之间")]
    InvalidMachNumber,
    #[error("通道聚焦延迟样本数超出环形缓冲区上限")]
    DelayOutOfRange,
    #[error("输入输出缓冲区通道数或采样长度不一致")]
    BufferLengthMismatch,
}

impl AeroBeamformDspError {
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 至 384000 赫兹之间",
            Self::InvalidChannelCount => "相控阵实时传声器通道数必须位于 2 至 16 之间",
            Self::InvalidMachNumber => "来流马赫数必须位于 0.0 至 0.85 之间",
            Self::DelayOutOfRange => "通道聚焦延迟样本数超出环形缓冲区上限",
            Self::BufferLengthMismatch => "输入输出缓冲区通道数或采样长度不一致",
        }
    }
}
