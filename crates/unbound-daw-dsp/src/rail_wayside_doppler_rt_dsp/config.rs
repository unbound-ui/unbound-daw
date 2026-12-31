use thiserror::Error;

pub const MAX_BLOCK_FRAMES: usize = 512;
pub const SPEED_OF_SOUND_MPS: f32 = 343.0;
pub const ENVELOPE_RING_LEN: usize = 256;
pub const MIN_SAMPLE_RATE_HZ: f32 = 1.0;
pub const MIN_TRACK_OFFSET_M: f32 = 1.0;
pub const MAX_TRAIN_SPEED_MPS: f32 = 125.0;
pub const MIN_FLAT_IMPACT_THRESHOLD: f32 = 0.0;
pub const SUBNORMAL_FLUSH_THRESHOLD: f32 = 1.0e-30;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RailWaysideDopplerError {
    #[error("采样率必须为有限值且大于一赫兹")]
    InvalidSampleRate,
    #[error("轨旁偏移距离必须为有限值且不小于一米")]
    InvalidTrackOffset,
    #[error("列车速度必须为有限值且位于零至一百二十五米每秒之间")]
    InvalidTrainSpeed,
    #[error("擦伤冲击阈值必须为有限非负数")]
    InvalidImpactThreshold,
    #[error("输入或输出缓冲区长度超过单块上限")]
    BlockTooLarge,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaysideDopplerConfig {
    pub sample_rate_hz: f32,
    pub track_offset_m: f32,
    pub train_speed_mps: f32,
    pub flat_impact_threshold: f32,
}

impl Default for WaysideDopplerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            track_offset_m: 7.5,
            train_speed_mps: 30.0,
            flat_impact_threshold: 0.35,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaysideDopplerMetrics {
    pub demodulated_freq_ratio: f32,
    pub envelope_rms: f32,
    pub peak_impact: f32,
    pub crest_factor: f32,
    pub impact_event_count: u32,
    pub corrugation_energy_ratio: f32,
}

impl Default for WaysideDopplerMetrics {
    fn default() -> Self {
        Self {
            demodulated_freq_ratio: 1.0,
            envelope_rms: 0.0,
            peak_impact: 0.0,
            crest_factor: 0.0,
            impact_event_count: 0,
            corrugation_energy_ratio: 0.0,
        }
    }
}

#[inline]
pub fn sanitize_sample(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < SUBNORMAL_FLUSH_THRESHOLD || value.is_subnormal() {
        0.0
    } else {
        value
    }
}

pub fn validate_config(config: &WaysideDopplerConfig) -> Result<(), RailWaysideDopplerError> {
    if !config.sample_rate_hz.is_finite() || config.sample_rate_hz <= MIN_SAMPLE_RATE_HZ {
        return Err(RailWaysideDopplerError::InvalidSampleRate);
    }
    if !config.track_offset_m.is_finite() || config.track_offset_m < MIN_TRACK_OFFSET_M {
        return Err(RailWaysideDopplerError::InvalidTrackOffset);
    }
    if !config.train_speed_mps.is_finite()
        || config.train_speed_mps < 0.0
        || config.train_speed_mps > MAX_TRAIN_SPEED_MPS
    {
        return Err(RailWaysideDopplerError::InvalidTrainSpeed);
    }
    if !config.flat_impact_threshold.is_finite()
        || config.flat_impact_threshold < MIN_FLAT_IMPACT_THRESHOLD
    {
        return Err(RailWaysideDopplerError::InvalidImpactThreshold);
    }
    Ok(())
}

pub(crate) fn sanitize_config(config: WaysideDopplerConfig) -> WaysideDopplerConfig {
    let sample_rate_hz =
        if config.sample_rate_hz.is_finite() && config.sample_rate_hz > MIN_SAMPLE_RATE_HZ {
            config.sample_rate_hz
        } else {
            48_000.0
        };
    let track_offset_m =
        if config.track_offset_m.is_finite() && config.track_offset_m >= MIN_TRACK_OFFSET_M {
            config.track_offset_m
        } else {
            MIN_TRACK_OFFSET_M
        };
    let train_speed_mps = if config.train_speed_mps.is_finite() {
        config.train_speed_mps.clamp(0.0, MAX_TRAIN_SPEED_MPS)
    } else {
        0.0
    };
    let flat_impact_threshold = if config.flat_impact_threshold.is_finite() {
        config.flat_impact_threshold.max(MIN_FLAT_IMPACT_THRESHOLD)
    } else {
        0.35
    };
    WaysideDopplerConfig {
        sample_rate_hz,
        track_offset_m,
        train_speed_mps,
        flat_impact_threshold,
    }
}
