use thiserror::Error;

pub const MAX_JITTER_SLOTS: usize = 64;
pub const MAX_PACKET_SAMPLES: usize = 256;
pub const MAX_ST2022_STREAMS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamLegId {
    Primary,
    Secondary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConcealmentMode {
    ZeroFill,
    HoldLastSampleFade,
    LinearCrossfade,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JitterBufferConfig {
    pub sample_rate_hz: f32,
    pub nominal_packet_samples: usize,
    pub target_depth_packets: u16,
    pub min_depth_packets: u16,
    pub max_depth_packets: u16,
    pub adaptive_enabled: bool,
    pub concealment: ConcealmentMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockPllConfig {
    pub proportional_gain: f32,
    pub integral_gain: f32,
    pub max_ratio_ppm: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketHeader {
    pub leg: StreamLegId,
    pub seq: u16,
    pub rtp_timestamp: u32,
    pub sample_count: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IngestOutcome {
    AcceptedNew,
    AcceptedDuplicateMerged,
    DroppedTooLate,
    DroppedBufferFull,
    DroppedInvalidPacket,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JitterTelemetrySnapshot {
    pub current_depth_packets: u16,
    pub target_depth_packets: u16,
    pub jitter_estimate_ms: f32,
    pub packets_received: u64,
    pub packets_reordered: u64,
    pub packets_lost_concealed: u64,
    pub duplicate_merged_st2022: u64,
    pub underrun_events: u64,
    pub overrun_events: u64,
    pub pll_drift_ppm: f32,
}

impl JitterTelemetrySnapshot {
    pub(crate) const fn initial(target_depth_packets: u16) -> Self {
        Self {
            current_depth_packets: 0,
            target_depth_packets,
            jitter_estimate_ms: 0.0,
            packets_received: 0,
            packets_reordered: 0,
            packets_lost_concealed: 0,
            duplicate_merged_st2022: 0,
            underrun_events: 0,
            overrun_events: 0,
            pll_drift_ppm: 0.0,
        }
    }
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum AoipJitterError {
    #[error("采样率非法: {0}")]
    InvalidSampleRate(u32),
    #[error("包长超出固定容量 (1..={MAX_PACKET_SAMPLES}): {0}")]
    InvalidPacketSamples(usize),
    #[error("抖动缓冲深度参数非法")]
    InvalidDepthBounds,
    #[error("锁相环参数非法")]
    InvalidPllConfig,
    #[error("输出缓冲区长度不足")]
    OutputBufferTooSmall,
}

pub(crate) fn flush_denormal(value: f32) -> f32 {
    if value.is_finite() && value.abs() >= 1.0e-20_f32 {
        value
    } else {
        0.0
    }
}

pub(crate) fn validate_jitter_config(config: &JitterBufferConfig) -> Result<(), AoipJitterError> {
    if !config.sample_rate_hz.is_finite()
        || config.sample_rate_hz < 1.0
        || config.sample_rate_hz > 768_000.0
    {
        let reported = if config.sample_rate_hz.is_finite() && config.sample_rate_hz >= 0.0 {
            config.sample_rate_hz as u32
        } else {
            0
        };
        return Err(AoipJitterError::InvalidSampleRate(reported));
    }
    if config.nominal_packet_samples == 0 || config.nominal_packet_samples > MAX_PACKET_SAMPLES {
        return Err(AoipJitterError::InvalidPacketSamples(
            config.nominal_packet_samples,
        ));
    }
    let max_slots = MAX_JITTER_SLOTS as u16;
    if config.min_depth_packets == 0
        || config.max_depth_packets > max_slots
        || config.min_depth_packets > config.target_depth_packets
        || config.target_depth_packets > config.max_depth_packets
    {
        return Err(AoipJitterError::InvalidDepthBounds);
    }
    Ok(())
}

pub(crate) fn validate_pll_config(config: &ClockPllConfig) -> Result<(), AoipJitterError> {
    if !config.proportional_gain.is_finite()
        || !config.integral_gain.is_finite()
        || !config.max_ratio_ppm.is_finite()
        || config.proportional_gain < 0.0
        || config.integral_gain < 0.0
        || config.max_ratio_ppm <= 0.0
    {
        return Err(AoipJitterError::InvalidPllConfig);
    }
    Ok(())
}
