pub mod fader;
pub mod jog;

#[cfg(test)]
mod tests;

use thiserror::Error;

pub const MAX_FADER_CHANNELS: usize = 32;
pub const FADER_14BIT_MAX: u16 = 16_383;

pub(crate) const MIN_NORMAL_F32: f32 = 1.0e-20;
pub(crate) const MIN_NORMAL_F64: f64 = 1.0e-30;
pub(crate) const MAX_SAMPLE_RATE_HZ: f32 = 768_000.0;

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum MotorizedFaderJogError {
    #[error("采样率非法: {0}")]
    InvalidSampleRate(u32),
    #[error("通道索引越界 (0..=31): {0}")]
    InvalidChannelIndex(usize),
    #[error("电动推子平滑时间非法")]
    InvalidSmoothingTime,
    #[error("Jog 轮盘每圈脉冲数必须大于 0")]
    InvalidTicksPerRevolution,
}

pub use fader::{
    FaderFeedbackDecision, MotorizedFaderBankDsp, MotorizedFaderChannelConfig,
    MotorizedFaderChannelState,
};
pub use jog::{JogShuttleConfig, JogShuttleIntegratorDsp, JogShuttleOutput};

#[inline]
pub(crate) fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < MIN_NORMAL_F32 {
        0.0
    } else {
        value
    }
}

#[inline]
pub(crate) fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < MIN_NORMAL_F64 {
        0.0
    } else {
        value
    }
}

#[inline]
pub(crate) fn validate_sample_rate(sample_rate_hz: f32) -> Result<f32, MotorizedFaderJogError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        let encoded = if sample_rate_hz.is_finite() && sample_rate_hz >= 0.0 {
            sample_rate_hz.min(u32::MAX as f32) as u32
        } else {
            0
        };
        return Err(MotorizedFaderJogError::InvalidSampleRate(encoded));
    }
    Ok(sample_rate_hz)
}
