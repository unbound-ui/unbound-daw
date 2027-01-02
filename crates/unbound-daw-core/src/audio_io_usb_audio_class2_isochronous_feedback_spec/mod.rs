use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const Q16_ONE: u32 = 65_536;
const Q16_ONE_F64: f64 = 65_536.0;
const MICROFRAMES_PER_SECOND_F64: f64 = 8_000.0;
const PPM_SCALE: f64 = 1_000_000.0;
const MAX_ALLOWED_PPM: f64 = 50_000.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_MICROFRAMES_PER_PACKET: u32 = 8;
const MAX_CHANNELS: usize = 64;
const MAX_CONCEAL_FRAMES: usize = 4_096;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Uac2FeedbackError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidPacketLength {
        expected: usize,
        actual: usize,
    },
    ZeroFeedbackValue,
    InvalidDeviationPpm {
        reason: String,
    },
    InvalidSmoothingAlpha {
        alpha_bits: u64,
    },
    InvalidAccumulatorBounds {
        min_frames: u32,
        max_frames: u32,
    },
    InvalidMicroframesPerPacket {
        count: u32,
    },
    InvalidPiConfig {
        reason: String,
    },
    InvalidConcealmentConfig {
        reason: String,
    },
    InvalidChannelFrameLayout {
        channels: usize,
        len: usize,
    },
    OverflowFramesRequested {
        requested: usize,
        max_allowed: usize,
    },
}

impl fmt::Display for Uac2FeedbackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率超出允许范围：{} Hz（要求 {}..={} Hz）",
                    rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidPacketLength { expected, actual } => {
                write!(
                    f,
                    "反馈包字节长度无效：期望 {} 字节，实际 {} 字节",
                    expected, actual
                )
            }
            Self::ZeroFeedbackValue => {
                write!(f, "反馈端点返回零值，无法建立有效的微帧速率")
            }
            Self::InvalidDeviationPpm { reason } => {
                write!(f, "速率偏差阈值配置无效：{}", reason)
            }
            Self::InvalidSmoothingAlpha { alpha_bits } => {
                write!(
                    f,
                    "反馈平滑系数无效（bits={}），必须在 (0.0, 1.0] 范围内",
                    alpha_bits
                )
            }
            Self::InvalidAccumulatorBounds {
                min_frames,
                max_frames,
            } => {
                write!(
                    f,
                    "等时包采样数上下界无效：下界 {} 大于上界 {}",
                    min_frames, max_frames
                )
            }
            Self::InvalidMicroframesPerPacket { count } => {
                write!(
                    f,
                    "每包微帧数无效：{}（允许 1..={}）",
                    count, MAX_MICROFRAMES_PER_PACKET
                )
            }
            Self::InvalidPiConfig { reason } => {
                write!(f, "环形缓冲 PI 控制器配置无效：{}", reason)
            }
            Self::InvalidConcealmentConfig { reason } => {
                write!(f, "包丢失隐藏配置无效：{}", reason)
            }
            Self::InvalidChannelFrameLayout { channels, len } => {
                write!(f, "交错音频缓冲长度 {} 无法被通道数 {} 整除", len, channels)
            }
            Self::OverflowFramesRequested {
                requested,
                max_allowed,
            } => {
                write!(f, "请求隐藏帧数 {} 超过单次上限 {}", requested, max_allowed)
            }
        }
    }
}

impl Error for Uac2FeedbackError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClampStatus {
    Normal,
    ClampedLow,
    ClampedHigh,
    RejectedGlitch,
}

impl ClampStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::ClampedLow => "低限钳位",
            Self::ClampedHigh => "高限钳位",
            Self::RejectedGlitch => "毛刺拒绝",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WatermarkZone {
    UnderflowRisk,
    Low,
    Optimal,
    High,
    OverflowRisk,
}

impl WatermarkZone {
    pub fn label(self) -> &'static str {
        match self {
            Self::UnderflowRisk => "欠载风险",
            Self::Low => "偏低",
            Self::Optimal => "理想水位",
            Self::High => "偏高",
            Self::OverflowRisk => "溢出风险",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConcealmentStrategy {
    Silence,
    ZeroCrossingFadeOut,
    LinearBridge,
    HoldLastThenFade,
}

impl ConcealmentStrategy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Silence => "静音填充",
            Self::ZeroCrossingFadeOut => "零交叉淡出",
            Self::LinearBridge => "线性插值桥接",
            Self::HoldLastThenFade => "末值保持淡出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeedbackPoint {
    pub raw_q16_16: u32,
    pub integer_samples: u16,
    pub fractional_part: u16,
    pub samples_per_microframe: f64,
    pub effective_sample_rate_hz: f64,
}

impl FeedbackPoint {
    pub fn from_raw_q16_16(raw_q16_16: u32) -> Result<Self, Uac2FeedbackError> {
        if raw_q16_16 == 0 {
            return Err(Uac2FeedbackError::ZeroFeedbackValue);
        }
        let integer_samples = (raw_q16_16 >> 16) as u16;
        let fractional_part = (raw_q16_16 & 0xFFFF) as u16;
        let samples_per_microframe = (raw_q16_16 as f64) / Q16_ONE_F64;
        let effective_sample_rate_hz = samples_per_microframe * MICROFRAMES_PER_SECOND_F64;
        Ok(Self {
            raw_q16_16,
            integer_samples,
            fractional_part,
            samples_per_microframe,
            effective_sample_rate_hz,
        })
    }

    pub fn from_le_bytes(bytes: &[u8]) -> Result<Self, Uac2FeedbackError> {
        if bytes.len() != 4 {
            return Err(Uac2FeedbackError::InvalidPacketLength {
                expected: 4,
                actual: bytes.len(),
            });
        }
        let raw = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        Self::from_raw_q16_16(raw)
    }

