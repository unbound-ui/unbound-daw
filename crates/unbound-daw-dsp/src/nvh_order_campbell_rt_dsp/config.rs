use thiserror::Error;

pub const MAX_RT_TRACKED_ORDERS: usize = 8;
pub const CAMPBELL_FREQ_BINS: usize = 32;
pub const NVH_DENORMAL_FLOOR: f32 = 1.0e-20;
pub const SILENCE_FLOOR_DBFS: f32 = -120.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NvhOrderDspConfig {
    pub sample_rate_hz: f32,
    pub tacho_pulses_per_rev: u8,
    pub active_order_count: usize,
    pub tracked_orders: [f32; MAX_RT_TRACKED_ORDERS],
    pub rpm_smoothing_alpha: f32,
    pub whine_alert_threshold_dbfs: f32,
}

impl Default for NvhOrderDspConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            tacho_pulses_per_rev: 1,
            active_order_count: 2,
            tracked_orders: [24.0, 48.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            rpm_smoothing_alpha: 0.25,
            whine_alert_threshold_dbfs: -24.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NvhOrderTelemetry {
    pub smoothed_rpm: f32,
    pub order_levels_dbfs: [f32; MAX_RT_TRACKED_ORDERS],
    pub campbell_slice_dbfs: [f32; CAMPBELL_FREQ_BINS],
    pub dominant_order_index: usize,
    pub dominant_level_dbfs: f32,
    pub whine_alert_active: bool,
    pub sanitized_sample_count: u32,
    pub processed_samples: u64,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum NvhOrderDspError {
    #[error("采样率必须为有限正数且位于 8000 至 192000 赫兹之间")]
    InvalidSampleRate,
    #[error("每转转速计脉冲数必须大于零")]
    InvalidTachoPulses,
    #[error("实时追踪阶次数量必须位于 1 至 8 之间")]
    InvalidOrderCount,
    #[error("音频与转速计缓冲区长度不一致")]
    BufferLengthMismatch,
}

pub fn validate_config(config: &NvhOrderDspConfig) -> Result<(), NvhOrderDspError> {
    if !config.sample_rate_hz.is_finite() || !(8_000.0..=192_000.0).contains(&config.sample_rate_hz)
    {
        return Err(NvhOrderDspError::InvalidSampleRate);
    }
    if config.tacho_pulses_per_rev == 0 {
        return Err(NvhOrderDspError::InvalidTachoPulses);
    }
    if !(1..=MAX_RT_TRACKED_ORDERS).contains(&config.active_order_count) {
        return Err(NvhOrderDspError::InvalidOrderCount);
    }
    Ok(())
}

pub fn sanitize_sample(sample: f32, sanitized_count: &mut u32) -> f32 {
    if !sample.is_finite() {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    if sample != 0.0 && sample.abs() < NVH_DENORMAL_FLOOR {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    sample
}

pub fn flush_nvh_denormal(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < NVH_DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}
