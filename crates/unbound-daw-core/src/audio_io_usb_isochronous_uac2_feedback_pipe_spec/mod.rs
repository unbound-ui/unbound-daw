use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_HISTORY_ENTRIES: usize = 64;
const Q10_14_SCALE: f64 = 16_384.0;
const Q16_16_SCALE: f64 = 65_536.0;
const FULL_SPEED_INTERVALS_PER_SEC: f64 = 1_000.0;
const HIGH_SPEED_MICROFRAMES_PER_SEC: f64 = 8_000.0;
const DEFAULT_MAX_DRIFT_PPM: f64 = 1_000.0;
const DEFAULT_MAX_STEP_PPM: f64 = 150.0;
const DEFAULT_PI_KP: f64 = 0.08;
const DEFAULT_PI_KI: f64 = 0.01;
const DEFAULT_SMOOTHING_ALPHA: f64 = 0.25;
const DEFAULT_STALE_TIMEOUT_INTERVALS: u32 = 8;

pub fn supported_uac2_sample_rates() -> BTreeSet<u32> {
    let mut rates = BTreeSet::new();
    for rate in [
        44_100, 48_000, 88_200, 96_000, 176_400, 192_000, 352_800, 384_000,
    ] {
        rates.insert(rate);
    }
    rates
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UsbSpeedTier {
    FullSpeed,
    HighSpeed,
    SuperSpeed,
}

impl UsbSpeedTier {
    pub fn feedback_format(self) -> FeedbackFormat {
        match self {
            Self::FullSpeed => FeedbackFormat::Q10_14,
            Self::HighSpeed | Self::SuperSpeed => FeedbackFormat::Q16_16,
        }
    }

    pub fn feedback_byte_len(self) -> usize {
        self.feedback_format().byte_len()
    }

    pub fn intervals_per_sec(self, b_interval_power: u8) -> Result<f64, FeedbackPipeError> {
        match self {
            Self::FullSpeed => {
                if b_interval_power != 1 {
                    return Err(FeedbackPipeError::InvalidBInterval(b_interval_power));
                }
                Ok(FULL_SPEED_INTERVALS_PER_SEC)
            }
            Self::HighSpeed | Self::SuperSpeed => {
                if !(1..=4).contains(&b_interval_power) {
                    return Err(FeedbackPipeError::InvalidBInterval(b_interval_power));
                }
                let span = 1_u32 << (b_interval_power - 1);
                Ok(HIGH_SPEED_MICROFRAMES_PER_SEC / f64::from(span))
            }
        }
    }

    pub fn microframes_per_ms(self) -> u32 {
        match self {
            Self::FullSpeed => 1,
            Self::HighSpeed | Self::SuperSpeed => 8,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FullSpeed => "全速 (Full-Speed)",
            Self::HighSpeed => "高速 (High-Speed)",
            Self::SuperSpeed => "超速 (SuperSpeed)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FeedbackFormat {
    Q10_14,
    Q16_16,
}

impl FeedbackFormat {
    pub fn byte_len(self) -> usize {
        match self {
            Self::Q10_14 => 3,
            Self::Q16_16 => 4,
        }
    }

    pub fn scale(self) -> f64 {
        match self {
            Self::Q10_14 => Q10_14_SCALE,
            Self::Q16_16 => Q16_16_SCALE,
        }
    }

    pub fn decode_raw_bytes(self, payload: &[u8]) -> Result<u32, FeedbackPipeError> {
        let required = self.byte_len();
        if payload.len() != required {
            return Err(FeedbackPipeError::MalformedFeedbackPacket {
                required,
                actual: payload.len(),
            });
        }
        match self {
            Self::Q10_14 => {
                let raw = u32::from(payload[0])
                    | (u32::from(payload[1]) << 8)
                    | (u32::from(payload[2]) << 16);
                Ok(raw & 0x00FF_FFFF)
            }
            Self::Q16_16 => Ok(u32::from_le_bytes([
                payload[0], payload[1], payload[2], payload[3],
            ])),
        }
    }

    pub fn encode_samples_per_interval(
        self,
        samples_per_interval: f64,
    ) -> Result<Vec<u8>, FeedbackPipeError> {
        if !samples_per_interval.is_finite() || samples_per_interval <= 0.0 {
            return Err(FeedbackPipeError::NonFiniteInput("每周期采样数"));
        }
        let max_raw = match self {
            Self::Q10_14 => 0x00FF_FFFF_u32,
            Self::Q16_16 => u32::MAX,
        };
        let scaled = (samples_per_interval * self.scale()).round();
        if !scaled.is_finite() || scaled < 0.0 || scaled > f64::from(max_raw) {
            return Err(FeedbackPipeError::InvalidDriftLimit(
                "定点反馈值超出编码范围".to_string(),
            ));
        }
        let raw = scaled as u32;
        Ok(match self {
            Self::Q10_14 => vec![
                (raw & 0xFF) as u8,
                ((raw >> 8) & 0xFF) as u8,
                ((raw >> 16) & 0xFF) as u8,
            ],
            Self::Q16_16 => raw.to_le_bytes().to_vec(),
        })
    }

    pub fn raw_to_samples_per_interval(self, raw: u32) -> f64 {
        f64::from(raw) / self.scale()
    }
}

pub fn encode_uac2_feedback_bytes(
    rate_hz: f64,
    speed: UsbSpeedTier,
    b_interval_power: u8,
) -> Result<Vec<u8>, FeedbackPipeError> {
    if !rate_hz.is_finite() || rate_hz <= 0.0 {
        return Err(FeedbackPipeError::NonFiniteInput("采样率"));
    }
    let intervals_per_sec = speed.intervals_per_sec(b_interval_power)?;
    let samples_per_interval = rate_hz / intervals_per_sec;
    speed
        .feedback_format()
        .encode_samples_per_interval(samples_per_interval)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PipeEndpointId(u8);

impl PipeEndpointId {
    pub fn new(address: u8) -> Result<Self, FeedbackPipeError> {
        let is_in = (address & 0x80) != 0;
        let ep_num = address & 0x0F;
        if !is_in || ep_num == 0 || (address & 0x70) != 0 {
            return Err(FeedbackPipeError::InvalidEndpointAddress(address));
        }
        Ok(Self(address))
    }

    pub fn address(self) -> u8 {
        self.0
    }

    pub fn number(self) -> u8 {
        self.0 & 0x0F
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FeedbackPipeFault {
    StalePacket,
    OutOfRangeRate,
    MalformedPacket,
    ExcessiveJitter,
    BufferUnderrunRisk,
    BufferOverrunRisk,
}

impl FeedbackPipeFault {
    pub fn description_zh(self) -> &'static str {
        match self {
            Self::StalePacket => "反馈包超时未更新，已进入保持模式",
            Self::OutOfRangeRate => "反馈采样率超出允许漂移范围，已执行限幅",
            Self::MalformedPacket => "反馈包字节长度非法，已忽略该帧",
            Self::ExcessiveJitter => "相邻反馈漂移跳变过大，已执行斜率限制",
            Self::BufferUnderrunRisk => "缓冲水位低于下限，存在欠载风险",
            Self::BufferOverrunRisk => "缓冲水位高于上限，存在溢出风险",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum FeedbackPipeError {
    InvalidEndpointAddress(u8),
    UnsupportedSampleRate(u32),
    InvalidRefreshInterval(u8),
    InvalidBInterval(u8),
    InvalidDriftLimit(String),
    InvalidControllerGain(String),
    InvalidSmoothingAlpha(f64),
    InvalidWatermarks { low: u32, target: u32, high: u32 },
    InvalidTimeout(u32),
    MalformedFeedbackPacket { required: usize, actual: usize },
    EndpointMismatch { required: u8, actual: u8 },
    NonFiniteInput(&'static str),
    NonMonotonicSequence { last: u64, received: u64 },
    EndpointNotRegistered(u8),
}

impl fmt::Display for FeedbackPipeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEndpointAddress(addr) => {
                write!(f, "非法的 UAC2 反馈输入端点地址: 0x{addr:02X}")
            }
            Self::UnsupportedSampleRate(rate) => {
                write!(f, "不支持的 UAC2 标称采样率: {rate} Hz")
            }
            Self::InvalidRefreshInterval(refresh) => {
                write!(f, "非法的反馈刷新指数 bRefresh: {refresh}，允许范围 1..=9")
            }
            Self::InvalidBInterval(interval) => {
                write!(f, "非法的同步端点轮询间隔指数 bInterval: {interval}")
            }
            Self::InvalidDriftLimit(detail) => {
                write!(f, "漂移限幅参数无效: {detail}")
            }
            Self::InvalidControllerGain(detail) => {
                write!(f, "PI 控制器增益无效: {detail}")
            }
            Self::InvalidSmoothingAlpha(alpha) => {
                write!(f, "平滑系数无效: {alpha}，必须位于 (0.0, 1.0]")
            }
            Self::InvalidWatermarks { low, target, high } => {
                write!(
                    f,
                    "缓冲水位配置无效: 低水位={low}, 目标水位={target}, 高水位={high}"
                )
            }
            Self::InvalidTimeout(intervals) => {
                write!(f, "超时周期数无效: {intervals}，必须大于 0")
            }
            Self::MalformedFeedbackPacket { required, actual } => {
                write!(
                    f,
                    "反馈包长度错误: 期望 {required} 字节，实际 {actual} 字节"
                )
            }
            Self::EndpointMismatch { required, actual } => {
                write!(
                    f,
                    "反馈端点不匹配: 期望 0x{required:02X}，实际 0x{actual:02X}"
                )
            }
            Self::NonFiniteInput(label) => {
                write!(f, "输入参数非有限数值: {label}")
            }
            Self::NonMonotonicSequence { last, received } => {
                write!(
                    f,
                    "反馈包序号非单调递增: 上一序号 {last}，当前序号 {received}"
                )
            }
            Self::EndpointNotRegistered(addr) => {
                write!(f, "未注册的反馈端点: 0x{addr:02X}")
            }
        }
    }
}

impl std::error::Error for FeedbackPipeError {}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackPipeConfig {
    pub endpoint: PipeEndpointId,
    pub speed: UsbSpeedTier,
    pub nominal_sample_rate_hz: u32,
    pub b_interval_power: u8,
    pub b_refresh: u8,
    pub max_drift_ppm: f64,
    pub max_step_ppm: f64,
    pub pi_kp: f64,
    pub pi_ki: f64,
    pub smoothing_alpha: f64,
    pub target_buffer_frames: u32,
    pub low_watermark_frames: u32,
    pub high_watermark_frames: u32,
    pub stale_timeout_intervals: u32,
}

impl FeedbackPipeConfig {
    pub fn new_default(
        endpoint: PipeEndpointId,
        speed: UsbSpeedTier,
        nominal_sample_rate_hz: u32,
    ) -> Result<Self, FeedbackPipeError> {
        let cfg = Self {
            endpoint,
            speed,
            nominal_sample_rate_hz,
            b_interval_power: 1,
            b_refresh: 5,
            max_drift_ppm: DEFAULT_MAX_DRIFT_PPM,
            max_step_ppm: DEFAULT_MAX_STEP_PPM,
            pi_kp: DEFAULT_PI_KP,
            pi_ki: DEFAULT_PI_KI,
            smoothing_alpha: DEFAULT_SMOOTHING_ALPHA,
            target_buffer_frames: 128,
            low_watermark_frames: 64,
            high_watermark_frames: 192,
            stale_timeout_intervals: DEFAULT_STALE_TIMEOUT_INTERVALS,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), FeedbackPipeError> {
        if !supported_uac2_sample_rates().contains(&self.nominal_sample_rate_hz) {
            return Err(FeedbackPipeError::UnsupportedSampleRate(
                self.nominal_sample_rate_hz,
            ));
        }
        let _ = self.speed.intervals_per_sec(self.b_interval_power)?;
        if !(1..=9).contains(&self.b_refresh) {
            return Err(FeedbackPipeError::InvalidRefreshInterval(self.b_refresh));
        }
        if !self.max_drift_ppm.is_finite() || self.max_drift_ppm <= 0.0 {
            return Err(FeedbackPipeError::InvalidDriftLimit(
                "最大漂移 ppm 必须为正有限数".to_string(),
            ));
        }
        if !self.max_step_ppm.is_finite()
            || self.max_step_ppm <= 0.0
            || self.max_step_ppm > self.max_drift_ppm
        {
            return Err(FeedbackPipeError::InvalidDriftLimit(
                "单步斜率限制 ppm 必须大于 0 且不超过最大漂移 ppm".to_string(),
            ));
        }
        if !self.pi_kp.is_finite() || self.pi_kp < 0.0 {
            return Err(FeedbackPipeError::InvalidControllerGain(
                "比例增益 Kp 必须为非负有限数".to_string(),
            ));
        }
        if !self.pi_ki.is_finite() || self.pi_ki < 0.0 {
            return Err(FeedbackPipeError::InvalidControllerGain(
                "积分增益 Ki 必须为非负有限数".to_string(),
            ));
        }
        if !self.smoothing_alpha.is_finite()
            || self.smoothing_alpha <= 0.0
            || self.smoothing_alpha > 1.0
        {
            return Err(FeedbackPipeError::InvalidSmoothingAlpha(
                self.smoothing_alpha,
            ));
        }
        if !(self.low_watermark_frames < self.target_buffer_frames
            && self.target_buffer_frames < self.high_watermark_frames)
        {
            return Err(FeedbackPipeError::InvalidWatermarks {
                low: self.low_watermark_frames,
                target: self.target_buffer_frames,
                high: self.high_watermark_frames,
            });
        }
        if self.stale_timeout_intervals == 0 {
            return Err(FeedbackPipeError::InvalidTimeout(
                self.stale_timeout_intervals,
            ));
        }
        Ok(())
    }

    pub fn feedback_format(&self) -> FeedbackFormat {
        self.speed.feedback_format()
    }

    pub fn nominal_samples_per_interval(&self) -> Result<f64, FeedbackPipeError> {
        let intervals_per_sec = self.speed.intervals_per_sec(self.b_interval_power)?;
        Ok(f64::from(self.nominal_sample_rate_hz) / intervals_per_sec)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackSample {
    pub sequence: u64,
    pub endpoint: PipeEndpointId,
    pub raw_value: u32,
    pub samples_per_interval: f64,
    pub measured_rate_hz: f64,
    pub drift_ppm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompensationCommand {
    pub sequence: u64,
    pub endpoint: PipeEndpointId,
    pub target_rate_hz: f64,
    pub applied_drift_ppm: f64,
    pub resample_ratio: f64,
    pub packet_frame_budget: u32,
    pub fractional_carry: f64,
    pub buffer_error_frames: i64,
    pub active_faults: BTreeSet<FeedbackPipeFault>,
    pub holdover_active: bool,
}

#[derive(Debug, Clone)]
pub struct FeedbackPipeCompensator {
    config: FeedbackPipeConfig,
    filtered_ppm: f64,
    integral_ppm: f64,
    last_accepted_ppm: f64,
    fractional_carry: f64,
    last_sequence: Option<u64>,
    missed_intervals: u32,
    history: BTreeMap<u64, FeedbackSample>,
    active_faults: BTreeSet<FeedbackPipeFault>,
}

impl FeedbackPipeCompensator {
    pub fn new(config: FeedbackPipeConfig) -> Result<Self, FeedbackPipeError> {
        config.validate()?;
        Ok(Self {
            config,
            filtered_ppm: 0.0,
            integral_ppm: 0.0,
            last_accepted_ppm: 0.0,
            fractional_carry: 0.0,
            last_sequence: None,
            missed_intervals: 0,
            history: BTreeMap::new(),
            active_faults: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> &FeedbackPipeConfig {
        &self.config
    }

    pub fn active_faults(&self) -> &BTreeSet<FeedbackPipeFault> {
        &self.active_faults
    }

    pub fn history(&self) -> &BTreeMap<u64, FeedbackSample> {
        &self.history
    }

    pub fn last_command_metrics(&self) -> (f64, f64, f64) {
        (self.filtered_ppm, self.integral_ppm, self.fractional_carry)
    }

    pub fn reset(&mut self) {
        self.filtered_ppm = 0.0;
        self.integral_ppm = 0.0;
        self.last_accepted_ppm = 0.0;
        self.fractional_carry = 0.0;
        self.last_sequence = None;
        self.missed_intervals = 0;
        self.history.clear();
        self.active_faults.clear();
    }

    pub fn decode_packet(
        &self,
        sequence: u64,
        endpoint: PipeEndpointId,
        payload: &[u8],
    ) -> Result<FeedbackSample, FeedbackPipeError> {
        if endpoint != self.config.endpoint {
            return Err(FeedbackPipeError::EndpointMismatch {
                required: self.config.endpoint.address(),
                actual: endpoint.address(),
            });
        }
        let format = self.config.feedback_format();
        let raw_value = format.decode_raw_bytes(payload)?;
        let samples_per_interval = format.raw_to_samples_per_interval(raw_value);
        let intervals_per_sec = self
            .config
            .speed
            .intervals_per_sec(self.config.b_interval_power)?;
        let measured_rate_hz = samples_per_interval * intervals_per_sec;
        let nominal = f64::from(self.config.nominal_sample_rate_hz);
        let drift_ppm = ((measured_rate_hz - nominal) / nominal) * 1_000_000.0;
        if !measured_rate_hz.is_finite() || !drift_ppm.is_finite() {
            return Err(FeedbackPipeError::NonFiniteInput("反馈计算结果"));
        }
        Ok(FeedbackSample {
            sequence,
            endpoint,
            raw_value,
            samples_per_interval,
            measured_rate_hz,
            drift_ppm,
        })
    }

    pub fn ingest_packet(
        &mut self,
        sequence: u64,
        endpoint: PipeEndpointId,
        payload: &[u8],
        buffer_fill_frames: u32,
    ) -> Result<CompensationCommand, FeedbackPipeError> {
        if let Some(last) = self.last_sequence
            && sequence <= last
        {
            return Err(FeedbackPipeError::NonMonotonicSequence {
                last,
                received: sequence,
            });
        }

        let sample = match self.decode_packet(sequence, endpoint, payload) {
            Ok(sample) => sample,
            Err(err @ FeedbackPipeError::MalformedFeedbackPacket { .. }) => {
                self.active_faults
                    .insert(FeedbackPipeFault::MalformedPacket);
                return Err(err);
            }
            Err(err) => return Err(err),
        };

        self.active_faults
            .remove(&FeedbackPipeFault::MalformedPacket);
        self.active_faults.remove(&FeedbackPipeFault::StalePacket);
        self.missed_intervals = 0;

        let mut clamped_ppm = sample.drift_ppm;
        if clamped_ppm.abs() > self.config.max_drift_ppm {
            clamped_ppm = clamped_ppm.clamp(-self.config.max_drift_ppm, self.config.max_drift_ppm);
            self.active_faults.insert(FeedbackPipeFault::OutOfRangeRate);
        } else {
            self.active_faults
                .remove(&FeedbackPipeFault::OutOfRangeRate);
        }

        let delta = clamped_ppm - self.last_accepted_ppm;
        if delta.abs() > self.config.max_step_ppm {
            clamped_ppm = self.last_accepted_ppm + delta.signum() * self.config.max_step_ppm;
            self.active_faults
                .insert(FeedbackPipeFault::ExcessiveJitter);
        } else {
            self.active_faults
                .remove(&FeedbackPipeFault::ExcessiveJitter);
        }

        let alpha = self.config.smoothing_alpha;
        self.filtered_ppm = self.filtered_ppm + alpha * (clamped_ppm - self.filtered_ppm);
        self.last_accepted_ppm = clamped_ppm;
        self.last_sequence = Some(sequence);

        self.history.insert(sequence, sample);
        while self.history.len() > MAX_HISTORY_ENTRIES {
            if let Some(first_key) = self.history.keys().next().copied() {
                self.history.remove(&first_key);
            }
        }

        Ok(self.build_command(sequence, buffer_fill_frames, false))
    }

    pub fn step_holdover(&mut self, buffer_fill_frames: u32) -> CompensationCommand {
        self.missed_intervals = self.missed_intervals.saturating_add(1);
        let holdover_active = self.missed_intervals >= self.config.stale_timeout_intervals;
        if holdover_active {
            self.active_faults.insert(FeedbackPipeFault::StalePacket);
        }
        let seq = match self.last_sequence {
            Some(v) => v,
            None => 0,
        };
        self.build_command(seq, buffer_fill_frames, holdover_active)
    }

    fn build_command(
        &mut self,
        sequence: u64,
        buffer_fill_frames: u32,
        holdover_active: bool,
    ) -> CompensationCommand {
        let buffer_error_frames =
            i64::from(self.config.target_buffer_frames) - i64::from(buffer_fill_frames);

        if buffer_fill_frames < self.config.low_watermark_frames {
            self.active_faults
                .insert(FeedbackPipeFault::BufferUnderrunRisk);
            self.active_faults
                .remove(&FeedbackPipeFault::BufferOverrunRisk);
        } else if buffer_fill_frames > self.config.high_watermark_frames {
            self.active_faults
                .insert(FeedbackPipeFault::BufferOverrunRisk);
            self.active_faults
                .remove(&FeedbackPipeFault::BufferUnderrunRisk);
        } else {
            self.active_faults
                .remove(&FeedbackPipeFault::BufferUnderrunRisk);
            self.active_faults
                .remove(&FeedbackPipeFault::BufferOverrunRisk);
        }

        let err_f = buffer_error_frames as f64;
        let max_integral = self.config.max_drift_ppm * 0.5;
        self.integral_ppm =
            (self.integral_ppm + err_f * self.config.pi_ki).clamp(-max_integral, max_integral);
        let pi_adjust_ppm = err_f * self.config.pi_kp + self.integral_ppm;

        let applied_drift_ppm = (self.filtered_ppm + pi_adjust_ppm)
            .clamp(-self.config.max_drift_ppm, self.config.max_drift_ppm);

        let resample_ratio = 1.0 + applied_drift_ppm / 1_000_000.0;
        let nominal = f64::from(self.config.nominal_sample_rate_hz);
        let target_rate_hz = nominal * resample_ratio;

        let intervals_per_sec = match self
            .config
            .speed
            .intervals_per_sec(self.config.b_interval_power)
        {
            Ok(v) => v,
            Err(_) => HIGH_SPEED_MICROFRAMES_PER_SEC,
        };
        let exact_frames = (target_rate_hz / intervals_per_sec) + self.fractional_carry;
        let whole_frames = exact_frames.floor();
        let packet_frame_budget = if whole_frames <= 0.0 {
            0
        } else {
            whole_frames as u32
        };
        self.fractional_carry = (exact_frames - whole_frames).clamp(0.0, 1.0);

        CompensationCommand {
            sequence,
            endpoint: self.config.endpoint,
            target_rate_hz,
            applied_drift_ppm,
            resample_ratio,
            packet_frame_budget,
            fractional_carry: self.fractional_carry,
            buffer_error_frames,
            active_faults: self.active_faults.clone(),
            holdover_active,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FeedbackPipeRegistry {
    pipes: BTreeMap<PipeEndpointId, FeedbackPipeCompensator>,
}

impl FeedbackPipeRegistry {
    pub fn new() -> Self {
        Self {
            pipes: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, config: FeedbackPipeConfig) -> Result<(), FeedbackPipeError> {
        let ep = config.endpoint;
        let compensator = FeedbackPipeCompensator::new(config)?;
        self.pipes.insert(ep, compensator);
        Ok(())
    }

    pub fn remove(&mut self, endpoint: PipeEndpointId) -> Option<FeedbackPipeCompensator> {
        self.pipes.remove(&endpoint)
    }

    pub fn get(&self, endpoint: PipeEndpointId) -> Option<&FeedbackPipeCompensator> {
        self.pipes.get(&endpoint)
    }

    pub fn get_mut(&mut self, endpoint: PipeEndpointId) -> Option<&mut FeedbackPipeCompensator> {
        self.pipes.get_mut(&endpoint)
    }

    pub fn endpoint_ids(&self) -> BTreeSet<PipeEndpointId> {
        self.pipes.keys().copied().collect()
    }

    pub fn ingest(
        &mut self,
        sequence: u64,
        endpoint: PipeEndpointId,
        payload: &[u8],
        buffer_fill_frames: u32,
    ) -> Result<CompensationCommand, FeedbackPipeError> {
        let pipe = self
            .pipes
            .get_mut(&endpoint)
            .ok_or(FeedbackPipeError::EndpointNotRegistered(endpoint.address()))?;
        pipe.ingest_packet(sequence, endpoint, payload, buffer_fill_frames)
    }

    pub fn collect_fault_report(&self) -> BTreeMap<PipeEndpointId, BTreeSet<FeedbackPipeFault>> {
        let mut report = BTreeMap::new();
        for (ep, pipe) in &self.pipes {
            if !pipe.active_faults().is_empty() {
                report.insert(*ep, pipe.active_faults().clone());
            }
        }
        report
    }
}

#[cfg(test)]
mod tests;
