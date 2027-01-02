use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::f64::consts::PI;
use std::fmt;

const DEFAULT_MIN_CROSSFADE_FRAMES: usize = 32;
const DEFAULT_MAX_CROSSFADE_FRAMES: usize = 192_000;
const DEFAULT_MAX_LATENCY_SAMPLES: usize = 65_536;
const DEFAULT_MAX_GRAPH_NODES: usize = 4_096;
const DEFAULT_MAX_CHANNELS: usize = 64;
const DEFAULT_TAIL_THRESHOLD_LINEAR: f64 = 1.0e-5;
const DEFAULT_CLICK_DELTA_THRESHOLD: f64 = 0.25;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BypassSpecError {
    InvalidSampleRate {
        rate_hz: u32,
    },
    InvalidChannelCount {
        channels: usize,
        max_channels: usize,
    },
    InvalidCrossfadeFrames {
        frames: usize,
        min_frames: usize,
        max_frames: usize,
    },
    InvalidLatency {
        latency_samples: usize,
        max_latency_samples: usize,
    },
    InvalidTailThreshold {
        bits: u64,
    },
    InvalidClickThreshold {
        bits: u64,
    },
    BufferLengthMismatch {
        expected: usize,
        actual: usize,
        role: &'static str,
    },
    NonFiniteSample {
        channel: usize,
        frame_index: usize,
        role: &'static str,
    },
    DuplicateNodeId {
        node_id: u64,
    },
    NodeNotFound {
        node_id: u64,
    },
    SelfEdgeForbidden {
        node_id: u64,
    },
    CycleDetected {
        node_id: u64,
    },
    GraphCapacityExceeded {
        max_nodes: usize,
    },
    EmptyAbGroup,
    InvalidAbOverlap {
        node_id: u64,
    },
    InvalidDelayLineCapacity {
        required: usize,
        capacity: usize,
    },
    UnsupportedBypassState {
        node_id: u64,
        reason: String,
    },
    BatchValidationFailed {
        failed_node_id: u64,
        detail: String,
    },
}

impl fmt::Display for BypassSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(
                    f,
                    "采样率非法：{} Hz，必须大于 0 且不超过 768000 Hz",
                    rate_hz
                )
            }
            Self::InvalidChannelCount {
                channels,
                max_channels,
            } => {
                write!(
                    f,
                    "声道数非法：{}，有效范围为 1..={}",
                    channels, max_channels
                )
            }
            Self::InvalidCrossfadeFrames {
                frames,
                min_frames,
                max_frames,
            } => {
                write!(
                    f,
                    "交叉淡化帧数非法：{}，允许范围为 {}..={}",
                    frames, min_frames, max_frames
                )
            }
            Self::InvalidLatency {
                latency_samples,
                max_latency_samples,
            } => {
                write!(
                    f,
                    "节点延迟采样数非法：{}，最大允许 {}",
                    latency_samples, max_latency_samples
                )
            }
            Self::InvalidTailThreshold { bits } => {
                write!(f, "尾音衰减阈值非法（IEEE 754 位表示 0x{:016x}）", bits)
            }
            Self::InvalidClickThreshold { bits } => {
                write!(f, "爆音阶跃检测阈值非法（IEEE 754 位表示 0x{:016x}）", bits)
            }
            Self::BufferLengthMismatch {
                expected,
                actual,
                role,
            } => {
                write!(
                    f,
                    "{}缓冲区长度不匹配：期望 {} 个采样，实际 {} 个采样",
                    role, expected, actual
                )
            }
            Self::NonFiniteSample {
                channel,
                frame_index,
                role,
            } => {
                write!(
                    f,
                    "检测到非有限采样值（{}，声道 {}，帧索引 {}）",
                    role, channel, frame_index
                )
            }
            Self::DuplicateNodeId { node_id } => {
                write!(f, "音频图节点标识重复：{}", node_id)
            }
            Self::NodeNotFound { node_id } => {
                write!(f, "音频图节点不存在：{}", node_id)
            }
            Self::SelfEdgeForbidden { node_id } => {
                write!(f, "音频图不允许节点自环：{}", node_id)
            }
            Self::CycleDetected { node_id } => {
                write!(f, "音频图拓扑存在环路，涉及节点：{}", node_id)
            }
            Self::GraphCapacityExceeded { max_nodes } => {
                write!(f, "音频图节点数量超出上限：最多允许 {} 个节点", max_nodes)
            }
            Self::EmptyAbGroup => {
                write!(f, "A/B 对比分组不能为空")
            }
            Self::InvalidAbOverlap { node_id } => {
                write!(f, "A/B 对比分组存在重叠节点：{}", node_id)
            }
            Self::InvalidDelayLineCapacity { required, capacity } => {
                write!(
                    f,
                    "干路延迟对齐缓冲区容量不足：需要 {} 帧，当前容量 {} 帧",
                    required, capacity
                )
            }
            Self::UnsupportedBypassState { node_id, reason } => {
                write!(f, "节点 {} 当前旁通状态不支持该操作：{}", node_id, reason)
            }
            Self::BatchValidationFailed {
                failed_node_id,
                detail,
            } => {
                write!(
                    f,
                    "批量旁通事务校验失败，问题节点 {}：{}",
                    failed_node_id, detail
                )
            }
        }
    }
}

