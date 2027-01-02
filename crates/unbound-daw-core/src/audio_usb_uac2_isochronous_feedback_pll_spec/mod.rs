use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const FULL_SPEED_INTERVALS_PER_SEC: f64 = 1_000.0;
const HIGH_SPEED_INTERVALS_PER_SEC: f64 = 8_000.0;
const FULL_SPEED_INTERVAL_US: f64 = 1_000.0;
const HIGH_SPEED_INTERVAL_US: f64 = 125.0;
const Q16_16_SCALE: f64 = 65_536.0;
const Q10_14_SCALE: f64 = 16_384.0;
const Q10_14_MAX_RAW: u32 = 0x00FF_FFFF;
const PPM_SCALE: f64 = 1_000_000.0;
const MIN_B_REFRESH: u8 = 1;
const MAX_B_REFRESH: u8 = 9;
const MAX_CHANNELS: u16 = 64;
const MIN_DRIFT_PPM: f64 = 1.0;
const MAX_DRIFT_PPM: f64 = 5_000.0;
const SUPPORTED_SAMPLE_RATES: [u32; 8] = [
    44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Uac2BusSpeed {
    FullSpeed,
    HighSpeed,
}

impl Uac2BusSpeed {
    pub fn intervals_per_second(self) -> f64 {
        match self {
            Self::FullSpeed => FULL_SPEED_INTERVALS_PER_SEC,
            Self::HighSpeed => HIGH_SPEED_INTERVALS_PER_SEC,
        }
    }

    pub fn interval_duration_us(self) -> f64 {
        match self {
            Self::FullSpeed => FULL_SPEED_INTERVAL_US,
            Self::HighSpeed => HIGH_SPEED_INTERVAL_US,
        }
    }

    pub fn feedback_format(self) -> FeedbackFixedPointFormat {
        match self {
            Self::FullSpeed => FeedbackFixedPointFormat::Q10_14,
            Self::HighSpeed => FeedbackFixedPointFormat::Q16_16,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FullSpeed => "全速总线",
            Self::HighSpeed => "高速总线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FeedbackFixedPointFormat {
    Q10_14,
    Q16_16,
}

impl FeedbackFixedPointFormat {
    pub fn byte_len(self) -> usize {
        match self {
            Self::Q10_14 => 3,
            Self::Q16_16 => 4,
        }
    }

    pub fn fractional_scale(self) -> f64 {
        match self {
            Self::Q10_14 => Q10_14_SCALE,
            Self::Q16_16 => Q16_16_SCALE,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Uac2FeedbackSpecError {
    UnsupportedSampleRate(u32),
    InvalidRefreshExponent(u8),
    InvalidChannelCount(u16),
    InvalidBytesPerSample(u8),
    InvalidDriftLimitPpm(f64),
    InvalidPacketJitterUs(f64),
    InvalidFeedbackByteLength { expected: usize, actual: usize },
    FeedbackValueOutOfRange { value: f64 },
    InvalidPllConfig(String),
    InvalidJitterBufferConfig(String),
    NonFiniteObservation(String),
}

impl fmt::Display for Uac2FeedbackSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSampleRate(rate) => {
                write!(f, "不支持的音频采样率：{} 赫兹", rate)
            }
            Self::InvalidRefreshExponent(exp) => {
                write!(f, "反馈刷新指数超出规范范围：{}（允许范围 1 至 9）", exp)
            }
            Self::InvalidChannelCount(ch) => {
                write!(f, "声道数量无效：{}（允许范围 1 至 64）", ch)
            }
            Self::InvalidBytesPerSample(bytes) => {
                write!(f, "单采样字节宽度无效：{}（仅支持 2、3 或 4 字节）", bytes)
            }
            Self::InvalidDriftLimitPpm(ppm) => {
                write!(
                    f,
                    "最大时钟漂移容限无效：{:.2} 百万分比（允许范围 1.00 至 5000.00）",
                    ppm
                )
            }
            Self::InvalidPacketJitterUs(us) => {
                write!(f, "总线包抖动预算无效：{:.2} 微秒（必须为非负有限值）", us)
            }
            Self::InvalidFeedbackByteLength { expected, actual } => {
                write!(
                    f,
                    "等时反馈包字节长度不匹配：期望 {} 字节，实际 {} 字节",
                    expected, actual
                )
            }
            Self::FeedbackValueOutOfRange { value } => {
                write!(f, "等时反馈数值超出定点编码范围：{:.6}", value)
            }
            Self::InvalidPllConfig(msg) => {
                write!(f, "锁相环参数配置无效：{}", msg)
            }
            Self::InvalidJitterBufferConfig(msg) => {
                write!(f, "抖动缓冲参数配置无效：{}", msg)
            }
            Self::NonFiniteObservation(msg) => {
                write!(f, "观测输入包含非有限数值：{}", msg)
            }
        }
    }
}

impl std::error::Error for Uac2FeedbackSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Uac2FeedbackWord {
    format: FeedbackFixedPointFormat,
    raw: u32,
}

impl Uac2FeedbackWord {
    pub fn encode(
        format: FeedbackFixedPointFormat,
        samples_per_interval: f64,
    ) -> Result<Self, Uac2FeedbackSpecError> {
        if !samples_per_interval.is_finite() || samples_per_interval <= 0.0 {
            return Err(Uac2FeedbackSpecError::FeedbackValueOutOfRange {
                value: samples_per_interval,
            });
        }
        let scaled = (samples_per_interval * format.fractional_scale()).round();
        let max_raw = match format {
            FeedbackFixedPointFormat::Q10_14 => Q10_14_MAX_RAW as f64,
            FeedbackFixedPointFormat::Q16_16 => u32::MAX as f64,
        };
        if !scaled.is_finite() || scaled < 1.0 || scaled > max_raw {
            return Err(Uac2FeedbackSpecError::FeedbackValueOutOfRange {
                value: samples_per_interval,
            });
        }
        Ok(Self {
            format,
            raw: scaled as u32,
        })
    }

    pub fn decode_le_bytes(
        format: FeedbackFixedPointFormat,
        bytes: &[u8],
    ) -> Result<Self, Uac2FeedbackSpecError> {
        let expected = format.byte_len();
        if bytes.len() != expected {
            return Err(Uac2FeedbackSpecError::InvalidFeedbackByteLength {
                expected,
                actual: bytes.len(),
            });
        }
        let raw = match format {
            FeedbackFixedPointFormat::Q10_14 => {
                u32::from(bytes[0]) | (u32::from(bytes[1]) << 8) | (u32::from(bytes[2]) << 16)
            }
            FeedbackFixedPointFormat::Q16_16 => {
                u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
            }
        };
        Ok(Self { format, raw })
    }

    pub fn to_le_bytes(self) -> Vec<u8> {
        match self.format {
            FeedbackFixedPointFormat::Q10_14 => vec![
                (self.raw & 0xFF) as u8,
                ((self.raw >> 8) & 0xFF) as u8,
                ((self.raw >> 16) & 0xFF) as u8,
            ],
            FeedbackFixedPointFormat::Q16_16 => self.raw.to_le_bytes().to_vec(),
        }
    }

    pub fn format(self) -> FeedbackFixedPointFormat {
        self.format
    }

    pub fn raw(self) -> u32 {
        self.raw
    }

    pub fn samples_per_interval(self) -> f64 {
        (self.raw as f64) / self.format.fractional_scale()
    }

    pub fn effective_sample_rate_hz(self, bus_speed: Uac2BusSpeed) -> f64 {
        self.samples_per_interval() * bus_speed.intervals_per_second()
    }

    pub fn drift_ppm(self, bus_speed: Uac2BusSpeed, nominal_sample_rate_hz: u32) -> f64 {
        let nominal = nominal_sample_rate_hz as f64;
        if nominal <= 0.0 {
            return 0.0;
        }
        let effective = self.effective_sample_rate_hz(bus_speed);
        ((effective - nominal) / nominal) * PPM_SCALE
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Uac2FeedbackEndpointConfig {
    pub bus_speed: Uac2BusSpeed,
    pub nominal_sample_rate_hz: u32,
    pub b_refresh: u8,
    pub channel_count: u16,
    pub bytes_per_sample: u8,
    pub max_drift_ppm: f64,
    pub max_packet_jitter_us: f64,
}

impl Uac2FeedbackEndpointConfig {
    pub fn validate(&self) -> Result<(), Uac2FeedbackSpecError> {
        if !SUPPORTED_SAMPLE_RATES.contains(&self.nominal_sample_rate_hz) {
            return Err(Uac2FeedbackSpecError::UnsupportedSampleRate(
                self.nominal_sample_rate_hz,
            ));
        }
        if self.b_refresh < MIN_B_REFRESH || self.b_refresh > MAX_B_REFRESH {
            return Err(Uac2FeedbackSpecError::InvalidRefreshExponent(
                self.b_refresh,
            ));
        }
        if self.channel_count == 0 || self.channel_count > MAX_CHANNELS {
            return Err(Uac2FeedbackSpecError::InvalidChannelCount(
                self.channel_count,
            ));
        }
        if !matches!(self.bytes_per_sample, 2 | 3 | 4) {
            return Err(Uac2FeedbackSpecError::InvalidBytesPerSample(
                self.bytes_per_sample,
            ));
        }
        if !self.max_drift_ppm.is_finite()
            || self.max_drift_ppm < MIN_DRIFT_PPM
            || self.max_drift_ppm > MAX_DRIFT_PPM
        {
            return Err(Uac2FeedbackSpecError::InvalidDriftLimitPpm(
                self.max_drift_ppm,
            ));
        }
        if !self.max_packet_jitter_us.is_finite() || self.max_packet_jitter_us < 0.0 {
            return Err(Uac2FeedbackSpecError::InvalidPacketJitterUs(
                self.max_packet_jitter_us,
            ));
        }
        Ok(())
    }

    pub fn feedback_period_intervals(&self) -> u32 {
        1u32 << u32::from(self.b_refresh)
    }

    pub fn feedback_period_ms(&self) -> f64 {
        (self.feedback_period_intervals() as f64) * self.bus_speed.interval_duration_us() / 1_000.0
    }

    pub fn nominal_samples_per_interval(&self) -> f64 {
        (self.nominal_sample_rate_hz as f64) / self.bus_speed.intervals_per_second()
    }

    pub fn min_samples_per_packet(&self) -> u32 {
        let low_rate = self.nominal_samples_per_interval() * (1.0 - self.max_drift_ppm / PPM_SCALE);
        let floored = low_rate.floor();
        if floored <= 1.0 {
            1
        } else {
            (floored as u32).saturating_sub(1).max(1)
        }
    }

    pub fn max_samples_per_packet(&self) -> u32 {
        let high_rate =
            self.nominal_samples_per_interval() * (1.0 + self.max_drift_ppm / PPM_SCALE);
        (high_rate.ceil() as u32).saturating_add(1)
    }

    pub fn max_packet_size_bytes(&self) -> u32 {
        self.max_samples_per_packet()
            .saturating_mul(u32::from(self.channel_count))
            .saturating_mul(u32::from(self.bytes_per_sample))
    }

    pub fn recommended_jitter_buffer_config(
        &self,
    ) -> Result<JitterBufferConfig, Uac2FeedbackSpecError> {
        self.validate()?;
        let jitter_frames = ((self.max_packet_jitter_us / 1_000_000.0)
            * (self.nominal_sample_rate_hz as f64))
            .ceil() as u32;
        let drift_per_feedback_frames = ((self.feedback_period_ms() / 1_000.0)
            * (self.nominal_sample_rate_hz as f64)
            * (self.max_drift_ppm / PPM_SCALE))
            .ceil() as u32;
        let packet_frames = self.max_samples_per_packet();
        let target_fill_frames = packet_frames
            .saturating_mul(3)
            .saturating_add(jitter_frames)
            .saturating_add(drift_per_feedback_frames.saturating_mul(2))
            .max(16);
        let low_watermark_frames = (target_fill_frames / 2).max(packet_frames);
        let high_watermark_frames = target_fill_frames
            .saturating_add(target_fill_frames / 2)
            .max(target_fill_frames.saturating_add(packet_frames));
        let capacity_frames = high_watermark_frames
            .saturating_add(target_fill_frames)
            .max(high_watermark_frames.saturating_add(16));
        let deadband_frames = (packet_frames / 4).max(2);
        let config = JitterBufferConfig {
            capacity_frames,
            target_fill_frames,
            low_watermark_frames,
            high_watermark_frames,
            deadband_frames,
            max_nudge_ppm: (self.max_drift_ppm * 0.25).clamp(15.0, 200.0),
        };
        config.validate()?;
        Ok(config)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PllLockState {
    Acquiring,
    Locked,
    Holdover,
    Unlocked,
}

impl PllLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Acquiring => "捕获中",
            Self::Locked => "已锁定",
            Self::Holdover => "保持中",
            Self::Unlocked => "失锁",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackPllConfig {
    pub loop_bandwidth_hz: f64,
    pub damping_factor: f64,
    pub lock_threshold_ppm: f64,
    pub lock_confirm_updates: u32,
    pub holdover_limit_updates: u32,
    pub max_step_ppm: f64,
}

impl FeedbackPllConfig {
    pub fn validate(&self) -> Result<(), Uac2FeedbackSpecError> {
        if !self.loop_bandwidth_hz.is_finite()
            || self.loop_bandwidth_hz <= 0.0
            || self.loop_bandwidth_hz > 50.0
        {
            return Err(Uac2FeedbackSpecError::InvalidPllConfig(
                "环路带宽必须位于 0 与 50 赫兹之间".to_string(),
            ));
        }
        if !self.damping_factor.is_finite()
            || self.damping_factor < 0.3
            || self.damping_factor > 2.5
        {
            return Err(Uac2FeedbackSpecError::InvalidPllConfig(
                "阻尼系数必须位于 0.30 至 2.50 之间".to_string(),
            ));
        }
        if !self.lock_threshold_ppm.is_finite()
            || self.lock_threshold_ppm <= 0.0
            || self.lock_threshold_ppm > 500.0
        {
            return Err(Uac2FeedbackSpecError::InvalidPllConfig(
                "锁定判定阈值必须位于 0 与 500 百万分比之间".to_string(),
            ));
        }
        if self.lock_confirm_updates == 0 {
            return Err(Uac2FeedbackSpecError::InvalidPllConfig(
                "锁定确认次数必须大于 0".to_string(),
            ));
        }
        if self.holdover_limit_updates == 0 {
            return Err(Uac2FeedbackSpecError::InvalidPllConfig(
                "保持容忍次数必须大于 0".to_string(),
            ));
        }
        if !self.max_step_ppm.is_finite() || self.max_step_ppm <= 0.0 {
            return Err(Uac2FeedbackSpecError::InvalidPllConfig(
                "单步频率跳变上限必须为正有限值".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllStepReport {
    pub accepted: bool,
    pub measured_drift_ppm: Option<f64>,
    pub estimated_drift_ppm: f64,
    pub filtered_samples_per_interval: f64,
    pub lock_state: PllLockState,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackPllState {
    endpoint: Uac2FeedbackEndpointConfig,
    config: FeedbackPllConfig,
    filtered_samples_per_interval: f64,
    integrator_ppm: f64,
    estimated_drift_ppm: f64,
    fractional_accumulator: f64,
    lock_state: PllLockState,
    accepted_updates: u64,
    rejected_updates: u64,
    consecutive_locked_updates: u32,
    consecutive_rejected_updates: u32,
    max_abs_drift_ppm: f64,
}

impl FeedbackPllState {
    pub fn new(
        endpoint: Uac2FeedbackEndpointConfig,
        config: FeedbackPllConfig,
    ) -> Result<Self, Uac2FeedbackSpecError> {
        endpoint.validate()?;
        config.validate()?;
        let nominal = endpoint.nominal_samples_per_interval();
        Ok(Self {
            endpoint,
            config,
            filtered_samples_per_interval: nominal,
            integrator_ppm: 0.0,
            estimated_drift_ppm: 0.0,
            fractional_accumulator: 0.0,
            lock_state: PllLockState::Acquiring,
            accepted_updates: 0,
            rejected_updates: 0,
            consecutive_locked_updates: 0,
            consecutive_rejected_updates: 0,
            max_abs_drift_ppm: 0.0,
        })
    }

    pub fn observe_feedback_word(&mut self, word: Uac2FeedbackWord) -> PllStepReport {
        if word.raw() == 0 {
            return self.record_rejection("收到全零等时反馈字，已拒绝并维持当前时钟估计");
        }
        let measured_ppm = word.drift_ppm(
            self.endpoint.bus_speed,
            self.endpoint.nominal_sample_rate_hz,
        );
        if !measured_ppm.is_finite() {
            return self.record_rejection("等时反馈漂移计算非有限值，已拒绝本次更新");
        }
        if measured_ppm.abs() > self.endpoint.max_drift_ppm {
            return self.record_rejection("等时反馈漂移超过端点容限，判定为异常离群包");
        }
        let step_delta = (measured_ppm - self.estimated_drift_ppm).abs();
        if self.accepted_updates > 0 && step_delta > self.config.max_step_ppm {
            return self.record_rejection("等时反馈单步跳变超过阈值，已过滤突变干扰");
        }

        let dt_s = self.endpoint.feedback_period_ms() / 1_000.0;
        let omega_n = 2.0 * std::f64::consts::PI * self.config.loop_bandwidth_hz;
        let wn_dt = (omega_n * dt_s).clamp(0.04, 0.85);
        let kp = (1.5 * wn_dt).clamp(0.08, 0.80);
        let ki = (0.75 * wn_dt / self.config.damping_factor).clamp(0.05, 0.45);

        let error_ppm = measured_ppm - self.estimated_drift_ppm;
        self.integrator_ppm = (self.integrator_ppm + ki * error_ppm)
            .clamp(-self.endpoint.max_drift_ppm, self.endpoint.max_drift_ppm);
        let next_drift = (self.integrator_ppm + kp * error_ppm)
            .clamp(-self.endpoint.max_drift_ppm, self.endpoint.max_drift_ppm);
        self.estimated_drift_ppm = next_drift;
        self.filtered_samples_per_interval = self.endpoint.nominal_samples_per_interval()
            * (1.0 + self.estimated_drift_ppm / PPM_SCALE);
        self.accepted_updates = self.accepted_updates.saturating_add(1);
        self.consecutive_rejected_updates = 0;
        if self.estimated_drift_ppm.abs() > self.max_abs_drift_ppm {
            self.max_abs_drift_ppm = self.estimated_drift_ppm.abs();
        }

        if error_ppm.abs() <= self.config.lock_threshold_ppm {
            self.consecutive_locked_updates = self.consecutive_locked_updates.saturating_add(1);
            if self.consecutive_locked_updates >= self.config.lock_confirm_updates {
                self.lock_state = PllLockState::Locked;
            }
        } else {
            self.consecutive_locked_updates = 0;
            if self.lock_state != PllLockState::Acquiring {
                self.lock_state = PllLockState::Acquiring;
            }
        }

        PllStepReport {
            accepted: true,
            measured_drift_ppm: Some(measured_ppm),
            estimated_drift_ppm: self.estimated_drift_ppm,
            filtered_samples_per_interval: self.filtered_samples_per_interval,
            lock_state: self.lock_state,
            diagnostic_zh: format!(
                "反馈更新已采纳，实测漂移 {:.2} 百万分比，估计漂移 {:.2} 百万分比，状态：{}",
                measured_ppm,
                self.estimated_drift_ppm,
                self.lock_state.label_zh()
            ),
        }
    }

    pub fn observe_missing_feedback(&mut self) -> PllStepReport {
        self.record_rejection("本刷新周期未收到等时反馈包，维持上一周期时钟估计")
    }

    fn record_rejection(&mut self, reason_zh: &str) -> PllStepReport {
        self.rejected_updates = self.rejected_updates.saturating_add(1);
        self.consecutive_rejected_updates = self.consecutive_rejected_updates.saturating_add(1);
        self.consecutive_locked_updates = 0;
        if self.consecutive_rejected_updates >= self.config.holdover_limit_updates {
            self.lock_state = PllLockState::Unlocked;
        } else {
            self.lock_state = PllLockState::Holdover;
        }
        PllStepReport {
            accepted: false,
            measured_drift_ppm: None,
            estimated_drift_ppm: self.estimated_drift_ppm,
            filtered_samples_per_interval: self.filtered_samples_per_interval,
            lock_state: self.lock_state,
            diagnostic_zh: format!("{}（当前状态：{}）", reason_zh, self.lock_state.label_zh()),
        }
    }

    pub fn schedule_packet_frames(&mut self, extra_nudge_ppm: f64) -> u32 {
        let clamped_nudge = if extra_nudge_ppm.is_finite() {
            extra_nudge_ppm.clamp(-self.endpoint.max_drift_ppm, self.endpoint.max_drift_ppm)
        } else {
            0.0
        };
        let target_samples = self.filtered_samples_per_interval * (1.0 + clamped_nudge / PPM_SCALE);
        self.fractional_accumulator += target_samples;
        let integer_frames = self.fractional_accumulator.floor();
        self.fractional_accumulator -= integer_frames;
        let raw_count = if integer_frames < 1.0 {
            1
        } else {
            integer_frames as u32
        };
        raw_count.clamp(
            self.endpoint.min_samples_per_packet(),
            self.endpoint.max_samples_per_packet(),
        )
    }

    pub fn lock_state(&self) -> PllLockState {
        self.lock_state
    }

    pub fn estimated_drift_ppm(&self) -> f64 {
        self.estimated_drift_ppm
    }

    pub fn filtered_samples_per_interval(&self) -> f64 {
        self.filtered_samples_per_interval
    }

    pub fn effective_sample_rate_hz(&self) -> f64 {
        self.filtered_samples_per_interval * self.endpoint.bus_speed.intervals_per_second()
    }

    pub fn accepted_updates(&self) -> u64 {
        self.accepted_updates
    }

    pub fn rejected_updates(&self) -> u64 {
        self.rejected_updates
    }

    pub fn max_abs_drift_ppm(&self) -> f64 {
        self.max_abs_drift_ppm
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BufferHealthZone {
    UnderrunRisk,
    LowDrift,
    Nominal,
    HighDrift,
    OverrunRisk,
}

impl BufferHealthZone {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UnderrunRisk => "欠载风险区",
            Self::LowDrift => "偏低漂移区",
            Self::Nominal => "健康目标区",
            Self::HighDrift => "偏高漂移区",
            Self::OverrunRisk => "溢出风险区",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JitterBufferConfig {
    pub capacity_frames: u32,
    pub target_fill_frames: u32,
    pub low_watermark_frames: u32,
    pub high_watermark_frames: u32,
    pub deadband_frames: u32,
    pub max_nudge_ppm: f64,
}

impl JitterBufferConfig {
    pub fn validate(&self) -> Result<(), Uac2FeedbackSpecError> {
        if self.capacity_frames < 8 {
            return Err(Uac2FeedbackSpecError::InvalidJitterBufferConfig(
                "抖动缓冲容量必须不少于 8 帧".to_string(),
            ));
        }
        if self.low_watermark_frames == 0
            || self.low_watermark_frames >= self.target_fill_frames
            || self.target_fill_frames >= self.high_watermark_frames
            || self.high_watermark_frames >= self.capacity_frames
        {
            return Err(Uac2FeedbackSpecError::InvalidJitterBufferConfig(
                "水位配置必须满足 0 < 低水位 < 目标水位 < 高水位 < 总容量".to_string(),
            ));
        }
        if self.deadband_frames >= self.target_fill_frames {
            return Err(Uac2FeedbackSpecError::InvalidJitterBufferConfig(
                "死区宽度必须小于目标水位".to_string(),
            ));
        }
        if !self.max_nudge_ppm.is_finite()
            || self.max_nudge_ppm <= 0.0
            || self.max_nudge_ppm > 1_000.0
        {
            return Err(Uac2FeedbackSpecError::InvalidJitterBufferConfig(
                "缓冲微调上限必须位于 0 与 1000 百万分比之间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BufferAdjustmentCommand {
    pub zone: BufferHealthZone,
    pub ratio_nudge_ppm: f64,
    pub action_zh: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct JitterBufferState {
    config: JitterBufferConfig,
    current_fill_frames: u32,
    min_observed_fill: u32,
    max_observed_fill: u32,
    underrun_events: u64,
    overrun_events: u64,
    zone_ticks: BTreeMap<BufferHealthZone, u64>,
}

impl JitterBufferState {
    pub fn new(config: JitterBufferConfig) -> Result<Self, Uac2FeedbackSpecError> {
        config.validate()?;
        let initial = config.target_fill_frames;
        Ok(Self {
            config,
            current_fill_frames: initial,
            min_observed_fill: initial,
            max_observed_fill: initial,
            underrun_events: 0,
            overrun_events: 0,
            zone_ticks: BTreeMap::new(),
        })
    }

    pub fn evaluate_adjustment(&self) -> BufferAdjustmentCommand {
        let fill = self.current_fill_frames;
        let target = self.config.target_fill_frames;
        let diff = (target as f64) - (fill as f64);
        if fill <= self.config.low_watermark_frames {
            let zone = if fill <= self.config.low_watermark_frames / 2 {
                BufferHealthZone::UnderrunRisk
            } else {
                BufferHealthZone::LowDrift
            };
            let span = (target - self.config.low_watermark_frames).max(1) as f64;
            let ratio = ((diff / span) * self.config.max_nudge_ppm * 0.6)
                .clamp(0.0, self.config.max_nudge_ppm);
            let action_zh = match zone {
                BufferHealthZone::UnderrunRisk => "缓冲接近欠载，按上限正向补偿发送速率",
                _ => "缓冲偏低，适度提高发送速率以回补目标水位",
            };
            return BufferAdjustmentCommand {
                zone,
                ratio_nudge_ppm: ratio,
                action_zh,
            };
        }
        if fill >= self.config.high_watermark_frames {
            let zone =
                if fill >= (self.config.high_watermark_frames + self.config.capacity_frames) / 2 {
                    BufferHealthZone::OverrunRisk
                } else {
                    BufferHealthZone::HighDrift
                };
            let span = (self.config.high_watermark_frames - target).max(1) as f64;
            let ratio = ((diff / span) * self.config.max_nudge_ppm * 0.6)
                .clamp(-self.config.max_nudge_ppm, 0.0);
            let action_zh = match zone {
                BufferHealthZone::OverrunRisk => "缓冲接近溢出，按下限负向回拉发送速率",
                _ => "缓冲偏高，适度降低发送速率以收敛至目标水位",
            };
            return BufferAdjustmentCommand {
                zone,
                ratio_nudge_ppm: ratio,
                action_zh,
            };
        }
        if diff.abs() <= (self.config.deadband_frames as f64) {
            return BufferAdjustmentCommand {
                zone: BufferHealthZone::Nominal,
                ratio_nudge_ppm: 0.0,
                action_zh: "缓冲位于死区之内，保持锁相环原生速率",
            };
        }
        let span =
            (self.config.high_watermark_frames - self.config.low_watermark_frames).max(1) as f64;
        let ratio = ((diff / span) * self.config.max_nudge_ppm)
            .clamp(-self.config.max_nudge_ppm, self.config.max_nudge_ppm);
        let (zone, action_zh) = if diff > 0.0 {
            (BufferHealthZone::LowDrift, "缓冲略低于目标，温和正向微调")
        } else {
            (BufferHealthZone::HighDrift, "缓冲略高于目标，温和负向微调")
        };
        BufferAdjustmentCommand {
            zone,
            ratio_nudge_ppm: ratio,
            action_zh,
        }
    }

    pub fn apply_interval_transfer(
        &mut self,
        produced_frames: u32,
        consumed_frames: u32,
    ) -> BufferAdjustmentCommand {
        let after_produce = self.current_fill_frames.saturating_add(produced_frames);
        let capped_produce = if after_produce > self.config.capacity_frames {
            self.overrun_events = self.overrun_events.saturating_add(1);
            self.config.capacity_frames
        } else {
            after_produce
        };
        if consumed_frames > capped_produce {
            self.underrun_events = self.underrun_events.saturating_add(1);
            self.current_fill_frames = 0;
        } else {
            self.current_fill_frames = capped_produce - consumed_frames;
        }
        if self.current_fill_frames < self.min_observed_fill {
            self.min_observed_fill = self.current_fill_frames;
        }
        if self.current_fill_frames > self.max_observed_fill {
            self.max_observed_fill = self.current_fill_frames;
        }
        let cmd = self.evaluate_adjustment();
        let entry = self.zone_ticks.entry(cmd.zone).or_insert(0);
        *entry = entry.saturating_add(1);
        cmd
    }

    pub fn current_fill_frames(&self) -> u32 {
        self.current_fill_frames
    }

    pub fn min_observed_fill(&self) -> u32 {
        self.min_observed_fill
    }

    pub fn max_observed_fill(&self) -> u32 {
        self.max_observed_fill
    }

    pub fn underrun_events(&self) -> u64 {
        self.underrun_events
    }

    pub fn overrun_events(&self) -> u64 {
        self.overrun_events
    }

    pub fn zone_ticks(&self) -> &BTreeMap<BufferHealthZone, u64> {
        &self.zone_ticks
    }

    pub fn config(&self) -> &JitterBufferConfig {
        &self.config
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticFlag {
    FeedbackPacketRejected,
    PllHoldoverActive,
    PllUnlocked,
    BufferUnderrunOccurred,
    BufferOverrunOccurred,
    HighClockDriftObserved,
}

impl DiagnosticFlag {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FeedbackPacketRejected => "存在被拒反馈包",
            Self::PllHoldoverActive => "锁相环曾进入保持态",
            Self::PllUnlocked => "锁相环曾发生失锁",
            Self::BufferUnderrunOccurred => "抖动缓冲发生欠载",
            Self::BufferOverrunOccurred => "抖动缓冲发生溢出",
            Self::HighClockDriftObserved => "观测到显著时钟漂移",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PipelineTickInput<'a> {
    pub feedback_packet_bytes: Option<&'a [u8]>,
    pub expect_feedback_this_interval: bool,
    pub device_consumed_frames: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PipelineTickResult {
    pub interval_index: u64,
    pub scheduled_packet_frames: u32,
    pub pll_report: Option<PllStepReport>,
    pub buffer_command: BufferAdjustmentCommand,
    pub current_fill_frames: u32,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PipelineAuditSummary {
    pub bus_speed: Uac2BusSpeed,
    pub nominal_sample_rate_hz: u32,
    pub effective_sample_rate_hz: f64,
    pub estimated_drift_ppm: f64,
    pub max_abs_drift_ppm: f64,
    pub lock_state: PllLockState,
    pub total_intervals: u64,
    pub accepted_feedback_updates: u64,
    pub rejected_feedback_updates: u64,
    pub min_fill_frames: u32,
    pub max_fill_frames: u32,
    pub underrun_events: u64,
    pub overrun_events: u64,
    pub zone_distribution: BTreeMap<BufferHealthZone, u64>,
    pub diagnostic_flags: BTreeSet<DiagnosticFlag>,
    pub verdict_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IsochronousFeedbackPipeline {
    endpoint: Uac2FeedbackEndpointConfig,
    pll: FeedbackPllState,
    jitter_buffer: JitterBufferState,
    interval_index: u64,
    diagnostic_flags: BTreeSet<DiagnosticFlag>,
}

impl IsochronousFeedbackPipeline {
    pub fn new(
        endpoint: Uac2FeedbackEndpointConfig,
        pll_config: FeedbackPllConfig,
        buffer_config: JitterBufferConfig,
    ) -> Result<Self, Uac2FeedbackSpecError> {
        let pll = FeedbackPllState::new(endpoint.clone(), pll_config)?;
        let jitter_buffer = JitterBufferState::new(buffer_config)?;
        Ok(Self {
            endpoint,
            pll,
            jitter_buffer,
            interval_index: 0,
            diagnostic_flags: BTreeSet::new(),
        })
    }

    pub fn process_interval(
        &mut self,
        input: PipelineTickInput<'_>,
    ) -> Result<PipelineTickResult, Uac2FeedbackSpecError> {
        self.interval_index = self.interval_index.saturating_add(1);
        let pll_report = match input.feedback_packet_bytes {
            Some(raw_bytes) => {
                let word = Uac2FeedbackWord::decode_le_bytes(
                    self.endpoint.bus_speed.feedback_format(),
                    raw_bytes,
                )?;
                let report = self.pll.observe_feedback_word(word);
                self.record_pll_flags(&report);
                Some(report)
            }
            None if input.expect_feedback_this_interval => {
                let report = self.pll.observe_missing_feedback();
                self.record_pll_flags(&report);
                Some(report)
            }
            None => None,
        };

        let pre_cmd = self.jitter_buffer.evaluate_adjustment();
        let scheduled_packet_frames = self.pll.schedule_packet_frames(pre_cmd.ratio_nudge_ppm);
        let buffer_command = self
            .jitter_buffer
            .apply_interval_transfer(scheduled_packet_frames, input.device_consumed_frames);

        if self.jitter_buffer.underrun_events() > 0 {
            self.diagnostic_flags
                .insert(DiagnosticFlag::BufferUnderrunOccurred);
        }
        if self.jitter_buffer.overrun_events() > 0 {
            self.diagnostic_flags
                .insert(DiagnosticFlag::BufferOverrunOccurred);
        }

        let current_fill_frames = self.jitter_buffer.current_fill_frames();
        let diagnostic_zh = format!(
            "第 {} 周期（{}）：调度 {} 帧，缓冲水位 {} 帧（{}），{}",
            self.interval_index,
            self.endpoint.bus_speed.label_zh(),
            scheduled_packet_frames,
            current_fill_frames,
            buffer_command.zone.label_zh(),
            buffer_command.action_zh
        );

        Ok(PipelineTickResult {
            interval_index: self.interval_index,
            scheduled_packet_frames,
            pll_report,
            buffer_command,
            current_fill_frames,
            diagnostic_zh,
        })
    }

    fn record_pll_flags(&mut self, report: &PllStepReport) {
        if !report.accepted {
            self.diagnostic_flags
                .insert(DiagnosticFlag::FeedbackPacketRejected);
        }
        match report.lock_state {
            PllLockState::Holdover => {
                self.diagnostic_flags
                    .insert(DiagnosticFlag::PllHoldoverActive);
            }
            PllLockState::Unlocked => {
                self.diagnostic_flags.insert(DiagnosticFlag::PllUnlocked);
            }
            PllLockState::Acquiring | PllLockState::Locked => {}
        }
        if report.estimated_drift_ppm.abs() > self.endpoint.max_drift_ppm * 0.5 {
            self.diagnostic_flags
                .insert(DiagnosticFlag::HighClockDriftObserved);
        }
    }

    pub fn audit_summary(&self) -> PipelineAuditSummary {
        let verdict_zh = if self.jitter_buffer.underrun_events() > 0
            || self.jitter_buffer.overrun_events() > 0
            || self.pll.lock_state() == PllLockState::Unlocked
        {
            "管道存在同步异常或缓冲越界，建议增大抖动缓冲余量并检查反馈端点时钟质量".to_string()
        } else if self.pll.lock_state() == PllLockState::Locked {
            "异步等时反馈锁相环已稳定锁定，抖动缓冲零欠载零溢出".to_string()
        } else {
            "异步等时反馈锁相环仍在收敛或保持阶段，缓冲水位维持安全".to_string()
        };

        PipelineAuditSummary {
            bus_speed: self.endpoint.bus_speed,
            nominal_sample_rate_hz: self.endpoint.nominal_sample_rate_hz,
            effective_sample_rate_hz: self.pll.effective_sample_rate_hz(),
            estimated_drift_ppm: self.pll.estimated_drift_ppm(),
            max_abs_drift_ppm: self.pll.max_abs_drift_ppm(),
            lock_state: self.pll.lock_state(),
            total_intervals: self.interval_index,
            accepted_feedback_updates: self.pll.accepted_updates(),
            rejected_feedback_updates: self.pll.rejected_updates(),
            min_fill_frames: self.jitter_buffer.min_observed_fill(),
            max_fill_frames: self.jitter_buffer.max_observed_fill(),
            underrun_events: self.jitter_buffer.underrun_events(),
            overrun_events: self.jitter_buffer.overrun_events(),
            zone_distribution: self.jitter_buffer.zone_ticks().clone(),
            diagnostic_flags: self.diagnostic_flags.clone(),
            verdict_zh,
        }
    }

    pub fn endpoint(&self) -> &Uac2FeedbackEndpointConfig {
        &self.endpoint
    }

    pub fn pll(&self) -> &FeedbackPllState {
        &self.pll
    }

    pub fn jitter_buffer(&self) -> &JitterBufferState {
        &self.jitter_buffer
    }
}

#[cfg(test)]
mod tests;
