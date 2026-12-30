use thiserror::Error;

pub const MAX_PAVA_RT_ZONES: usize = 8;
pub const MAX_PAVA_RT_BLOCK_FRAMES: usize = 2048;
pub const MAX_ANS_BOOST_DB: f32 = 18.0;
pub const PAVA_LIMITER_CEILING_DBFS: f32 = -1.0;
pub const SANITIZE_SUBNORMAL_THRESHOLD: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PavaTestSignalMode {
    Off,
    StipaSevenBandModulated,
    PilotTone20kHz,
    EmergencyAlertChime,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PavaZoneRtConfig {
    pub enabled: bool,
    pub emergency_active: bool,
    pub paging_active: bool,
    pub bgm_duck_db: f32,
    pub ans_enabled: bool,
    pub ans_freeze_on_paging: bool,
    pub ans_threshold_dbfs: f32,
    pub ans_max_boost_db: f32,
    pub ans_attack_ms: f32,
    pub ans_release_ms: f32,
    pub speech_hpf_hz: f32,
    pub speech_presence_boost_db: f32,
    pub pilot_tone_enabled: bool,
    pub pilot_tone_level_dbfs: f32,
}

impl Default for PavaZoneRtConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            emergency_active: false,
            paging_active: false,
            bgm_duck_db: -18.0,
            ans_enabled: true,
            ans_freeze_on_paging: true,
            ans_threshold_dbfs: -50.0,
            ans_max_boost_db: 12.0,
            ans_attack_ms: 150.0,
            ans_release_ms: 600.0,
            speech_hpf_hz: 200.0,
            speech_presence_boost_db: 3.0,
            pilot_tone_enabled: true,
            pilot_tone_level_dbfs: -30.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PavaAnsPagingRtConfig {
    pub sample_rate_hz: f32,
    pub zone_count: usize,
    pub test_signal_mode: PavaTestSignalMode,
    pub test_signal_target_zone: usize,
    pub test_signal_level_dbfs: f32,
    pub zones: [PavaZoneRtConfig; MAX_PAVA_RT_ZONES],
}

impl Default for PavaAnsPagingRtConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            zone_count: MAX_PAVA_RT_ZONES,
            test_signal_mode: PavaTestSignalMode::Off,
            test_signal_target_zone: 0,
            test_signal_level_dbfs: -18.0,
            zones: [PavaZoneRtConfig::default(); MAX_PAVA_RT_ZONES],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PavaAnsPagingRtTelemetry {
    pub active_zones: usize,
    pub ambient_noise_dbfs: [f32; MAX_PAVA_RT_ZONES],
    pub applied_ans_boost_db: [f32; MAX_PAVA_RT_ZONES],
    pub ans_frozen_mask: [bool; MAX_PAVA_RT_ZONES],
    pub limiter_gain_reduction_db: [f32; MAX_PAVA_RT_ZONES],
    pub zone_output_peak_linear: [f32; MAX_PAVA_RT_ZONES],
    pub sanitized_sample_count: u32,
    pub processed_frames: u64,
}

impl Default for PavaAnsPagingRtTelemetry {
    fn default() -> Self {
        Self {
            active_zones: 0,
            ambient_noise_dbfs: [-120.0; MAX_PAVA_RT_ZONES],
            applied_ans_boost_db: [0.0; MAX_PAVA_RT_ZONES],
            ans_frozen_mask: [false; MAX_PAVA_RT_ZONES],
            limiter_gain_reduction_db: [0.0; MAX_PAVA_RT_ZONES],
            zone_output_peak_linear: [0.0; MAX_PAVA_RT_ZONES],
            sanitized_sample_count: 0,
            processed_frames: 0,
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PavaAnsDspError {
    #[error("采样率非法：必须位于 44100 至 192000 赫兹之间")]
    InvalidSampleRate,
    #[error("广播分区数量非法：必须位于 1 至 8 个分区之间")]
    InvalidZoneCount,
    #[error("环境噪声补偿、限幅或测试信号参数包含非有限值或超出安全范围")]
    InvalidParameter,
    #[error("输入输出缓冲区形状不匹配或超过单块最大帧数上限")]
    BufferShapeMismatch,
}

pub fn validate_config(config: &PavaAnsPagingRtConfig) -> Result<(), PavaAnsDspError> {
    if !config.sample_rate_hz.is_finite()
        || !(44_100.0..=192_000.0).contains(&config.sample_rate_hz)
    {
        return Err(PavaAnsDspError::InvalidSampleRate);
    }
    if config.zone_count == 0 || config.zone_count > MAX_PAVA_RT_ZONES {
        return Err(PavaAnsDspError::InvalidZoneCount);
    }
    if config.test_signal_target_zone >= config.zone_count {
        return Err(PavaAnsDspError::InvalidParameter);
    }
    if !config.test_signal_level_dbfs.is_finite()
        || !(-96.0..=0.0).contains(&config.test_signal_level_dbfs)
    {
        return Err(PavaAnsDspError::InvalidParameter);
    }

    let mut idx = 0usize;
    while idx < config.zone_count {
        let z = &config.zones[idx];
        if !z.bgm_duck_db.is_finite() || !(-96.0..=0.0).contains(&z.bgm_duck_db) {
            return Err(PavaAnsDspError::InvalidParameter);
        }
        if !z.ans_threshold_dbfs.is_finite() || !(-100.0..=0.0).contains(&z.ans_threshold_dbfs) {
            return Err(PavaAnsDspError::InvalidParameter);
        }
        if !z.ans_max_boost_db.is_finite()
            || !(0.0..=MAX_ANS_BOOST_DB).contains(&z.ans_max_boost_db)
        {
            return Err(PavaAnsDspError::InvalidParameter);
        }
        if !z.ans_attack_ms.is_finite() || !(1.0..=10_000.0).contains(&z.ans_attack_ms) {
            return Err(PavaAnsDspError::InvalidParameter);
        }
        if !z.ans_release_ms.is_finite() || !(1.0..=30_000.0).contains(&z.ans_release_ms) {
            return Err(PavaAnsDspError::InvalidParameter);
        }
        if !z.speech_hpf_hz.is_finite() || !(20.0..=1_000.0).contains(&z.speech_hpf_hz) {
            return Err(PavaAnsDspError::InvalidParameter);
        }
        if !z.speech_presence_boost_db.is_finite()
            || !(-12.0..=12.0).contains(&z.speech_presence_boost_db)
        {
            return Err(PavaAnsDspError::InvalidParameter);
        }
        if !z.pilot_tone_level_dbfs.is_finite()
            || !(-96.0..=-6.0).contains(&z.pilot_tone_level_dbfs)
        {
            return Err(PavaAnsDspError::InvalidParameter);
        }
        idx += 1;
    }
    Ok(())
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db * 0.05)
}

#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    let clamped = linear.max(1.0e-6);
    20.0 * clamped.log10()
}

#[inline]
pub fn sanitize_sample(sample: f32, sanitized_count: &mut u32) -> f32 {
    if !sample.is_finite() || (sample != 0.0 && sample.abs() < SANITIZE_SUBNORMAL_THRESHOLD) {
        *sanitized_count = sanitized_count.saturating_add(1);
        0.0
    } else {
        sample
    }
}

#[inline]
pub fn time_coeff(sample_rate_hz: f32, time_ms: f32) -> f32 {
    let tau_s = (time_ms * 0.001).max(1.0e-4);
    (-1.0 / (sample_rate_hz * tau_s)).exp()
}