impl Error for BypassSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BypassMode {
    HardBypass,
    CrossfadeZeroLatency,
    SmartTailBypass,
    MuteWetOnly,
}

impl BypassMode {
    pub fn as_code(self) -> u8 {
        match self {
            Self::HardBypass => 0,
            Self::CrossfadeZeroLatency => 1,
            Self::SmartTailBypass => 2,
            Self::MuteWetOnly => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HardBypass => "硬旁通",
            Self::CrossfadeZeroLatency => "零延迟交叉淡化旁通",
            Self::SmartTailBypass => "智能尾音衰减旁通",
            Self::MuteWetOnly => "仅静音湿路输出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    EqualPowerCosine,
    SCurveSmoothstep,
    QuarterSine,
}

impl CrossfadeCurve {
    pub fn as_code(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::EqualPower => 1,
            Self::EqualPowerCosine => 2,
            Self::SCurveSmoothstep => 3,
            Self::QuarterSine => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性淡化",
            Self::EqualPower => "等功率三角淡化",
            Self::EqualPowerCosine => "等功率升余弦淡化",
            Self::SCurveSmoothstep => "S 型平滑淡化",
            Self::QuarterSine => "四分之一正弦淡化",
        }
    }

    pub fn evaluate(self, raw_progress: f64) -> GainPair {
        let t = clamp_progress(raw_progress);
        if t <= 0.0 {
            return GainPair {
                wet_gain: 1.0,
                dry_gain: 0.0,
            };
        }
        if t >= 1.0 {
            return GainPair {
                wet_gain: 0.0,
                dry_gain: 1.0,
            };
        }
        let (wet, dry) = match self {
            Self::Linear => (1.0 - t, t),
            Self::EqualPower => {
                let angle = t * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::EqualPowerCosine => {
                let dry_raw = 0.5 * (1.0 - (t * PI).cos());
                let wet_raw = 1.0 - dry_raw;
                (wet_raw.sqrt(), dry_raw.sqrt())
            }
            Self::SCurveSmoothstep => {
                let s = t * t * (3.0 - 2.0 * t);
                (1.0 - s, s)
            }
            Self::QuarterSine => {
                let angle = t * FRAC_PI_2;
                (1.0 - angle.sin(), angle.sin())
            }
        };
        GainPair {
            wet_gain: sanitize_gain(wet),
            dry_gain: sanitize_gain(dry),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainPair {
    pub wet_gain: f64,
    pub dry_gain: f64,
}

impl GainPair {
    pub fn total_amplitude(self) -> f64 {
        self.wet_gain + self.dry_gain
    }

    pub fn total_power(self) -> f64 {
        self.wet_gain * self.wet_gain + self.dry_gain * self.dry_gain
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NonFinitePolicy {
    RejectWithError,
    SanitizeToZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeBypassState {
    Active,
    Bypassing {
        elapsed_frames: usize,
        total_frames: usize,
    },
    TailDraining {
        elapsed_frames: usize,
        max_tail_frames: usize,
    },
    Bypassed,
    Enabling {
        elapsed_frames: usize,
        total_frames: usize,
    },
}

impl NodeBypassState {
    pub fn is_fully_bypassed(self) -> bool {
        matches!(self, Self::Bypassed)
    }

    pub fn is_active(self) -> bool {
        matches!(self, Self::Active)
    }

    pub fn is_transitioning(self) -> bool {
        matches!(
            self,
            Self::Bypassing { .. } | Self::Enabling { .. } | Self::TailDraining { .. }
        )
    }

    pub fn status_code(self) -> u8 {
        match self {
            Self::Active => 0,
            Self::Bypassing { .. } => 1,
            Self::TailDraining { .. } => 2,
            Self::Bypassed => 3,
            Self::Enabling { .. } => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BypassTransitionEvent {
    pub node_id: u64,
    pub from_state_code: u8,
    pub to_state_code: u8,
    pub at_frame: u64,
    pub crossfade_frames: usize,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BypassConfig {
    pub sample_rate_hz: u32,
    pub channels: usize,
    pub node_latency_samples: usize,
    pub crossfade_frames: usize,
    pub curve: CrossfadeCurve,
    pub mode: BypassMode,
    pub tail_threshold_linear: f64,
    pub max_tail_frames: usize,
    pub click_delta_threshold: f64,
    pub non_finite_policy: NonFinitePolicy,
}

impl BypassConfig {
    pub fn standard(sample_rate_hz: u32, channels: usize, node_latency_samples: usize) -> Self {
        let frames = ((u64::from(sample_rate_hz) * 5) / 1000) as usize;
        let bounded = frames.clamp(DEFAULT_MIN_CROSSFADE_FRAMES, DEFAULT_MAX_CROSSFADE_FRAMES);
        Self {
            sample_rate_hz,
            channels,
            node_latency_samples,
            crossfade_frames: bounded,
            curve: CrossfadeCurve::EqualPower,
            mode: BypassMode::CrossfadeZeroLatency,
            tail_threshold_linear: DEFAULT_TAIL_THRESHOLD_LINEAR,
            max_tail_frames: sample_rate_hz as usize * 2,
            click_delta_threshold: DEFAULT_CLICK_DELTA_THRESHOLD,
            non_finite_policy: NonFinitePolicy::SanitizeToZero,
        }
    }

    pub fn validate(&self) -> Result<(), BypassSpecError> {
        if self.sample_rate_hz == 0 || self.sample_rate_hz > 768_000 {
            return Err(BypassSpecError::InvalidSampleRate {
                rate_hz: self.sample_rate_hz,
            });
        }
        if self.channels == 0 || self.channels > DEFAULT_MAX_CHANNELS {
            return Err(BypassSpecError::InvalidChannelCount {
                channels: self.channels,
                max_channels: DEFAULT_MAX_CHANNELS,
            });
        }
        let min_frames = if matches!(self.mode, BypassMode::HardBypass) {
            0
        } else {
            DEFAULT_MIN_CROSSFADE_FRAMES
        };
        if self.crossfade_frames < min_frames
            || self.crossfade_frames > DEFAULT_MAX_CROSSFADE_FRAMES
        {
            return Err(BypassSpecError::InvalidCrossfadeFrames {
                frames: self.crossfade_frames,
                min_frames,
                max_frames: DEFAULT_MAX_CROSSFADE_FRAMES,
            });
        }
        if self.node_latency_samples > DEFAULT_MAX_LATENCY_SAMPLES {
            return Err(BypassSpecError::InvalidLatency {
                latency_samples: self.node_latency_samples,
                max_latency_samples: DEFAULT_MAX_LATENCY_SAMPLES,
            });
        }
        if !self.tail_threshold_linear.is_finite()
            || self.tail_threshold_linear < 0.0
            || self.tail_threshold_linear > 1.0
        {
            return Err(BypassSpecError::InvalidTailThreshold {
                bits: self.tail_threshold_linear.to_bits(),
            });
        }
        if !self.click_delta_threshold.is_finite() || self.click_delta_threshold <= 0.0 {
            return Err(BypassSpecError::InvalidClickThreshold {
                bits: self.click_delta_threshold.to_bits(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClickMetrics {
    pub total_frames_processed: u64,
    pub max_adjacent_delta: f64,
    pub click_warning_count: u64,
    pub sanitized_sample_count: u64,
    pub dc_offset_estimate: f64,
    pub peak_abs_output: f64,
}

impl ClickMetrics {
    pub fn zeroed() -> Self {
        Self {
            total_frames_processed: 0,
            max_adjacent_delta: 0.0,
            click_warning_count: 0,
            sanitized_sample_count: 0,
            dc_offset_estimate: 0.0,
            peak_abs_output: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DryDelayLine {
    channels: usize,
    delay_samples: usize,
    capacity: usize,
    write_pos: usize,
    buffer: Vec<f64>,
}

impl DryDelayLine {
    pub fn new(channels: usize, delay_samples: usize) -> Result<Self, BypassSpecError> {
        if channels == 0 || channels > DEFAULT_MAX_CHANNELS {
            return Err(BypassSpecError::InvalidChannelCount {
                channels,
                max_channels: DEFAULT_MAX_CHANNELS,
            });
        }
        if delay_samples > DEFAULT_MAX_LATENCY_SAMPLES {
            return Err(BypassSpecError::InvalidLatency {
                latency_samples: delay_samples,
                max_latency_samples: DEFAULT_MAX_LATENCY_SAMPLES,
            });
        }
        let capacity = delay_samples.saturating_add(1);
        let total = capacity.saturating_mul(channels);
        Ok(Self {
            channels,
            delay_samples,
            capacity,
            write_pos: 0,
            buffer: vec![0.0; total],
        })
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    pub fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn clear(&mut self) {
        for slot in &mut self.buffer {
            *slot = 0.0;
        }
        self.write_pos = 0;
    }

    pub fn set_delay(&mut self, new_delay_samples: usize) -> Result<(), BypassSpecError> {
        if new_delay_samples >= self.capacity {
            return Err(BypassSpecError::InvalidDelayLineCapacity {
                required: new_delay_samples.saturating_add(1),
                capacity: self.capacity,
            });
        }
        self.delay_samples = new_delay_samples;
        Ok(())
    }

    pub fn push_and_read_frame(
        &mut self,
        input_frame: &[f64],
        output_frame: &mut [f64],
    ) -> Result<(), BypassSpecError> {
        if input_frame.len() != self.channels {
            return Err(BypassSpecError::BufferLengthMismatch {
                expected: self.channels,
                actual: input_frame.len(),
                role: "干路输入帧",
            });
        }
        if output_frame.len() != self.channels {
            return Err(BypassSpecError::BufferLengthMismatch {
                expected: self.channels,
                actual: output_frame.len(),
                role: "干路输出帧",
            });
        }
        if self.delay_samples == 0 {
            output_frame.copy_from_slice(input_frame);
            return Ok(());
        }
        let read_pos = (self.write_pos + self.capacity - self.delay_samples) % self.capacity;
        for ch in 0..self.channels {
            let write_idx = ch * self.capacity + self.write_pos;
            let read_idx = ch * self.capacity + read_pos;
            self.buffer[write_idx] = input_frame[ch];
            output_frame[ch] = self.buffer[read_idx];
        }
        self.write_pos = (self.write_pos + 1) % self.capacity;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct NodeBypassController {
    node_id: u64,
    config: BypassConfig,
    state: NodeBypassState,
    progress_t: f64,
    dry_delay: DryDelayLine,
    dry_scratch: Vec<f64>,
    prev_output: Vec<f64>,
    has_prev_output: bool,
    metrics: ClickMetrics,
    tail_silent_frames: usize,
    events: Vec<BypassTransitionEvent>,
    dc_alpha: f64,
}

impl NodeBypassController {
    pub fn new(node_id: u64, config: BypassConfig) -> Result<Self, BypassSpecError> {
        config.validate()?;
        let dry_delay = DryDelayLine::new(config.channels, config.node_latency_samples)?;
        let dry_scratch = vec![0.0; config.channels];
        let prev_output = vec![0.0; config.channels];
        let dc_alpha = 1.0 / (f64::from(config.sample_rate_hz) * 0.05).max(1.0);
        Ok(Self {
            node_id,
            config,
            state: NodeBypassState::Active,
            progress_t: 0.0,
            dry_delay,
            dry_scratch,
            prev_output,
            has_prev_output: false,
            metrics: ClickMetrics::zeroed(),
            tail_silent_frames: 0,
            events: Vec::new(),
            dc_alpha,
        })
    }

    pub fn node_id(&self) -> u64 {
        self.node_id
    }

    pub fn config(&self) -> &BypassConfig {
        &self.config
    }

    pub fn state(&self) -> NodeBypassState {
        self.state
    }

    pub fn progress_t(&self) -> f64 {
        self.progress_t
    }

    pub fn metrics(&self) -> &ClickMetrics {
        &self.metrics
    }

    pub fn events(&self) -> &[BypassTransitionEvent] {
        &self.events
    }

    pub fn should_auto_suspend(&self) -> bool {
        matches!(self.state, NodeBypassState::Bypassed)
    }

    pub fn current_gains(&self) -> GainPair {
        match self.config.mode {
            BypassMode::MuteWetOnly => {
                let evaluated = self.config.curve.evaluate(self.progress_t);
                GainPair {
                    wet_gain: evaluated.wet_gain,
                    dry_gain: 0.0,
                }
            }
            BypassMode::HardBypass => {
                if self.progress_t >= 0.5 {
                    GainPair {
                        wet_gain: 0.0,
                        dry_gain: 1.0,
                    }
                } else {
                    GainPair {
                        wet_gain: 1.0,
                        dry_gain: 0.0,
                    }
                }
            }
            BypassMode::CrossfadeZeroLatency | BypassMode::SmartTailBypass => {
                self.config.curve.evaluate(self.progress_t)
            }
        }
    }

    pub fn reset(&mut self) {
        self.state = NodeBypassState::Active;
        self.progress_t = 0.0;
        self.dry_delay.clear();
        for v in &mut self.prev_output {
            *v = 0.0;
        }
        self.has_prev_output = false;
        self.metrics = ClickMetrics::zeroed();
        self.tail_silent_frames = 0;
        self.events.clear();
    }

    pub fn request_bypass(&mut self, target_bypassed: bool, at_frame: u64) {
        let from_code = self.state.status_code();
        let total = self.config.crossfade_frames;
        if matches!(self.config.mode, BypassMode::HardBypass) || total == 0 {
            if target_bypassed {
                self.progress_t = 1.0;
                self.state = NodeBypassState::Bypassed;
                self.events.push(BypassTransitionEvent {
                    node_id: self.node_id,
                    from_state_code: from_code,
                    to_state_code: self.state.status_code(),
                    at_frame,
                    crossfade_frames: 0,
                    reason: String::from("硬旁通立即生效"),
                });
            } else {
                self.progress_t = 0.0;
                self.state = NodeBypassState::Active;
                self.events.push(BypassTransitionEvent {
                    node_id: self.node_id,
                    from_state_code: from_code,
                    to_state_code: self.state.status_code(),
                    at_frame,
                    crossfade_frames: 0,
                    reason: String::from("硬旁通立即恢复"),
                });
            }
            return;
        }
        if target_bypassed {
            match self.state {
                NodeBypassState::Bypassed
                | NodeBypassState::Bypassing { .. }
                | NodeBypassState::TailDraining { .. } => {}
                NodeBypassState::Active | NodeBypassState::Enabling { .. } => {
                    let elapsed = ((self.progress_t * total as f64).round() as usize).min(total);
                    let reason = if matches!(self.state, NodeBypassState::Enabling { .. }) {
                        String::from("淡入中途反向切换为旁通")
                    } else {
                        String::from("发起零延迟交叉淡化旁通")
                    };
                    self.state = NodeBypassState::Bypassing {
                        elapsed_frames: elapsed,
                        total_frames: total,
                    };
                    self.tail_silent_frames = 0;
                    self.events.push(BypassTransitionEvent {
                        node_id: self.node_id,
                        from_state_code: from_code,
                        to_state_code: self.state.status_code(),
                        at_frame,
                        crossfade_frames: total,
                        reason,
                    });
                }
            }
        } else {
            match self.state {
                NodeBypassState::Active | NodeBypassState::Enabling { .. } => {}
                NodeBypassState::Bypassed
                | NodeBypassState::Bypassing { .. }
                | NodeBypassState::TailDraining { .. } => {
                    let remaining =
                        (((1.0 - self.progress_t) * total as f64).round() as usize).min(total);
                    let reason = if matches!(self.state, NodeBypassState::Bypassing { .. }) {
                        String::from("淡出中途反向恢复处理")
                    } else {
                        String::from("发起零延迟交叉淡化恢复")
                    };
                    self.state = NodeBypassState::Enabling {
                        elapsed_frames: remaining,
                        total_frames: total,
                    };
                    self.tail_silent_frames = 0;
                    self.events.push(BypassTransitionEvent {
                        node_id: self.node_id,
                        from_state_code: from_code,
                        to_state_code: self.state.status_code(),
                        at_frame,
                        crossfade_frames: total,
                        reason,
                    });
                }
            }
        }
    }

    pub fn process_frame(
        &mut self,
        dry_in: &[f64],
        wet_in: &[f64],
        out: &mut [f64],
    ) -> Result<(), BypassSpecError> {
        let ch_count = self.config.channels;
        if dry_in.len() != ch_count {
            return Err(BypassSpecError::BufferLengthMismatch {
                expected: ch_count,
                actual: dry_in.len(),
                role: "干路输入帧",
            });
        }
        if wet_in.len() != ch_count {
            return Err(BypassSpecError::BufferLengthMismatch {
                expected: ch_count,
                actual: wet_in.len(),
                role: "湿路输入帧",
            });
        }
        if out.len() != ch_count {
            return Err(BypassSpecError::BufferLengthMismatch {
                expected: ch_count,
                actual: out.len(),
                role: "输出帧",
            });
        }

        let frame_idx = self.metrics.total_frames_processed as usize;
        let mut sanitized_dry = Vec::with_capacity(ch_count);
        let mut wet_peak = 0.0_f64;
        for ch in 0..ch_count {
            let d = self.clean_sample(dry_in[ch], ch, frame_idx, "干路输入")?;
            let w = self.clean_sample(wet_in[ch], ch, frame_idx, "湿路输入")?;
            sanitized_dry.push(d);
            let abs_w = w.abs();
            if abs_w > wet_peak {
                wet_peak = abs_w;
            }
        }

        self.dry_delay
            .push_and_read_frame(&sanitized_dry, &mut self.dry_scratch)?;
        let gains = self.current_gains();

        for ch in 0..ch_count {
            let w = self.clean_sample(wet_in[ch], ch, frame_idx, "湿路输入")?;
            let d = self.dry_scratch[ch];
            let mixed = self.clean_sample(
                w * gains.wet_gain + d * gains.dry_gain,
                ch,
                frame_idx,
                "混合输出",
            )?;
            out[ch] = mixed;

            let abs_m = mixed.abs();
            if abs_m > self.metrics.peak_abs_output {
                self.metrics.peak_abs_output = abs_m;
            }
            self.metrics.dc_offset_estimate =
                self.metrics.dc_offset_estimate * (1.0 - self.dc_alpha) + mixed * self.dc_alpha;
            if self.has_prev_output {
                let delta = (mixed - self.prev_output[ch]).abs();
                if delta > self.metrics.max_adjacent_delta {
                    self.metrics.max_adjacent_delta = delta;
                }
                if delta > self.config.click_delta_threshold {
                    self.metrics.click_warning_count =
                        self.metrics.click_warning_count.saturating_add(1);
                }
            }
            self.prev_output[ch] = mixed;
        }
        self.has_prev_output = true;
        self.metrics.total_frames_processed = self.metrics.total_frames_processed.saturating_add(1);
        self.advance_state(wet_peak);
        Ok(())
    }

    pub fn process_interleaved_block(
        &mut self,
        dry_interleaved: &[f64],
        wet_interleaved: &[f64],
        out_interleaved: &mut [f64],
    ) -> Result<usize, BypassSpecError> {
        let ch = self.config.channels;
        if dry_interleaved.len() % ch != 0 {
            return Err(BypassSpecError::BufferLengthMismatch {
                expected: (dry_interleaved.len() / ch) * ch,
                actual: dry_interleaved.len(),
                role: "交错干路输入块",
            });
        }
        let frames = dry_interleaved.len() / ch;
        let expected_len = frames * ch;
        if wet_interleaved.len() != expected_len {
            return Err(BypassSpecError::BufferLengthMismatch {
                expected: expected_len,
                actual: wet_interleaved.len(),
                role: "交错湿路输入块",
            });
        }
        if out_interleaved.len() != expected_len {
            return Err(BypassSpecError::BufferLengthMismatch {
                expected: expected_len,
                actual: out_interleaved.len(),
                role: "交错输出块",
            });
        }
        for i in 0..frames {
            let start = i * ch;
            let end = start + ch;
            self.process_frame(
                &dry_interleaved[start..end],
                &wet_interleaved[start..end],
                &mut out_interleaved[start..end],
            )?;
        }
        Ok(frames)
    }

    fn clean_sample(
        &mut self,
        value: f64,
        channel: usize,
        frame_index: usize,
        role: &'static str,
    ) -> Result<f64, BypassSpecError> {
        if value.is_finite() {
            Ok(value)
        } else {
            match self.config.non_finite_policy {
                NonFinitePolicy::RejectWithError => Err(BypassSpecError::NonFiniteSample {
                    channel,
                    frame_index,
                    role,
                }),
                NonFinitePolicy::SanitizeToZero => {
                    self.metrics.sanitized_sample_count =
                        self.metrics.sanitized_sample_count.saturating_add(1);
                    Ok(0.0)
                }
            }
        }
    }

    fn advance_state(&mut self, wet_peak: f64) {
        let frame_now = self.metrics.total_frames_processed;
        match self.state {
            NodeBypassState::Active | NodeBypassState::Bypassed => {}
            NodeBypassState::Bypassing {
                elapsed_frames,
                total_frames,
            } => {
                let next = elapsed_frames.saturating_add(1);
                if next >= total_frames {
                    self.progress_t = 1.0;
                    if matches!(self.config.mode, BypassMode::SmartTailBypass)
                        && self.config.max_tail_frames > 0
                        && wet_peak > self.config.tail_threshold_linear
                    {
                        let from_code = self.state.status_code();
                        self.state = NodeBypassState::TailDraining {
                            elapsed_frames: 0,
                            max_tail_frames: self.config.max_tail_frames,
                        };
                        self.events.push(BypassTransitionEvent {
                            node_id: self.node_id,
                            from_state_code: from_code,
                            to_state_code: self.state.status_code(),
                            at_frame: frame_now,
                            crossfade_frames: 0,
                            reason: String::from("进入尾音衰减等待"),
                        });
                    } else {
                        let from_code = self.state.status_code();
                        self.state = NodeBypassState::Bypassed;
                        self.events.push(BypassTransitionEvent {
                            node_id: self.node_id,
                            from_state_code: from_code,
                            to_state_code: self.state.status_code(),
                            at_frame: frame_now,
                            crossfade_frames: 0,
                            reason: String::from("交叉淡化旁通完成"),
                        });
                    }
                } else {
                    self.progress_t = next as f64 / total_frames as f64;
                    self.state = NodeBypassState::Bypassing {
                        elapsed_frames: next,
                        total_frames,
                    };
                }
            }
            NodeBypassState::TailDraining {
                elapsed_frames,
                max_tail_frames,
            } => {
                let next = elapsed_frames.saturating_add(1);
                if wet_peak <= self.config.tail_threshold_linear {
                    self.tail_silent_frames = self.tail_silent_frames.saturating_add(1);
                } else {
                    self.tail_silent_frames = 0;
                }
                if self.tail_silent_frames >= DEFAULT_MIN_CROSSFADE_FRAMES
                    || next >= max_tail_frames
                {
                    let from_code = self.state.status_code();
                    self.state = NodeBypassState::Bypassed;
                    self.events.push(BypassTransitionEvent {
                        node_id: self.node_id,
                        from_state_code: from_code,
                        to_state_code: self.state.status_code(),
                        at_frame: frame_now,
                        crossfade_frames: 0,
                        reason: String::from("尾音衰减结束进入完全旁通"),
                    });
                } else {
                    self.state = NodeBypassState::TailDraining {
                        elapsed_frames: next,
                        max_tail_frames,
                    };
                }
            }
            NodeBypassState::Enabling {
                elapsed_frames,
                total_frames,
            } => {
                let next = elapsed_frames.saturating_add(1);
                if next >= total_frames {
                    self.progress_t = 0.0;
                    let from_code = self.state.status_code();
                    self.state = NodeBypassState::Active;
                    self.events.push(BypassTransitionEvent {
                        node_id: self.node_id,
                        from_state_code: from_code,
                        to_state_code: self.state.status_code(),
                        at_frame: frame_now,
                        crossfade_frames: 0,
                        reason: String::from("交叉淡化恢复处理完成"),
                    });
                } else {
                    self.progress_t = 1.0 - (next as f64 / total_frames as f64);
                    self.state = NodeBypassState::Enabling {
                        elapsed_frames: next,
                        total_frames,
                    };
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphNodeSpec {
    pub node_id: u64,
    pub label: String,
    pub config: BypassConfig,
    pub upstream_ids: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphLatencyAudit {
    pub topological_order: Vec<u64>,
    pub node_cumulative_latency: BTreeMap<u64, usize>,
    pub total_graph_latency: usize,
    pub zero_latency_shift_verified: bool,
    pub parallel_branch_compensation: BTreeMap<u64, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchBypassEntry {
    pub node_id: u64,
    pub target_bypassed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchBypassPlanItem {
    pub node_id: u64,
    pub target_bypassed: bool,
    pub planned_crossfade_frames: usize,
    pub estimated_finish_frame: u64,
}

#[derive(Debug, Clone)]
pub struct GraphBypassCoordinator {
    entries: BTreeMap<u64, GraphNodeSpec>,
    controllers: BTreeMap<u64, NodeBypassController>,
    max_nodes: usize,
}

impl GraphBypassCoordinator {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
            controllers: BTreeMap::new(),
            max_nodes: DEFAULT_MAX_GRAPH_NODES,
        }
    }

    pub fn node_count(&self) -> usize {
        self.entries.len()
    }

    pub fn register_node(&mut self, spec: GraphNodeSpec) -> Result<(), BypassSpecError> {
        if self.entries.len() >= self.max_nodes {
            return Err(BypassSpecError::GraphCapacityExceeded {
                max_nodes: self.max_nodes,
            });
        }
        if self.entries.contains_key(&spec.node_id) {
            return Err(BypassSpecError::DuplicateNodeId {
                node_id: spec.node_id,
            });
        }
        if spec.upstream_ids.contains(&spec.node_id) {
            return Err(BypassSpecError::SelfEdgeForbidden {
                node_id: spec.node_id,
            });
        }
        for &up in &spec.upstream_ids {
            if !self.entries.contains_key(&up) {
                return Err(BypassSpecError::NodeNotFound { node_id: up });
            }
        }
        let controller = NodeBypassController::new(spec.node_id, spec.config.clone())?;
        let id = spec.node_id;
        self.entries.insert(id, spec);
        self.controllers.insert(id, controller);
        Ok(())
    }

    pub fn controller(&self, node_id: u64) -> Option<&NodeBypassController> {
        self.controllers.get(&node_id)
    }

    pub fn controller_mut(&mut self, node_id: u64) -> Option<&mut NodeBypassController> {
        self.controllers.get_mut(&node_id)
    }

    pub fn topological_order(&self) -> Result<Vec<u64>, BypassSpecError> {
        let mut indegree: BTreeMap<u64, usize> = BTreeMap::new();
        let mut downstream: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for (&id, spec) in &self.entries {
            indegree.insert(id, spec.upstream_ids.len());
            for &up in &spec.upstream_ids {
                downstream.entry(up).or_default().push(id);
            }
        }
        let mut ready: BTreeSet<u64> = indegree
            .iter()
            .filter_map(|(&id, &deg)| if deg == 0 { Some(id) } else { None })
            .collect();
        let mut order = Vec::with_capacity(self.entries.len());
        while let Some(current) = ready.pop_first() {
            order.push(current);
            if let Some(children) = downstream.get(&current) {
                for &child in children {
                    if let Some(deg) = indegree.get_mut(&child) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.insert(child);
                        }
                    }
                }
            }
        }
        if order.len() != self.entries.len() {
            let stuck = match indegree
                .iter()
                .find_map(|(&id, &deg)| if deg > 0 { Some(id) } else { None })
            {
                Some(id) => id,
                None => 0,
            };
            return Err(BypassSpecError::CycleDetected { node_id: stuck });
        }
        Ok(order)
    }

    pub fn audit_graph_latency(&self) -> Result<GraphLatencyAudit, BypassSpecError> {
        let order = self.topological_order()?;
        let mut cumulative: BTreeMap<u64, usize> = BTreeMap::new();
        let mut branch_comp: BTreeMap<u64, usize> = BTreeMap::new();
        let mut total_max = 0_usize;

        for &id in &order {
            let Some(spec) = self.entries.get(&id) else {
                continue;
            };
            let mut max_up = 0_usize;
            for &up in &spec.upstream_ids {
                let up_lat = match cumulative.get(&up) {
                    Some(&v) => v,
                    None => 0,
                };
                if up_lat > max_up {
                    max_up = up_lat;
                }
            }
            for &up in &spec.upstream_ids {
                let up_lat = match cumulative.get(&up) {
                    Some(&v) => v,
                    None => 0,
                };
                let deficit = max_up.saturating_sub(up_lat);
                if deficit > 0 {
                    branch_comp.insert(up, deficit);
                }
            }
            let my_lat = max_up.saturating_add(spec.config.node_latency_samples);
            cumulative.insert(id, my_lat);
            if my_lat > total_max {
                total_max = my_lat;
            }
        }

        let zero_latency_shift_verified =
            self.controllers
                .iter()
                .all(|(&id, ctrl)| match self.entries.get(&id) {
                    Some(s) => s.config.node_latency_samples == ctrl.dry_delay.delay_samples(),
                    None => false,
                });

        Ok(GraphLatencyAudit {
            topological_order: order,
            node_cumulative_latency: cumulative,
            total_graph_latency: total_max,
            zero_latency_shift_verified,
            parallel_branch_compensation: branch_comp,
        })
    }

    pub fn apply_batch_bypass(
        &mut self,
        batch: &[BatchBypassEntry],
        at_frame: u64,
    ) -> Result<Vec<BatchBypassPlanItem>, BypassSpecError> {
        let mut seen = BTreeSet::new();
        for item in batch {
            if !self.controllers.contains_key(&item.node_id) {
                return Err(BypassSpecError::BatchValidationFailed {
                    failed_node_id: item.node_id,
                    detail: String::from("目标节点未在音频图中注册"),
                });
            }
            if !seen.insert(item.node_id) {
                return Err(BypassSpecError::BatchValidationFailed {
                    failed_node_id: item.node_id,
                    detail: String::from("同一批次内出现重复节点指令"),
                });
            }
        }
        let mut plans = Vec::with_capacity(batch.len());
        for item in batch {
            if let Some(ctrl) = self.controllers.get_mut(&item.node_id) {
                ctrl.request_bypass(item.target_bypassed, at_frame);
                let frames = if matches!(ctrl.config.mode, BypassMode::HardBypass) {
                    0
                } else {
                    ctrl.config.crossfade_frames
                };
                plans.push(BatchBypassPlanItem {
                    node_id: item.node_id,
                    target_bypassed: item.target_bypassed,
                    planned_crossfade_frames: frames,
                    estimated_finish_frame: at_frame.saturating_add(frames as u64),
                });
            }
        }
        Ok(plans)
    }

    pub fn toggle_ab_group(
        &mut self,
        group_a: &BTreeSet<u64>,
        group_b: &BTreeSet<u64>,
        select_b: bool,
        at_frame: u64,
    ) -> Result<Vec<BatchBypassPlanItem>, BypassSpecError> {
        if group_a.is_empty() || group_b.is_empty() {
            return Err(BypassSpecError::EmptyAbGroup);
        }
        for &id in group_a {
            if group_b.contains(&id) {
                return Err(BypassSpecError::InvalidAbOverlap { node_id: id });
            }
        }
        let mut batch = Vec::with_capacity(group_a.len() + group_b.len());
        for &id in group_a {
            batch.push(BatchBypassEntry {
                node_id: id,
                target_bypassed: select_b,
            });
        }
        for &id in group_b {
            batch.push(BatchBypassEntry {
                node_id: id,
                target_bypassed: !select_b,
            });
        }
        self.apply_batch_bypass(&batch, at_frame)
    }

    pub fn state_fingerprint(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_u64(hash, self.entries.len() as u64);
        for (&id, ctrl) in &self.controllers {
            hash = fnv1a_u64(hash, id);
            hash = fnv1a_u64(hash, u64::from(ctrl.state.status_code()));
            hash = fnv1a_u64(hash, ctrl.progress_t.to_bits());
            hash = fnv1a_u64(hash, ctrl.config.node_latency_samples as u64);
            hash = fnv1a_u64(hash, ctrl.config.crossfade_frames as u64);
            hash = fnv1a_u64(hash, u64::from(ctrl.config.curve.as_code()));
            hash = fnv1a_u64(hash, u64::from(ctrl.config.mode.as_code()));
        }
        hash
    }
}

impl Default for GraphBypassCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

fn clamp_progress(v: f64) -> f64 {
    if !v.is_finite() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

fn sanitize_gain(v: f64) -> f64 {
    if !v.is_finite() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
