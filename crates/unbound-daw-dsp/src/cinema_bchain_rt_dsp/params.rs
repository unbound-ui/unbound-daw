use thiserror::Error;

pub const MAX_CINEMA_RT_CHANNELS: usize = 12;
pub const CINEMA_PEQ_BANDS_PER_CHANNEL: usize = 8;
pub const MAX_CINEMA_DELAY_MS: f32 = 100.0;
pub const MAX_CINEMA_RT_BLOCK_FRAMES: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinkNoiseTestMode {
    Off,
    BandLimitedScreen500To2000Hz,
    BandLimitedLfe20To120Hz,
    FullBandPink,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CinemaPeqBandRt {
    pub enabled: bool,
    pub freq_hz: f32,
    pub gain_db: f32,
    pub q_factor: f32,
}

impl CinemaPeqBandRt {
    pub const fn bypassed() -> Self {
        Self {
            enabled: false,
            freq_hz: 1000.0,
            gain_db: 0.0,
            q_factor: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CinemaChannelRtConfig {
    pub trim_db: f32,
    pub delay_ms: f32,
    pub screen_hf_shelf_db: f32,
    pub screen_hf_shelf_hz: f32,
    pub is_lfe_channel: bool,
    pub lfe_inband_boost_db: f32,
    pub muted: bool,
    pub peq_bands: [CinemaPeqBandRt; CINEMA_PEQ_BANDS_PER_CHANNEL],
}

impl CinemaChannelRtConfig {
    pub const fn flat() -> Self {
        Self {
            trim_db: 0.0,
            delay_ms: 0.0,
            screen_hf_shelf_db: 0.0,
            screen_hf_shelf_hz: 4000.0,
            is_lfe_channel: false,
            lfe_inband_boost_db: 0.0,
            muted: false,
            peq_bands: [CinemaPeqBandRt::bypassed(); CINEMA_PEQ_BANDS_PER_CHANNEL],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CinemaBChainRtConfig {
    pub sample_rate_hz: f32,
    pub channel_count: usize,
    pub noise_mode: PinkNoiseTestMode,
    pub noise_target_channel: usize,
    pub noise_level_dbfs: f32,
    pub bypass_all_eq: bool,
    pub channels: [CinemaChannelRtConfig; MAX_CINEMA_RT_CHANNELS],
}

impl CinemaBChainRtConfig {
    pub const fn new_flat(sample_rate_hz: f32, channel_count: usize) -> Self {
        Self {
            sample_rate_hz,
            channel_count,
            noise_mode: PinkNoiseTestMode::Off,
            noise_target_channel: 0,
            noise_level_dbfs: -20.0,
            bypass_all_eq: false,
            channels: [CinemaChannelRtConfig::flat(); MAX_CINEMA_RT_CHANNELS],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CinemaBChainRtTelemetry {
    pub active_channels: usize,
    pub channel_rms_dbc_approx: [f32; MAX_CINEMA_RT_CHANNELS],
    pub channel_peak_linear: [f32; MAX_CINEMA_RT_CHANNELS],
    pub sanitized_sample_count: u32,
    pub processed_frames: u64,
}

impl CinemaBChainRtTelemetry {
    pub const fn empty(active_channels: usize, processed_frames: u64) -> Self {
        Self {
            active_channels,
            channel_rms_dbc_approx: [-120.0; MAX_CINEMA_RT_CHANNELS],
            channel_peak_linear: [0.0; MAX_CINEMA_RT_CHANNELS],
            sanitized_sample_count: 0,
            processed_frames,
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CinemaBChainDspError {
    #[error("采样率非法：必须位于 44100 至 192000 赫兹之间")]
    InvalidSampleRate,
    #[error("声道数量非法：必须位于 1 至 12 声道之间")]
    InvalidChannelCount,
    #[error("延时、均衡或噪声电平参数包含非有限值或超出安全范围")]
    InvalidParameter,
    #[error("输入输出缓冲区形状不匹配或超过单块最大帧数上限")]
    BufferShapeMismatch,
}

pub fn validate_config(config: &CinemaBChainRtConfig) -> Result<(), CinemaBChainDspError> {
    if !config.sample_rate_hz.is_finite()
        || config.sample_rate_hz < 44_100.0
        || config.sample_rate_hz > 192_000.0
    {
        return Err(CinemaBChainDspError::InvalidSampleRate);
    }

    if config.channel_count == 0 || config.channel_count > MAX_CINEMA_RT_CHANNELS {
        return Err(CinemaBChainDspError::InvalidChannelCount);
    }

    if !config.noise_level_dbfs.is_finite()
        || config.noise_level_dbfs < -96.0
        || config.noise_level_dbfs > 0.0
    {
        return Err(CinemaBChainDspError::InvalidParameter);
    }

    if config.noise_mode != PinkNoiseTestMode::Off
        && config.noise_target_channel >= config.channel_count
    {
        return Err(CinemaBChainDspError::InvalidParameter);
    }

    let max_freq_hz = config.sample_rate_hz * 0.45;
    let mut ch = 0usize;
    while ch < config.channel_count {
        let ch_cfg = &config.channels[ch];
        if !ch_cfg.trim_db.is_finite() || ch_cfg.trim_db < -60.0 || ch_cfg.trim_db > 24.0 {
            return Err(CinemaBChainDspError::InvalidParameter);
        }
        if !ch_cfg.delay_ms.is_finite()
            || ch_cfg.delay_ms < 0.0
            || ch_cfg.delay_ms > MAX_CINEMA_DELAY_MS
        {
            return Err(CinemaBChainDspError::InvalidParameter);
        }
        if !ch_cfg.screen_hf_shelf_db.is_finite()
            || ch_cfg.screen_hf_shelf_db < -24.0
            || ch_cfg.screen_hf_shelf_db > 24.0
        {
            return Err(CinemaBChainDspError::InvalidParameter);
        }
        if !ch_cfg.screen_hf_shelf_hz.is_finite()
            || ch_cfg.screen_hf_shelf_hz < 100.0
            || ch_cfg.screen_hf_shelf_hz > max_freq_hz
        {
            return Err(CinemaBChainDspError::InvalidParameter);
        }
        if !ch_cfg.lfe_inband_boost_db.is_finite()
            || ch_cfg.lfe_inband_boost_db < -24.0
            || ch_cfg.lfe_inband_boost_db > 24.0
        {
            return Err(CinemaBChainDspError::InvalidParameter);
        }

        let mut band = 0usize;
        while band < CINEMA_PEQ_BANDS_PER_CHANNEL {
            let peq = &ch_cfg.peq_bands[band];
            if !peq.freq_hz.is_finite() || peq.freq_hz < 10.0 || peq.freq_hz > max_freq_hz {
                return Err(CinemaBChainDspError::InvalidParameter);
            }
            if !peq.gain_db.is_finite() || peq.gain_db < -24.0 || peq.gain_db > 24.0 {
                return Err(CinemaBChainDspError::InvalidParameter);
            }
            if !peq.q_factor.is_finite() || peq.q_factor < 0.1 || peq.q_factor > 24.0 {
                return Err(CinemaBChainDspError::InvalidParameter);
            }
            band += 1;
        }
        ch += 1;
    }

    Ok(())
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db * 0.05)
}

#[inline]
pub fn linear_to_db_floor(linear: f32, floor_db: f32) -> f32 {
    if !linear.is_finite() || linear <= 1e-6 {
        floor_db
    } else {
        (20.0 * linear.log10()).max(floor_db)
    }
}
