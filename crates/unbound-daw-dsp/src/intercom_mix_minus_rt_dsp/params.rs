use thiserror::Error;

pub const MAX_INTERCOM_RT_BUSES: usize = 8;
pub const MAX_INTERCOM_RT_FRAMES: usize = 2048;
pub const MIN_INTERCOM_SAMPLE_RATE_HZ: f32 = 44_100.0;
pub const MAX_INTERCOM_SAMPLE_RATE_HZ: f32 = 192_000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IntercomMixMinusConfig {
    pub sample_rate_hz: f32,
    pub bus_count: usize,
    pub ifb_duck_attack_ms: f32,
    pub ifb_duck_release_ms: f32,
    pub voice_hpf_hz: f32,
    pub voice_lpf_hz: f32,
    pub feedback_guard_ceiling_lin: f32,
    pub feedback_hold_ms: f32,
}

impl Default for IntercomMixMinusConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            bus_count: MAX_INTERCOM_RT_BUSES,
            ifb_duck_attack_ms: 8.0,
            ifb_duck_release_ms: 120.0,
            voice_hpf_hz: 120.0,
            voice_lpf_hz: 6_000.0,
            feedback_guard_ceiling_lin: 0.95,
            feedback_hold_ms: 80.0,
        }
    }
}

impl IntercomMixMinusConfig {
    pub fn validate(&self) -> Result<(), IntercomDspError> {
        if !self.sample_rate_hz.is_finite()
            || !(MIN_INTERCOM_SAMPLE_RATE_HZ..=MAX_INTERCOM_SAMPLE_RATE_HZ)
                .contains(&self.sample_rate_hz)
        {
            return Err(IntercomDspError::InvalidSampleRate);
        }
        if self.bus_count == 0 || self.bus_count > MAX_INTERCOM_RT_BUSES {
            return Err(IntercomDspError::InvalidBusCount);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        let params_valid = self.ifb_duck_attack_ms.is_finite()
            && self.ifb_duck_attack_ms > 0.0
            && self.ifb_duck_release_ms.is_finite()
            && self.ifb_duck_release_ms > 0.0
            && self.voice_hpf_hz.is_finite()
            && self.voice_hpf_hz > 0.0
            && self.voice_lpf_hz.is_finite()
            && self.voice_lpf_hz > 0.0
            && self.voice_hpf_hz < self.voice_lpf_hz
            && self.voice_lpf_hz < nyquist
            && self.feedback_guard_ceiling_lin.is_finite()
            && self.feedback_guard_ceiling_lin > 0.0
            && self.feedback_hold_ms.is_finite()
            && self.feedback_hold_ms > 0.0;
        if !params_valid {
            return Err(IntercomDspError::InvalidFilterOrEnvelopeParam);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IntercomBlockControl {
    pub crosspoint_gains: [[f32; MAX_INTERCOM_RT_BUSES]; MAX_INTERCOM_RT_BUSES],
    pub exclude_self_mask: [bool; MAX_INTERCOM_RT_BUSES],
    pub ifb_talk_active: [bool; MAX_INTERCOM_RT_BUSES],
    pub ifb_duck_gain_lin: [f32; MAX_INTERCOM_RT_BUSES],
    pub tally_speaker_mute: [bool; MAX_INTERCOM_RT_BUSES],
}

impl Default for IntercomBlockControl {
    fn default() -> Self {
        Self {
            crosspoint_gains: [[0.0; MAX_INTERCOM_RT_BUSES]; MAX_INTERCOM_RT_BUSES],
            exclude_self_mask: [true; MAX_INTERCOM_RT_BUSES],
            ifb_talk_active: [false; MAX_INTERCOM_RT_BUSES],
            ifb_duck_gain_lin: [1.0; MAX_INTERCOM_RT_BUSES],
            tally_speaker_mute: [false; MAX_INTERCOM_RT_BUSES],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IntercomBusMeterSnapshot {
    pub output_peak_lin: [f32; MAX_INTERCOM_RT_BUSES],
    pub ifb_duck_gain_applied: [f32; MAX_INTERCOM_RT_BUSES],
    pub feedback_guard_active: [bool; MAX_INTERCOM_RT_BUSES],
    pub clamped_sample_count: u32,
}

impl Default for IntercomBusMeterSnapshot {
    fn default() -> Self {
        Self {
            output_peak_lin: [0.0; MAX_INTERCOM_RT_BUSES],
            ifb_duck_gain_applied: [1.0; MAX_INTERCOM_RT_BUSES],
            feedback_guard_active: [false; MAX_INTERCOM_RT_BUSES],
            clamped_sample_count: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IntercomDspError {
    #[error("采样率超出允许范围：必须位于 44100 至 192000 赫兹之间")]
    InvalidSampleRate,
    #[error("总线数量无效：必须位于 1 至 8 之间")]
    InvalidBusCount,
    #[error("滤波器或包络时间参数无效：必须为有限正数且高通低于低通")]
    InvalidFilterOrEnvelopeParam,
    #[error("音频块长度无效或超出单块最大帧数上限")]
    InvalidBlockLength,
    #[error("输入或输出通道切片数量与已配置总线数量不一致")]
    ChannelSliceMismatch,
}