    pub fn to_le_bytes(self) -> [u8; 4] {
        self.raw_q16_16.to_le_bytes()
    }

    pub fn from_sample_rate_hz(sample_rate_hz: f64) -> Result<Self, Uac2FeedbackError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(Uac2FeedbackError::InvalidSampleRate { rate_hz: 0 });
        }
        let raw_f64 = (sample_rate_hz / MICROFRAMES_PER_SECOND_F64) * Q16_ONE_F64;
        if !raw_f64.is_finite() || raw_f64 < 1.0 || raw_f64 > (u32::MAX as f64) {
            return Err(Uac2FeedbackError::InvalidSampleRate {
                rate_hz: sample_rate_hz.clamp(0.0, u32::MAX as f64) as u32,
            });
        }
        let raw_q16_16 = raw_f64.round() as u32;
        Self::from_raw_q16_16(raw_q16_16)
    }

    pub fn drift_ppm_from(self, nominal_sample_rate_hz: f64) -> f64 {
        if !nominal_sample_rate_hz.is_finite() || nominal_sample_rate_hz <= 0.0 {
            return 0.0;
        }
        ((self.effective_sample_rate_hz - nominal_sample_rate_hz) / nominal_sample_rate_hz)
            * PPM_SCALE
    }
}

pub fn standard_supported_sample_rates_hz() -> BTreeSet<u32> {
    let mut set = BTreeSet::new();
    for rate in [
        44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000,
    ] {
        set.insert(rate);
    }
    set
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeedbackFilterConfig {
    pub nominal_sample_rate_hz: u32,
    pub max_deviation_ppm: f64,
    pub smoothing_alpha: f64,
    pub max_step_ppm: f64,
    pub outlier_threshold_ppm: f64,
}

impl FeedbackFilterConfig {
    pub fn default_for_sample_rate(nominal_sample_rate_hz: u32) -> Result<Self, Uac2FeedbackError> {
        let cfg = Self {
            nominal_sample_rate_hz,
            max_deviation_ppm: 1_000.0,
            smoothing_alpha: 0.25,
            max_step_ppm: 500.0,
            outlier_threshold_ppm: 5_000.0,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), Uac2FeedbackError> {
        if self.nominal_sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.nominal_sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(Uac2FeedbackError::InvalidSampleRate {
                rate_hz: self.nominal_sample_rate_hz,
            });
        }
        if !self.max_deviation_ppm.is_finite()
            || self.max_deviation_ppm <= 0.0
            || self.max_deviation_ppm > MAX_ALLOWED_PPM
        {
            return Err(Uac2FeedbackError::InvalidDeviationPpm {
                reason: "最大允许偏差必须在 (0, 50000] ppm 范围内".to_string(),
            });
        }
        if !self.smoothing_alpha.is_finite()
            || self.smoothing_alpha <= 0.0
            || self.smoothing_alpha > 1.0
        {
            return Err(Uac2FeedbackError::InvalidSmoothingAlpha {
                alpha_bits: self.smoothing_alpha.to_bits(),
            });
        }
        if !self.max_step_ppm.is_finite() || self.max_step_ppm <= 0.0 {
            return Err(Uac2FeedbackError::InvalidDeviationPpm {
                reason: "单次最大步进偏差必须为正有限数".to_string(),
            });
        }
        if !self.outlier_threshold_ppm.is_finite()
            || self.outlier_threshold_ppm < self.max_deviation_ppm
        {
            return Err(Uac2FeedbackError::InvalidDeviationPpm {
                reason: "异常毛刺阈值不得小于最大允许偏差".to_string(),
            });
        }
        Ok(())
    }

    pub fn nominal_q16_16(&self) -> u32 {
        let raw = ((self.nominal_sample_rate_hz as f64) / MICROFRAMES_PER_SECOND_F64) * Q16_ONE_F64;
        raw.round().clamp(1.0, u32::MAX as f64) as u32
    }

    pub fn clamp_bounds_q16_16(&self) -> (u32, u32) {
        let nominal = self.nominal_sample_rate_hz as f64;
        let ratio = self.max_deviation_ppm / PPM_SCALE;
        let low_hz = (nominal * (1.0 - ratio)).max(1.0);
        let high_hz = nominal * (1.0 + ratio);
        let low_raw = ((low_hz / MICROFRAMES_PER_SECOND_F64) * Q16_ONE_F64)
            .floor()
            .clamp(1.0, u32::MAX as f64) as u32;
        let high_raw = ((high_hz / MICROFRAMES_PER_SECOND_F64) * Q16_ONE_F64)
            .ceil()
            .clamp(low_raw as f64, u32::MAX as f64) as u32;
        (low_raw, high_raw)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeedbackParseResult {
    pub raw_input_q16_16: u32,
    pub output_point: FeedbackPoint,
    pub clamp_status: ClampStatus,
    pub drift_ppm: f64,
    pub accepted_as_valid: bool,
}

#[derive(Debug, Clone)]
pub struct FeedbackSanitizer {
    config: FeedbackFilterConfig,
    last_accepted_q16_16: u32,
    smoothed_q16_16: f64,
    total_received: u64,
    clamped_count: u64,
    glitch_rejected_count: u64,
    status_counts: BTreeMap<String, u64>,
}

impl FeedbackSanitizer {
    pub fn new(config: FeedbackFilterConfig) -> Result<Self, Uac2FeedbackError> {
        config.validate()?;
        let nominal = config.nominal_q16_16();
        Ok(Self {
            config,
            last_accepted_q16_16: nominal,
            smoothed_q16_16: nominal as f64,
            total_received: 0,
            clamped_count: 0,
            glitch_rejected_count: 0,
            status_counts: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> FeedbackFilterConfig {
        self.config
    }

    pub fn last_accepted_q16_16(&self) -> u32 {
        self.last_accepted_q16_16
    }

    pub fn total_received(&self) -> u64 {
        self.total_received
    }

    pub fn clamped_count(&self) -> u64 {
        self.clamped_count
    }

    pub fn glitch_rejected_count(&self) -> u64 {
        self.glitch_rejected_count
    }

    pub fn status_counts(&self) -> &BTreeMap<String, u64> {
        &self.status_counts
    }

    pub fn reset(&mut self) {
        let nominal = self.config.nominal_q16_16();
        self.last_accepted_q16_16 = nominal;
        self.smoothed_q16_16 = nominal as f64;
        self.total_received = 0;
        self.clamped_count = 0;
        self.glitch_rejected_count = 0;
        self.status_counts.clear();
    }

    pub fn ingest_le_bytes(
        &mut self,
        bytes: &[u8],
    ) -> Result<FeedbackParseResult, Uac2FeedbackError> {
        let point = FeedbackPoint::from_le_bytes(bytes)?;
        self.ingest_raw_q16_16(point.raw_q16_16)
    }

    pub fn ingest_raw_q16_16(
        &mut self,
        raw_input_q16_16: u32,
    ) -> Result<FeedbackParseResult, Uac2FeedbackError> {
        let raw_point = FeedbackPoint::from_raw_q16_16(raw_input_q16_16)?;
        self.total_received = self.total_received.saturating_add(1);

        let nominal_hz = self.config.nominal_sample_rate_hz as f64;
        let raw_drift_ppm = raw_point.drift_ppm_from(nominal_hz);

        let (low_raw, high_raw) = self.config.clamp_bounds_q16_16();

        if raw_drift_ppm.abs() > self.config.outlier_threshold_ppm {
            self.glitch_rejected_count = self.glitch_rejected_count.saturating_add(1);
            self.record_status(ClampStatus::RejectedGlitch);
            let fallback = FeedbackPoint::from_raw_q16_16(self.last_accepted_q16_16)?;
            return Ok(FeedbackParseResult {
                raw_input_q16_16,
                output_point: fallback,
                clamp_status: ClampStatus::RejectedGlitch,
                drift_ppm: fallback.drift_ppm_from(nominal_hz),
                accepted_as_valid: false,
            });
        }

        let (mut bounded_raw, status) = if raw_input_q16_16 < low_raw {
            self.clamped_count = self.clamped_count.saturating_add(1);
            (low_raw, ClampStatus::ClampedLow)
        } else if raw_input_q16_16 > high_raw {
            self.clamped_count = self.clamped_count.saturating_add(1);
            (high_raw, ClampStatus::ClampedHigh)
        } else {
            (raw_input_q16_16, ClampStatus::Normal)
        };

        let max_step_q16 = ((nominal_hz * (self.config.max_step_ppm / PPM_SCALE))
            / MICROFRAMES_PER_SECOND_F64)
            * Q16_ONE_F64;
        let prev = self.last_accepted_q16_16 as f64;
        let delta = (bounded_raw as f64) - prev;
        if delta > max_step_q16 {
            bounded_raw = (prev + max_step_q16)
                .round()
                .clamp(low_raw as f64, high_raw as f64) as u32;
        } else if delta < -max_step_q16 {
            bounded_raw = (prev - max_step_q16)
                .round()
                .clamp(low_raw as f64, high_raw as f64) as u32;
        }

        let alpha = self.config.smoothing_alpha;
        self.smoothed_q16_16 =
            self.smoothed_q16_16 + alpha * ((bounded_raw as f64) - self.smoothed_q16_16);
        let final_raw = self
            .smoothed_q16_16
            .round()
            .clamp(low_raw as f64, high_raw as f64) as u32;
        self.last_accepted_q16_16 = final_raw;
        self.record_status(status);
        let output_point = FeedbackPoint::from_raw_q16_16(final_raw)?;
        Ok(FeedbackParseResult {
            raw_input_q16_16,
            output_point,
            clamp_status: status,
            drift_ppm: output_point.drift_ppm_from(nominal_hz),
            accepted_as_valid: true,
        })
    }

    fn record_status(&mut self, status: ClampStatus) {
        let key = status.label().to_string();
        let entry = self.status_counts.entry(key).or_insert(0);
        *entry = entry.saturating_add(1);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketAccumulatorConfig {
    pub microframes_per_packet: u32,
    pub min_frames_per_packet: u32,
    pub max_frames_per_packet: u32,
    pub preserve_remainder_on_rate_change: bool,
}

impl PacketAccumulatorConfig {
    pub fn default_for_sample_rate(
        nominal_sample_rate_hz: u32,
        microframes_per_packet: u32,
    ) -> Result<Self, Uac2FeedbackError> {
        if microframes_per_packet == 0 || microframes_per_packet > MAX_MICROFRAMES_PER_PACKET {
            return Err(Uac2FeedbackError::InvalidMicroframesPerPacket {
                count: microframes_per_packet,
            });
        }
        if nominal_sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || nominal_sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(Uac2FeedbackError::InvalidSampleRate {
                rate_hz: nominal_sample_rate_hz,
            });
        }
        let nominal_per_mf = (nominal_sample_rate_hz as f64) / MICROFRAMES_PER_SECOND_F64;
        let nominal_packet = (nominal_per_mf * (microframes_per_packet as f64)).round() as u32;
        let margin = (nominal_packet / 10).max(2);
        let cfg = Self {
            microframes_per_packet,
            min_frames_per_packet: nominal_packet.saturating_sub(margin),
            max_frames_per_packet: nominal_packet.saturating_add(margin),
            preserve_remainder_on_rate_change: true,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), Uac2FeedbackError> {
        if self.microframes_per_packet == 0
            || self.microframes_per_packet > MAX_MICROFRAMES_PER_PACKET
        {
            return Err(Uac2FeedbackError::InvalidMicroframesPerPacket {
                count: self.microframes_per_packet,
            });
        }
        if self.min_frames_per_packet > self.max_frames_per_packet {
            return Err(Uac2FeedbackError::InvalidAccumulatorBounds {
                min_frames: self.min_frames_per_packet,
                max_frames: self.max_frames_per_packet,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketAllocation {
    pub packet_index: u64,
    pub microframes: u32,
    pub frames_allocated: u32,
    pub accumulator_remainder_after: u32,
    pub clipped_to_bounds: bool,
}

#[derive(Debug, Clone)]
pub struct IsoPacketAccumulator {
    config: PacketAccumulatorConfig,
    current_q16_16: u32,
    remainder: u32,
    packet_index: u64,
    total_frames: u64,
    min_observed_frames: Option<u32>,
    max_observed_frames: Option<u32>,
    bound_clip_count: u64,
}

impl IsoPacketAccumulator {
    pub fn new(
        config: PacketAccumulatorConfig,
        initial_q16_16: u32,
    ) -> Result<Self, Uac2FeedbackError> {
        config.validate()?;
        if initial_q16_16 == 0 {
            return Err(Uac2FeedbackError::ZeroFeedbackValue);
        }
        Ok(Self {
            config,
            current_q16_16: initial_q16_16,
            remainder: 0,
            packet_index: 0,
            total_frames: 0,
            min_observed_frames: None,
            max_observed_frames: None,
            bound_clip_count: 0,
        })
    }

    pub fn current_q16_16(&self) -> u32 {
        self.current_q16_16
    }

    pub fn remainder(&self) -> u32 {
        self.remainder
    }

    pub fn packet_index(&self) -> u64 {
        self.packet_index
    }

    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    pub fn bound_clip_count(&self) -> u64 {
        self.bound_clip_count
    }

    pub fn average_frames_per_packet(&self) -> f64 {
        if self.packet_index == 0 {
            return 0.0;
        }
        (self.total_frames as f64) / (self.packet_index as f64)
    }

    pub fn min_observed_frames(&self) -> Option<u32> {
        self.min_observed_frames
    }

    pub fn max_observed_frames(&self) -> Option<u32> {
        self.max_observed_frames
    }

    pub fn set_rate_q16_16(&mut self, q16_16: u32) -> Result<(), Uac2FeedbackError> {
        if q16_16 == 0 {
            return Err(Uac2FeedbackError::ZeroFeedbackValue);
        }
        self.current_q16_16 = q16_16;
        if !self.config.preserve_remainder_on_rate_change {
            self.remainder = 0;
        }
        Ok(())
    }

    pub fn reset(&mut self, q16_16: u32) -> Result<(), Uac2FeedbackError> {
        if q16_16 == 0 {
            return Err(Uac2FeedbackError::ZeroFeedbackValue);
        }
        self.current_q16_16 = q16_16;
        self.remainder = 0;
        self.packet_index = 0;
        self.total_frames = 0;
        self.min_observed_frames = None;
        self.max_observed_frames = None;
        self.bound_clip_count = 0;
        Ok(())
    }

    pub fn next_packet(&mut self) -> PacketAllocation {
        let mut raw_frames: u32 = 0;
        let int_part = self.current_q16_16 >> 16;
        let frac_part = self.current_q16_16 & 0xFFFF;
        for _ in 0..self.config.microframes_per_packet {
            self.remainder = self.remainder.saturating_add(frac_part);
            if self.remainder >= Q16_ONE {
                self.remainder -= Q16_ONE;
                raw_frames = raw_frames.saturating_add(int_part).saturating_add(1);
            } else {
                raw_frames = raw_frames.saturating_add(int_part);
            }
        }
        let mut clipped = false;
        let allocated = if raw_frames < self.config.min_frames_per_packet {
            clipped = true;
            self.config.min_frames_per_packet
        } else if raw_frames > self.config.max_frames_per_packet {
            clipped = true;
            self.config.max_frames_per_packet
        } else {
            raw_frames
        };
        if clipped {
            self.bound_clip_count = self.bound_clip_count.saturating_add(1);
        }
        let idx = self.packet_index;
        self.packet_index = self.packet_index.saturating_add(1);
        self.total_frames = self.total_frames.saturating_add(allocated as u64);
        self.min_observed_frames = Some(match self.min_observed_frames {
            Some(prev) => prev.min(allocated),
            None => allocated,
        });
        self.max_observed_frames = Some(match self.max_observed_frames {
            Some(prev) => prev.max(allocated),
            None => allocated,
        });
        PacketAllocation {
            packet_index: idx,
            microframes: self.config.microframes_per_packet,
            frames_allocated: allocated,
            accumulator_remainder_after: self.remainder,
            clipped_to_bounds: clipped,
        }
    }

    pub fn allocate_burst(&mut self, packet_count: usize) -> Vec<PacketAllocation> {
        let mut out = Vec::with_capacity(packet_count);
        for _ in 0..packet_count {
            out.push(self.next_packet());
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingPiConfig {
    pub target_frames: u32,
    pub capacity_frames: u32,
    pub deadband_frames: u32,
    pub kp_ppm_per_frame: f64,
    pub ki_ppm_per_frame_tick: f64,
    pub integral_limit: f64,
    pub max_trim_ppm: f64,
    pub underflow_threshold_frames: u32,
    pub overflow_threshold_frames: u32,
}

impl RingPiConfig {
    pub fn default_balanced(capacity_frames: u32) -> Result<Self, Uac2FeedbackError> {
        let target = capacity_frames / 2;
        let underflow = capacity_frames / 8;
        let overflow = capacity_frames.saturating_sub(underflow);
        let cfg = Self {
            target_frames: target,
            capacity_frames,
            deadband_frames: (capacity_frames / 64).max(1),
            kp_ppm_per_frame: 2.5,
            ki_ppm_per_frame_tick: 0.05,
            integral_limit: 2_000.0,
            max_trim_ppm: 500.0,
            underflow_threshold_frames: underflow,
            overflow_threshold_frames: overflow,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), Uac2FeedbackError> {
        if self.capacity_frames == 0 {
            return Err(Uac2FeedbackError::InvalidPiConfig {
                reason: "环形缓冲容量必须大于 0".to_string(),
            });
        }
        if self.target_frames > self.capacity_frames {
            return Err(Uac2FeedbackError::InvalidPiConfig {
                reason: "目标水位不得超过环形缓冲总容量".to_string(),
            });
        }
        if self.underflow_threshold_frames >= self.overflow_threshold_frames
            || self.overflow_threshold_frames > self.capacity_frames
        {
            return Err(Uac2FeedbackError::InvalidPiConfig {
                reason: "欠载/溢出风险阈值关系无效".to_string(),
            });
        }
        if !self.kp_ppm_per_frame.is_finite() || self.kp_ppm_per_frame < 0.0 {
            return Err(Uac2FeedbackError::InvalidPiConfig {
                reason: "比例增益 kp 必须为非负有限数".to_string(),
            });
        }
        if !self.ki_ppm_per_frame_tick.is_finite() || self.ki_ppm_per_frame_tick < 0.0 {
            return Err(Uac2FeedbackError::InvalidPiConfig {
                reason: "积分增益 ki 必须为非负有限数".to_string(),
            });
        }
        if !self.integral_limit.is_finite() || self.integral_limit < 0.0 {
            return Err(Uac2FeedbackError::InvalidPiConfig {
                reason: "积分限幅必须为非负有限数".to_string(),
            });
        }
        if !self.max_trim_ppm.is_finite()
            || self.max_trim_ppm <= 0.0
            || self.max_trim_ppm > MAX_ALLOWED_PPM
        {
            return Err(Uac2FeedbackError::InvalidPiConfig {
                reason: "最大微调 ppm 必须在 (0, 50000] 范围内".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingPiDecision {
    pub current_frames: u32,
    pub error_frames: i64,
    pub integral_state: f64,
    pub proportional_ppm: f64,
    pub integral_ppm: f64,
    pub output_trim_ppm: f64,
    pub adjusted_q16_16: u32,
    pub zone: WatermarkZone,
}

#[derive(Debug, Clone)]
pub struct RingBufferPiController {
    config: RingPiConfig,
    integral: f64,
    last_trim_ppm: f64,
    update_count: u64,
    max_abs_error_frames: u64,
    zone_counts: BTreeMap<String, u64>,
}

impl RingBufferPiController {
    pub fn new(config: RingPiConfig) -> Result<Self, Uac2FeedbackError> {
        config.validate()?;
        Ok(Self {
            config,
            integral: 0.0,
            last_trim_ppm: 0.0,
            update_count: 0,
            max_abs_error_frames: 0,
            zone_counts: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> RingPiConfig {
        self.config
    }

    pub fn integral_state(&self) -> f64 {
        self.integral
    }

    pub fn last_trim_ppm(&self) -> f64 {
        self.last_trim_ppm
    }

    pub fn update_count(&self) -> u64 {
        self.update_count
    }

    pub fn max_abs_error_frames(&self) -> u64 {
        self.max_abs_error_frames
    }

    pub fn zone_counts(&self) -> &BTreeMap<String, u64> {
        &self.zone_counts
    }

    pub fn reset(&mut self) {
        self.integral = 0.0;
        self.last_trim_ppm = 0.0;
        self.update_count = 0;
        self.max_abs_error_frames = 0;
        self.zone_counts.clear();
    }

    pub fn classify_zone(&self, current_frames: u32) -> WatermarkZone {
        if current_frames <= self.config.underflow_threshold_frames {
            WatermarkZone::UnderflowRisk
        } else if current_frames >= self.config.overflow_threshold_frames {
            WatermarkZone::OverflowRisk
        } else if current_frames + self.config.deadband_frames < self.config.target_frames {
            WatermarkZone::Low
        } else if current_frames
            > self
                .config
                .target_frames
                .saturating_add(self.config.deadband_frames)
        {
            WatermarkZone::High
        } else {
            WatermarkZone::Optimal
        }
    }

    pub fn update(
        &mut self,
        current_frames: u32,
        base_q16_16: u32,
    ) -> Result<RingPiDecision, Uac2FeedbackError> {
        if base_q16_16 == 0 {
            return Err(Uac2FeedbackError::ZeroFeedbackValue);
        }
        let clamped_current = current_frames.min(self.config.capacity_frames);
        let error_frames = (self.config.target_frames as i64) - (clamped_current as i64);
        let abs_err = error_frames.unsigned_abs();
        if abs_err > self.max_abs_error_frames {
            self.max_abs_error_frames = abs_err;
        }
        let zone = self.classify_zone(clamped_current);
        let entry = self
            .zone_counts
            .entry(zone.label().to_string())
            .or_insert(0);
        *entry = entry.saturating_add(1);
        self.update_count = self.update_count.saturating_add(1);

        let effective_error = if abs_err <= (self.config.deadband_frames as u64) {
            0.0
        } else {
            error_frames as f64
        };

        let proportional_ppm = effective_error * self.config.kp_ppm_per_frame;
        if effective_error == 0.0 {
            self.integral *= 0.9;
        } else {
            let next_integral = (self.integral + effective_error)
                .clamp(-self.config.integral_limit, self.config.integral_limit);
            self.integral = next_integral;
        }
        let integral_ppm = self.integral * self.config.ki_ppm_per_frame_tick;
        let output_trim_ppm = (proportional_ppm + integral_ppm)
            .clamp(-self.config.max_trim_ppm, self.config.max_trim_ppm);
        self.last_trim_ppm = output_trim_ppm;

        let factor = 1.0 + (output_trim_ppm / PPM_SCALE);
        let adjusted_f64 = ((base_q16_16 as f64) * factor).round();
        let adjusted_q16_16 = adjusted_f64.clamp(1.0, u32::MAX as f64) as u32;

        Ok(RingPiDecision {
            current_frames: clamped_current,
            error_frames,
            integral_state: self.integral,
            proportional_ppm,
            integral_ppm,
            output_trim_ppm,
            adjusted_q16_16,
            zone,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConcealmentConfig {
    pub strategy: ConcealmentStrategy,
    pub channels: usize,
    pub fade_out_frames: usize,
    pub fade_in_frames: usize,
    pub max_consecutive_lost_packets: u32,
    pub hold_decay_factor: f32,
    pub zero_crossing_search_window: usize,
    pub zero_crossing_threshold: f32,
}

impl ConcealmentConfig {
    pub fn default_stereo() -> Result<Self, Uac2FeedbackError> {
        let cfg = Self {
            strategy: ConcealmentStrategy::ZeroCrossingFadeOut,
            channels: 2,
            fade_out_frames: 6,
            fade_in_frames: 6,
            max_consecutive_lost_packets: 8,
            hold_decay_factor: 0.75,
            zero_crossing_search_window: 12,
            zero_crossing_threshold: 0.002,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), Uac2FeedbackError> {
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(Uac2FeedbackError::InvalidConcealmentConfig {
                reason: format!("通道数必须在 1..={} 范围内", MAX_CHANNELS),
            });
        }
        if !self.hold_decay_factor.is_finite()
            || self.hold_decay_factor < 0.0
            || self.hold_decay_factor > 1.0
        {
            return Err(Uac2FeedbackError::InvalidConcealmentConfig {
                reason: "末值保持衰减系数必须在 [0.0, 1.0] 范围内".to_string(),
            });
        }
        if !self.zero_crossing_threshold.is_finite() || self.zero_crossing_threshold < 0.0 {
            return Err(Uac2FeedbackError::InvalidConcealmentConfig {
                reason: "零交叉检测阈值必须为非负有限数".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConcealmentOutcome {
    pub strategy_used: ConcealmentStrategy,
    pub concealed_frames: usize,
    pub zero_crossing_offset: Option<usize>,
    pub consecutive_lost_after: u32,
    pub hard_muted: bool,
    pub samples: Vec<f32>,
}

#[derive(Debug, Clone)]
pub struct PacketLossConcealer {
    config: ConcealmentConfig,
    last_valid_tail: Vec<f32>,
    last_output_sample: Vec<f32>,
    consecutive_lost_packets: u32,
    recovery_fade_remaining: usize,
    total_lost_packets: u64,
    total_concealed_frames: u64,
    strategy_counts: BTreeMap<String, u64>,
}

impl PacketLossConcealer {
    pub fn new(config: ConcealmentConfig) -> Result<Self, Uac2FeedbackError> {
        config.validate()?;
        Ok(Self {
            last_valid_tail: Vec::new(),
            last_output_sample: vec![0.0; config.channels],
            consecutive_lost_packets: 0,
            recovery_fade_remaining: 0,
            total_lost_packets: 0,
            total_concealed_frames: 0,
            strategy_counts: BTreeMap::new(),
            config,
        })
    }

    pub fn config(&self) -> ConcealmentConfig {
        self.config
    }

    pub fn consecutive_lost_packets(&self) -> u32 {
        self.consecutive_lost_packets
    }

    pub fn total_lost_packets(&self) -> u64 {
        self.total_lost_packets
    }

    pub fn total_concealed_frames(&self) -> u64 {
        self.total_concealed_frames
    }

    pub fn strategy_counts(&self) -> &BTreeMap<String, u64> {
        &self.strategy_counts
    }

    pub fn reset(&mut self) {
        self.last_valid_tail.clear();
        for sample in &mut self.last_output_sample {
            *sample = 0.0;
        }
        self.consecutive_lost_packets = 0;
        self.recovery_fade_remaining = 0;
        self.total_lost_packets = 0;
        self.total_concealed_frames = 0;
        self.strategy_counts.clear();
    }

    pub fn observe_valid_packet(
        &mut self,
        interleaved: &[f32],
    ) -> Result<Vec<f32>, Uac2FeedbackError> {
        let ch = self.config.channels;
        if interleaved.len() % ch != 0 {
            return Err(Uac2FeedbackError::InvalidChannelFrameLayout {
                channels: ch,
                len: interleaved.len(),
            });
        }
        let frames = interleaved.len() / ch;
        let mut output = interleaved.to_vec();
        if self.recovery_fade_remaining > 0 && frames > 0 {
            let total_fade = self.config.fade_in_frames.max(1);
            let done_already = total_fade.saturating_sub(self.recovery_fade_remaining);
            for frame_idx in 0..frames {
                if self.recovery_fade_remaining == 0 {
                    break;
                }
                let step = done_already + frame_idx + 1;
                let gain = (step as f32 / total_fade as f32).clamp(0.0, 1.0);
                for c in 0..ch {
                    let pos = frame_idx * ch + c;
                    output[pos] = sanitize_sample(output[pos]) * gain;
                }
                self.recovery_fade_remaining = self.recovery_fade_remaining.saturating_sub(1);
            }
        } else {
            for sample in &mut output {
                *sample = sanitize_sample(*sample);
            }
        }

        if frames > 0 {
            let keep_frames = self.config.zero_crossing_search_window.max(1).min(frames);
            let start = (frames - keep_frames) * ch;
            self.last_valid_tail.clear();
            self.last_valid_tail.extend_from_slice(&output[start..]);
            let last_start = (frames - 1) * ch;
            self.last_output_sample
                .copy_from_slice(&output[last_start..]);
        }
        self.consecutive_lost_packets = 0;
        Ok(output)
    }

    pub fn conceal_lost_packet(
        &mut self,
        frames_needed: usize,
        next_valid_first_frame: Option<&[f32]>,
    ) -> Result<ConcealmentOutcome, Uac2FeedbackError> {
        let ch = self.config.channels;
        if frames_needed > MAX_CONCEAL_FRAMES {
            return Err(Uac2FeedbackError::OverflowFramesRequested {
                requested: frames_needed,
                max_allowed: MAX_CONCEAL_FRAMES,
            });
        }
        if let Some(next_frame) = next_valid_first_frame
            && next_frame.len() != ch
        {
            return Err(Uac2FeedbackError::InvalidChannelFrameLayout {
                channels: ch,
                len: next_frame.len(),
            });
        }

        self.consecutive_lost_packets = self.consecutive_lost_packets.saturating_add(1);
        self.total_lost_packets = self.total_lost_packets.saturating_add(1);
        self.total_concealed_frames = self
            .total_concealed_frames
            .saturating_add(frames_needed as u64);

        if self.consecutive_lost_packets > self.config.max_consecutive_lost_packets {
            self.recovery_fade_remaining = self.config.fade_in_frames;
            for sample in &mut self.last_output_sample {
                *sample = 0.0;
            }
            self.record_strategy(ConcealmentStrategy::Silence);
            return Ok(ConcealmentOutcome {
                strategy_used: ConcealmentStrategy::Silence,
                concealed_frames: frames_needed,
                zero_crossing_offset: None,
                consecutive_lost_after: self.consecutive_lost_packets,
                hard_muted: true,
                samples: vec![0.0; frames_needed * ch],
            });
        }

        let effective_strategy = match self.config.strategy {
            ConcealmentStrategy::LinearBridge if next_valid_first_frame.is_some() => {
                ConcealmentStrategy::LinearBridge
            }
            ConcealmentStrategy::LinearBridge => ConcealmentStrategy::ZeroCrossingFadeOut,
            other => other,
        };

        let mut samples = vec![0.0; frames_needed * ch];
        let mut zero_crossing_offset = None;

        match effective_strategy {
            ConcealmentStrategy::Silence => {
                for sample in &mut self.last_output_sample {
                    *sample = 0.0;
                }
            }
            ConcealmentStrategy::ZeroCrossingFadeOut => {
                zero_crossing_offset = self.find_last_zero_crossing_frame();
                let start_sample = self.last_output_sample.clone();
                let attenuation = self
                    .config
                    .hold_decay_factor
                    .powi(self.consecutive_lost_packets.saturating_sub(1) as i32);
                let fade_len = self.config.fade_out_frames.max(1).min(frames_needed.max(1));
                for frame_idx in 0..frames_needed {
                    let gain = if frame_idx < fade_len {
                        (1.0 - (frame_idx as f32 / fade_len as f32)) * attenuation
                    } else {
                        0.0
                    };
                    for c in 0..ch {
                        samples[frame_idx * ch + c] = sanitize_sample(start_sample[c]) * gain;
                    }
                }
                if frames_needed > 0 {
                    let tail = (frames_needed - 1) * ch;
                    self.last_output_sample.copy_from_slice(&samples[tail..]);
                }
            }
            ConcealmentStrategy::LinearBridge => {
                let start_sample = self.last_output_sample.clone();
                let target_sample: Vec<f32> = match next_valid_first_frame {
                    Some(slice) => slice.iter().copied().map(sanitize_sample).collect(),
                    None => vec![0.0; ch],
                };
                let denom = (frames_needed + 1) as f32;
                for frame_idx in 0..frames_needed {
                    let t = (frame_idx + 1) as f32 / denom;
                    for c in 0..ch {
                        samples[frame_idx * ch + c] =
                            start_sample[c] + (target_sample[c] - start_sample[c]) * t;
                    }
                }
                if frames_needed > 0 {
                    let tail = (frames_needed - 1) * ch;
                    self.last_output_sample.copy_from_slice(&samples[tail..]);
                }
            }
            ConcealmentStrategy::HoldLastThenFade => {
                let start_sample = self.last_output_sample.clone();
                let attenuation = self
                    .config
                    .hold_decay_factor
                    .powi(self.consecutive_lost_packets as i32);
                let fade_len = self.config.fade_out_frames.max(1).min(frames_needed.max(1));
                for frame_idx in 0..frames_needed {
                    let ramp = if frames_needed <= fade_len {
                        1.0 - (frame_idx as f32 / fade_len as f32)
                    } else if frame_idx < frames_needed - fade_len {
                        1.0
                    } else {
                        let pos = frame_idx - (frames_needed - fade_len);
                        1.0 - (pos as f32 / fade_len as f32)
                    };
                    let gain = (ramp * attenuation).clamp(0.0, 1.0);
                    for c in 0..ch {
                        samples[frame_idx * ch + c] = sanitize_sample(start_sample[c]) * gain;
                    }
                }
                if frames_needed > 0 {
                    let tail = (frames_needed - 1) * ch;
                    self.last_output_sample.copy_from_slice(&samples[tail..]);
                }
            }
        }

        self.recovery_fade_remaining = self.config.fade_in_frames;
        self.record_strategy(effective_strategy);

        Ok(ConcealmentOutcome {
            strategy_used: effective_strategy,
            concealed_frames: frames_needed,
            zero_crossing_offset,
            consecutive_lost_after: self.consecutive_lost_packets,
            hard_muted: false,
            samples,
        })
    }

    fn find_last_zero_crossing_frame(&self) -> Option<usize> {
        let ch = self.config.channels;
        if ch == 0 || self.last_valid_tail.len() < ch {
            return None;
        }
        let frames = self.last_valid_tail.len() / ch;
        let threshold = self.config.zero_crossing_threshold;
        for frame_idx in (0..frames).rev() {
            let s0 = sanitize_sample(self.last_valid_tail[frame_idx * ch]);
            if s0.abs() <= threshold {
                return Some(frame_idx);
            }
            if frame_idx > 0 {
                let prev = sanitize_sample(self.last_valid_tail[(frame_idx - 1) * ch]);
                if (prev > 0.0 && s0 <= 0.0) || (prev < 0.0 && s0 >= 0.0) {
                    return Some(frame_idx);
                }
            }
        }
        None
    }

    fn record_strategy(&mut self, strategy: ConcealmentStrategy) {
        let key = strategy.label().to_string();
        let entry = self.strategy_counts.entry(key).or_insert(0);
        *entry = entry.saturating_add(1);
    }
}

fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Uac2IsochronousEngineConfig {
    pub feedback: FeedbackFilterConfig,
    pub accumulator: PacketAccumulatorConfig,
    pub pi: RingPiConfig,
    pub concealment: ConcealmentConfig,
}

impl Uac2IsochronousEngineConfig {
    pub fn default_48k_stereo() -> Result<Self, Uac2FeedbackError> {
        Ok(Self {
            feedback: FeedbackFilterConfig::default_for_sample_rate(48_000)?,
            accumulator: PacketAccumulatorConfig::default_for_sample_rate(48_000, 1)?,
            pi: RingPiConfig::default_balanced(512)?,
            concealment: ConcealmentConfig::default_stereo()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Uac2AuditSummary {
    pub fingerprint: String,
    pub nominal_sample_rate_hz: u32,
    pub supported_rates_hz: BTreeSet<u32>,
    pub last_feedback_q16_16: u32,
    pub last_trim_ppm: f64,
    pub total_packets_allocated: u64,
    pub total_frames_allocated: u64,
    pub total_lost_packets: u64,
    pub total_concealed_frames: u64,
    pub status_counts: BTreeMap<String, u64>,
    pub zone_counts: BTreeMap<String, u64>,
    pub concealment_counts: BTreeMap<String, u64>,
}

#[derive(Debug, Clone)]
pub struct Uac2IsochronousEngine {
    sanitizer: FeedbackSanitizer,
    accumulator: IsoPacketAccumulator,
    pi: RingBufferPiController,
    concealer: PacketLossConcealer,
}

impl Uac2IsochronousEngine {
    pub fn new(config: Uac2IsochronousEngineConfig) -> Result<Self, Uac2FeedbackError> {
        let sanitizer = FeedbackSanitizer::new(config.feedback)?;
        let initial_q16 = sanitizer.last_accepted_q16_16();
        let accumulator = IsoPacketAccumulator::new(config.accumulator, initial_q16)?;
        let pi = RingBufferPiController::new(config.pi)?;
        let concealer = PacketLossConcealer::new(config.concealment)?;
        Ok(Self {
            sanitizer,
            accumulator,
            pi,
            concealer,
        })
    }

    pub fn process_feedback_and_allocate(
        &mut self,
        feedback_bytes: &[u8],
        ring_fill_frames: u32,
    ) -> Result<(FeedbackParseResult, RingPiDecision, PacketAllocation), Uac2FeedbackError> {
        let parsed = self.sanitizer.ingest_le_bytes(feedback_bytes)?;
        let decision = self
            .pi
            .update(ring_fill_frames, parsed.output_point.raw_q16_16)?;
        self.accumulator.set_rate_q16_16(decision.adjusted_q16_16)?;
        let allocation = self.accumulator.next_packet();
        Ok((parsed, decision, allocation))
    }

    pub fn observe_valid_audio(
        &mut self,
        interleaved: &[f32],
    ) -> Result<Vec<f32>, Uac2FeedbackError> {
        self.concealer.observe_valid_packet(interleaved)
    }

    pub fn conceal_missing_audio(
        &mut self,
        frames_needed: usize,
        next_valid_first_frame: Option<&[f32]>,
    ) -> Result<ConcealmentOutcome, Uac2FeedbackError> {
        self.concealer
            .conceal_lost_packet(frames_needed, next_valid_first_frame)
    }

    pub fn audit_summary(&self) -> Uac2AuditSummary {
        let nominal_hz = self.sanitizer.config().nominal_sample_rate_hz;
        let last_q16 = self.accumulator.current_q16_16();
        let last_trim_ppm = self.pi.last_trim_ppm();
        let total_packets = self.accumulator.packet_index();
        let total_frames = self.accumulator.total_frames();
        let total_lost = self.concealer.total_lost_packets();
        let total_concealed = self.concealer.total_concealed_frames();

        let mut hash = FNV_OFFSET_BASIS;
        for byte in nominal_hz.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in last_q16.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in total_packets.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in total_frames.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in total_lost.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }

        Uac2AuditSummary {
            fingerprint: format!("uac2-fb-v1:{hash:016x}"),
            nominal_sample_rate_hz: nominal_hz,
            supported_rates_hz: standard_supported_sample_rates_hz(),
            last_feedback_q16_16: last_q16,
            last_trim_ppm,
            total_packets_allocated: total_packets,
            total_frames_allocated: total_frames,
            total_lost_packets: total_lost,
            total_concealed_frames: total_concealed,
            status_counts: self.sanitizer.status_counts().clone(),
            zone_counts: self.pi.zone_counts().clone(),
            concealment_counts: self.concealer.strategy_counts().clone(),
        }
    }
}

#[cfg(test)]
mod tests;
