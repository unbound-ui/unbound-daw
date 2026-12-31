use thiserror::Error;

pub const PAM_DENORMAL_FLOOR: f32 = 1.0e-20;
pub const PAM_BAND_COUNT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CetaceanPamDspConfig {
    pub sample_rate_hz: f32,
    pub click_tk_threshold: f32,
    pub moan_energy_ratio_threshold: f32,
    pub moan_low_alpha: f32,
    pub noise_floor_alpha: f32,
    pub shutdown_hold_samples: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CetaceanPamTelemetry {
    pub click_peak_tk: f32,
    pub click_count_in_block: u32,
    pub estimated_ici_ms: f32,
    pub moan_energy_ratio: f32,
    pub click_detected: bool,
    pub moan_detected: bool,
    pub exclusion_alert_active: bool,
    pub sanitized_sample_count: u32,
    pub processed_samples: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum CetaceanPamDspError {
    #[error("采样率必须为有限正数且位于 8000 至 384000 赫兹之间")]
    InvalidSampleRate,
    #[error("检测门限参数必须为有限正数")]
    InvalidThreshold,
    #[error("平滑系数必须位于零与一之间")]
    InvalidSmoothingAlpha,
    #[error("输入采样缓冲区为空")]
    EmptyInputBuffer,
}

impl CetaceanPamDspConfig {
    pub fn validate(&self) -> Result<(), CetaceanPamDspError> {
        if !self.sample_rate_hz.is_finite() || !(8_000.0..=384_000.0).contains(&self.sample_rate_hz)
        {
            return Err(CetaceanPamDspError::InvalidSampleRate);
        }
        if !self.click_tk_threshold.is_finite()
            || self.click_tk_threshold <= 0.0
            || !self.moan_energy_ratio_threshold.is_finite()
            || self.moan_energy_ratio_threshold <= 0.0
        {
            return Err(CetaceanPamDspError::InvalidThreshold);
        }
        if !self.moan_low_alpha.is_finite()
            || !(0.0..=1.0).contains(&self.moan_low_alpha)
            || !self.noise_floor_alpha.is_finite()
            || !(0.0..=1.0).contains(&self.noise_floor_alpha)
        {
            return Err(CetaceanPamDspError::InvalidSmoothingAlpha);
        }
        Ok(())
    }
}

#[inline]
pub fn sanitize_pam_sample(raw: f32, sanitized_count: &mut u32) -> f32 {
    if !raw.is_finite() || raw.abs() < PAM_DENORMAL_FLOOR {
        if !raw.is_finite() || raw != 0.0 {
            *sanitized_count = sanitized_count.saturating_add(1);
        }
        0.0
    } else {
        raw
    }
}
