use thiserror::Error;

pub const MAX_RT_BLOCK_FRAMES: usize = 2048;
pub const PILOT_TONE_FREQ_HZ: f32 = 32_768.0;

pub const MIN_SAMPLE_RATE_HZ: f32 = 44_100.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiversitySelection {
    BranchA,
    BranchB,
    Crossfading,
    FailSafeBackup,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RfSquelchDiversityConfig {
    pub sample_rate_hz: f32,
    pub squelch_open_dbm: f32,
    pub squelch_close_dbm: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub diversity_crossfade_ms: f32,
    pub despike_slew_limit: f32,
    pub require_pilot_tone: bool,
}

impl Default for RfSquelchDiversityConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            squelch_open_dbm: -80.0,
            squelch_close_dbm: -88.0,
            attack_ms: 2.0,
            release_ms: 15.0,
            diversity_crossfade_ms: 4.0,
            despike_slew_limit: 0.35,
            require_pilot_tone: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RfFrameControl {
    pub rssi_a_dbm: f32,
    pub rssi_b_dbm: f32,
    pub pilot_locked_a: bool,
    pub pilot_locked_b: bool,
    pub force_backup_bus: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RfDspMeterSnapshot {
    pub squelch_gain: f32,
    pub branch_b_mix: f32,
    pub backup_mix: f32,
    pub active_selection: DiversitySelection,
    pub despike_clamped_samples: u32,
    pub dropout_muted: bool,
}

impl Default for RfDspMeterSnapshot {
    fn default() -> Self {
        Self {
            squelch_gain: 0.0,
            branch_b_mix: 0.0,
            backup_mix: 0.0,
            active_selection: DiversitySelection::BranchA,
            despike_clamped_samples: 0,
            dropout_muted: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RfDspError {
    #[error("采样率超出允许范围：必须位于 44100 至 192000 赫兹之间")]
    InvalidSampleRate,
    #[error("静噪迟滞门限无效：开启门限必须高于关闭门限")]
    InvalidSquelchHysteresis,
    #[error("时间常数参数无效：起音、释放或分集淡变时长必须为有限正数")]
    InvalidTimeConstant,
    #[error("输入输出缓冲区长度不一致或超过单块最大帧数上限")]
    BufferLengthMismatch,
}

pub fn validate_config(config: &RfSquelchDiversityConfig) -> Result<(), RfDspError> {
    if !config.sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&config.sample_rate_hz)
    {
        return Err(RfDspError::InvalidSampleRate);
    }
    if !config.squelch_open_dbm.is_finite()
        || !config.squelch_close_dbm.is_finite()
        || config.squelch_open_dbm <= config.squelch_close_dbm
    {
        return Err(RfDspError::InvalidSquelchHysteresis);
    }
    if !config.attack_ms.is_finite()
        || config.attack_ms <= 0.0
        || !config.release_ms.is_finite()
        || config.release_ms <= 0.0
        || !config.diversity_crossfade_ms.is_finite()
        || config.diversity_crossfade_ms <= 0.0
        || !config.despike_slew_limit.is_finite()
        || config.despike_slew_limit <= 0.0
    {
        return Err(RfDspError::InvalidTimeConstant);
    }
    Ok(())
}
