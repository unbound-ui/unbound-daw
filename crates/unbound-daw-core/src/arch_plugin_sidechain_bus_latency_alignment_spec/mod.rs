use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_DELAY_COMPENSATION_SAMPLES: usize = 192_000;
const MAX_RAMP_SAMPLES: usize = 16_384;
const MIN_RAMP_SAMPLES: usize = 16;
const DEFAULT_RAMP_SAMPLES: usize = 128;
const MAX_PLUGINS_PER_CHAIN: usize = 64;
const MAX_BUSES_PER_GRAPH: usize = 256;
const MAX_SIDECHAIN_ROUTES: usize = 512;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginSlotId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SidechainBusId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RouteId(pub u64);

impl fmt::Display for TrackId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "轨道#{}", self.0)
    }
}

impl fmt::Display for PluginSlotId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "插件槽#{}", self.0)
    }
}

impl fmt::Display for SidechainBusId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "侧链总线#{}", self.0)
    }
}

impl fmt::Display for RouteId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "路由#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SidechainTapPoint {
    PreFx,
    PreFader,
    PostFader,
    PostPan,
}

impl SidechainTapPoint {
    pub fn includes_pre_fader_plugins(self) -> bool {
        matches!(self, Self::PreFader | Self::PostFader | Self::PostPan)
    }

    pub fn includes_post_fader_plugins(self) -> bool {
        matches!(self, Self::PostFader | Self::PostPan)
    }

    pub fn applies_fader_gain(self) -> bool {
        matches!(self, Self::PostFader | Self::PostPan)
    }

    pub fn applies_pan(self) -> bool {
        matches!(self, Self::PostPan)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreFaderMutePolicy {
    FollowSourceMute,
    IgnoreSourceMute,
    ForceSilentWhenMuted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurveKind {
    Linear,
    RaisedCosine,
    EqualPower,
}

impl FadeCurveKind {
    pub fn gain_at(self, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::RaisedCosine => 0.5 - 0.5 * (core::f64::consts::PI * t).cos(),
            Self::EqualPower => (0.5 * core::f64::consts::PI * t).sin(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompensationTarget {
    AlignedZeroDiff,
    DelayMainChain,
    DelaySidechainFeed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackState {
    Active,
    FadingOutToMute,
    SilentMuted,
    FadingOutToDeleted,
    SilentDeleted,
    FadingIn,
}

impl FallbackState {
    pub fn is_silent(self) -> bool {
        matches!(self, Self::SilentMuted | Self::SilentDeleted)
    }

    pub fn is_fading(self) -> bool {
        matches!(
            self,
            Self::FadingOutToMute | Self::FadingOutToDeleted | Self::FadingIn
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackLifecycle {
    Active,
    Muted,
    Deleted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatencyStage {
    PreFader,
    PostFader,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidechainError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBlockSize {
        block_size: usize,
    },
    InvalidRampSamples {
        ramp_samples: usize,
    },
    InvalidGain {
        reason: &'static str,
    },
    InvalidPan {
        reason: &'static str,
    },
    TrackAlreadyExists {
        track_id: TrackId,
    },
    TrackNotFound {
        track_id: TrackId,
    },
    TrackDeleted {
        track_id: TrackId,
    },
    PluginAlreadyExists {
        track_id: TrackId,
        slot_id: PluginSlotId,
    },
    PluginNotFound {
        track_id: TrackId,
        slot_id: PluginSlotId,
    },
    PluginLimitExceeded {
        track_id: TrackId,
        limit: usize,
    },
    BusAlreadyExists {
        bus_id: SidechainBusId,
    },
    BusNotFound {
        bus_id: SidechainBusId,
    },
    BusLimitExceeded {
        limit: usize,
    },
    RouteAlreadyExists {
        route_id: RouteId,
    },
    RouteNotFound {
        route_id: RouteId,
    },
    RouteLimitExceeded {
        limit: usize,
    },
    SelfSidechainForbidden {
        track_id: TrackId,
    },
    CircularSidechainDetected {
        cycle: Vec<TrackId>,
    },
    AudioLoopDetected {
        cycle: Vec<TrackId>,
    },
    LatencyOverflow {
        context: &'static str,
    },
    DelayCompensationExceeded {
        required_samples: usize,
        limit_samples: usize,
    },
    NonFiniteSampleDetected {
        channel_index: usize,
        sample_index: usize,
    },
    BufferLengthMismatch {
        expected: usize,
        actual: usize,
    },
    EmptyStereoRequired,
    BusTrackMismatch {
        bus_id: SidechainBusId,
        expected: TrackId,
        actual: TrackId,
    },
}

impl fmt::Display for SidechainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率非法：{} Hz（必须在 8000 至 384000 之间）",
                    sample_rate_hz
                )
            }
            Self::InvalidBlockSize { block_size } => {
                write!(
                    f,
                    "音频块大小非法：{}（必须在 1 至 16384 之间）",
                    block_size
                )
            }
            Self::InvalidRampSamples { ramp_samples } => {
                write!(
                    f,
                    "渐变采样数非法：{}（必须在 {} 至 {} 之间）",
                    ramp_samples, MIN_RAMP_SAMPLES, MAX_RAMP_SAMPLES
                )
            }
            Self::InvalidGain { reason } => write!(f, "增益参数非法：{}", reason),
            Self::InvalidPan { reason } => write!(f, "声像参数非法：{}", reason),
            Self::TrackAlreadyExists { track_id } => write!(f, "源轨道已存在：{}", track_id),
            Self::TrackNotFound { track_id } => write!(f, "未找到指定轨道：{}", track_id),
            Self::TrackDeleted { track_id } => write!(f, "目标轨道已被删除：{}", track_id),
            Self::PluginAlreadyExists { track_id, slot_id } => {
                write!(f, "轨道 {} 上插件槽 {} 已存在", track_id, slot_id)
            }
            Self::PluginNotFound { track_id, slot_id } => {
                write!(f, "轨道 {} 上未找到插件槽 {}", track_id, slot_id)
            }
            Self::PluginLimitExceeded { track_id, limit } => {
                write!(f, "轨道 {} 插件数量超过上限 {}", track_id, limit)
            }
            Self::BusAlreadyExists { bus_id } => write!(f, "侧链总线已存在：{}", bus_id),
            Self::BusNotFound { bus_id } => write!(f, "未找到侧链总线：{}", bus_id),
            Self::BusLimitExceeded { limit } => write!(f, "侧链总线数量超过上限 {}", limit),
            Self::RouteAlreadyExists { route_id } => write!(f, "侧链路由已存在：{}", route_id),
            Self::RouteNotFound { route_id } => write!(f, "未找到侧链路由：{}", route_id),
            Self::RouteLimitExceeded { limit } => write!(f, "侧链路由数量超过上限 {}", limit),
            Self::SelfSidechainForbidden { track_id } => {
                write!(f, "禁止自反馈侧链连接：{} 不能作为自身的侧链输入", track_id)
            }
            Self::CircularSidechainDetected { cycle } => {
                write!(f, "检测到环形侧链依赖环路，已拦截连接：")?;
                for (index, tid) in cycle.iter().enumerate() {
                    if index > 0 {
                        write!(f, " -> ")?;
                    }
                    write!(f, "{}", tid)?;
                }
                Ok(())
            }
            Self::AudioLoopDetected { cycle } => {
                write!(f, "检测到音频路由反馈环路，已拦截连接：")?;
                for (index, tid) in cycle.iter().enumerate() {
                    if index > 0 {
                        write!(f, " -> ")?;
                    }
                    write!(f, "{}", tid)?;
                }
                Ok(())
            }
            Self::LatencyOverflow { context } => {
                write!(f, "路径累计延迟计算溢出：{}", context)
            }
            Self::DelayCompensationExceeded {
                required_samples,
                limit_samples,
            } => write!(
                f,
                "所需延迟补偿采样数 {} 超过安全上限 {}",
                required_samples, limit_samples
            ),
            Self::NonFiniteSampleDetected {
                channel_index,
                sample_index,
            } => write!(
                f,
                "严格模式下检测到非有限采样值：声道 {}，位置 {}",
                channel_index, sample_index
            ),
            Self::BufferLengthMismatch { expected, actual } => {
                write!(f, "缓冲区长度不匹配：期望 {}，实际 {}", expected, actual)
            }
            Self::EmptyStereoRequired => {
                write!(f, "立体声声像取点至少需要提供两个声道缓冲区")
            }
            Self::BusTrackMismatch {
                bus_id,
                expected,
                actual,
            } => write!(
                f,
                "侧链总线 {} 归属轨道不匹配：期望 {}，实际 {}",
                bus_id, expected, actual
            ),
        }
    }
}

impl Error for SidechainError {}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginNodeSpec {
    pub slot_id: PluginSlotId,
    pub order_index: usize,
    pub stage: LatencyStage,
    pub latency_samples: u64,
    pub bypassed: bool,
}

impl PluginNodeSpec {
    pub fn effective_latency(&self) -> u64 {
        if self.bypassed {
            0
        } else {
            self.latency_samples
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackNodeSpec {
    pub track_id: TrackId,
    pub label: String,
    pub base_input_latency_samples: u64,
    pub fader_gain_linear: f64,
    pub pan: f64,
    pub lifecycle: TrackLifecycle,
    pub plugins: BTreeMap<PluginSlotId, PluginNodeSpec>,
    pub upstream_audio_sources: BTreeSet<TrackId>,
}

impl TrackNodeSpec {
    pub fn new(track_id: TrackId, label: impl Into<String>) -> Self {
        Self {
            track_id,
            label: label.into(),
            base_input_latency_samples: 0,
            fader_gain_linear: 1.0,
            pan: 0.0,
            lifecycle: TrackLifecycle::Active,
            plugins: BTreeMap::new(),
            upstream_audio_sources: BTreeSet::new(),
        }
    }

    pub fn pre_fader_plugin_latency(&self) -> Result<u64, SidechainError> {
        let mut total = 0u64;
        for plugin in self.plugins.values() {
            if plugin.stage == LatencyStage::PreFader {
                total = total.checked_add(plugin.effective_latency()).ok_or(
                    SidechainError::LatencyOverflow {
                        context: "推子前插件延迟累加",
                    },
                )?;
            }
        }
        Ok(total)
    }

    pub fn post_fader_plugin_latency(&self) -> Result<u64, SidechainError> {
        let mut total = 0u64;
        for plugin in self.plugins.values() {
            if plugin.stage == LatencyStage::PostFader {
                total = total.checked_add(plugin.effective_latency()).ok_or(
                    SidechainError::LatencyOverflow {
                        context: "推子后插件延迟累加",
                    },
                )?;
            }
        }
        Ok(total)
    }

    pub fn latency_up_to_plugin(&self, target_slot: PluginSlotId) -> Result<u64, SidechainError> {
        let target = self
            .plugins
            .get(&target_slot)
            .ok_or(SidechainError::PluginNotFound {
                track_id: self.track_id,
                slot_id: target_slot,
            })?;
        let mut ordered: Vec<&PluginNodeSpec> = self.plugins.values().collect();
        ordered.sort_by_key(|item| (item.stage as u8, item.order_index, item.slot_id));
        let mut total = 0u64;
        for plugin in ordered {
            if plugin.slot_id == target.slot_id {
                break;
            }
            total = total.checked_add(plugin.effective_latency()).ok_or(
                SidechainError::LatencyOverflow {
                    context: "目标插件前级主链延迟累加",
                },
            )?;
        }
        Ok(total)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainBusConfig {
    pub bus_id: SidechainBusId,
    pub target_track: TrackId,
    pub target_plugin: PluginSlotId,
    pub sample_rate_hz: u32,
    pub max_compensation_samples: usize,
    pub ramp_samples: usize,
    pub fade_curve: FadeCurveKind,
    pub strict_non_finite: bool,
}

impl SidechainBusConfig {
    pub fn new(
        bus_id: SidechainBusId,
        target_track: TrackId,
        target_plugin: PluginSlotId,
        sample_rate_hz: u32,
    ) -> Result<Self, SidechainError> {
        if !(8_000..=384_000).contains(&sample_rate_hz) {
            return Err(SidechainError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            bus_id,
            target_track,
            target_plugin,
            sample_rate_hz,
            max_compensation_samples: MAX_DELAY_COMPENSATION_SAMPLES,
            ramp_samples: DEFAULT_RAMP_SAMPLES,
            fade_curve: FadeCurveKind::RaisedCosine,
            strict_non_finite: false,
        })
    }

    pub fn validate(&self) -> Result<(), SidechainError> {
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(SidechainError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.max_compensation_samples > MAX_DELAY_COMPENSATION_SAMPLES {
            return Err(SidechainError::DelayCompensationExceeded {
                required_samples: self.max_compensation_samples,
                limit_samples: MAX_DELAY_COMPENSATION_SAMPLES,
            });
        }
        if !(MIN_RAMP_SAMPLES..=MAX_RAMP_SAMPLES).contains(&self.ramp_samples) {
            return Err(SidechainError::InvalidRampSamples {
                ramp_samples: self.ramp_samples,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainRouteSpec {
    pub route_id: RouteId,
    pub source_track: TrackId,
    pub target_bus: SidechainBusId,
    pub tap_point: SidechainTapPoint,
    pub pre_fader_mute_policy: PreFaderMutePolicy,
    pub send_gain_linear: f64,
    pub enabled: bool,
}

impl SidechainRouteSpec {
    pub fn validate(&self) -> Result<(), SidechainError> {
        if !self.send_gain_linear.is_finite() || self.send_gain_linear < 0.0 {
            return Err(SidechainError::InvalidGain {
                reason: "侧链发送增益必须为非负有限值",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyAlignmentPlan {
    pub route_id: RouteId,
    pub bus_id: SidechainBusId,
    pub source_track: TrackId,
    pub target_track: TrackId,
    pub target_plugin: PluginSlotId,
    pub tap_point: SidechainTapPoint,
    pub main_path_latency_samples: u64,
    pub sidechain_path_latency_samples: u64,
    pub target_aligned_latency_samples: u64,
    pub compensation_target: CompensationTarget,
    pub compensation_delay_samples: usize,
    pub latency_delta_signed: i128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlignmentTransitionPlan {
    pub route_id: RouteId,
    pub previous_delay_samples: usize,
    pub next_delay_samples: usize,
    pub previous_target: CompensationTarget,
    pub next_target: CompensationTarget,
    pub crossfade_samples: usize,
    pub requires_crossfade: bool,
}

#[derive(Debug, Clone)]
pub struct SampleDelayLine {
    buffer: Vec<f64>,
    write_pos: usize,
    delay_samples: usize,
    max_delay_samples: usize,
}

impl SampleDelayLine {
    pub fn new(max_delay_samples: usize) -> Result<Self, SidechainError> {
        if max_delay_samples > MAX_DELAY_COMPENSATION_SAMPLES {
            return Err(SidechainError::DelayCompensationExceeded {
                required_samples: max_delay_samples,
                limit_samples: MAX_DELAY_COMPENSATION_SAMPLES,
            });
        }
        let capacity = max_delay_samples.saturating_add(1);
        Ok(Self {
            buffer: vec![0.0; capacity],
            write_pos: 0,
            delay_samples: 0,
            max_delay_samples,
        })
    }

    pub fn set_delay(&mut self, delay_samples: usize) -> Result<(), SidechainError> {
        if delay_samples > self.max_delay_samples {
            return Err(SidechainError::DelayCompensationExceeded {
                required_samples: delay_samples,
                limit_samples: self.max_delay_samples,
            });
        }
        self.delay_samples = delay_samples;
        Ok(())
    }

    pub fn current_delay(&self) -> usize {
        self.delay_samples
    }

    pub fn reset(&mut self) {
        for sample in &mut self.buffer {
            *sample = 0.0;
        }
        self.write_pos = 0;
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let len = self.buffer.len();
        if len == 0 {
            return 0.0;
        }
        self.buffer[self.write_pos] = input;
        let read_pos = (self.write_pos + len - self.delay_samples) % len;
        let output = self.buffer[read_pos];
        self.write_pos = (self.write_pos + 1) % len;
        output
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), SidechainError> {
        if input.len() != output.len() {
            return Err(SidechainError::BufferLengthMismatch {
                expected: input.len(),
                actual: output.len(),
            });
        }
        for (idx, sample) in input.iter().enumerate() {
            output[idx] = self.process_sample(*sample);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FallbackTelemetry {
    pub total_samples_processed: u64,
    pub total_muted_samples: u64,
    pub total_fade_transitions: u64,
    pub non_finite_sanitized_count: u64,
    pub denormal_flushed_count: u64,
    pub max_step_delta: f64,
    pub current_state: FallbackState,
    pub current_gain: f64,
}

#[derive(Debug, Clone)]
pub struct SilentFallbackGate {
    state: FallbackState,
    ramp_samples: usize,
    fade_curve: FadeCurveKind,
    ramp_cursor: usize,
    ramp_start_gain: f64,
    current_gain: f64,
    last_output_sample: f64,
    has_last_output: bool,
    strict_non_finite: bool,
    total_samples_processed: u64,
    total_muted_samples: u64,
    total_fade_transitions: u64,
    non_finite_sanitized_count: u64,
    denormal_flushed_count: u64,
    max_step_delta: f64,
}

impl SilentFallbackGate {
    pub fn new(
        ramp_samples: usize,
        fade_curve: FadeCurveKind,
        strict_non_finite: bool,
    ) -> Result<Self, SidechainError> {
        if !(MIN_RAMP_SAMPLES..=MAX_RAMP_SAMPLES).contains(&ramp_samples) {
            return Err(SidechainError::InvalidRampSamples { ramp_samples });
        }
        Ok(Self {
            state: FallbackState::Active,
            ramp_samples,
            fade_curve,
            ramp_cursor: 0,
            ramp_start_gain: 1.0,
            current_gain: 1.0,
            last_output_sample: 0.0,
            has_last_output: false,
            strict_non_finite,
            total_samples_processed: 0,
            total_muted_samples: 0,
            total_fade_transitions: 0,
            non_finite_sanitized_count: 0,
            denormal_flushed_count: 0,
            max_step_delta: 0.0,
        })
    }

    pub fn state(&self) -> FallbackState {
        self.state
    }

    pub fn current_gain(&self) -> f64 {
        self.current_gain
    }

    pub fn trigger_mute(&mut self) {
        if matches!(
            self.state,
            FallbackState::SilentMuted
                | FallbackState::FadingOutToMute
                | FallbackState::SilentDeleted
                | FallbackState::FadingOutToDeleted
        ) {
            return;
        }
        self.ramp_start_gain = self.current_gain;
        self.ramp_cursor = 0;
        self.state = FallbackState::FadingOutToMute;
        self.total_fade_transitions = self.total_fade_transitions.saturating_add(1);
    }

    pub fn trigger_source_deleted(&mut self) {
        if matches!(
            self.state,
            FallbackState::SilentDeleted | FallbackState::FadingOutToDeleted
        ) {
            return;
        }
        self.ramp_start_gain = self.current_gain;
        self.ramp_cursor = 0;
        self.state = FallbackState::FadingOutToDeleted;
        self.total_fade_transitions = self.total_fade_transitions.saturating_add(1);
    }

    pub fn trigger_restore_active(&mut self) {
        if matches!(
            self.state,
            FallbackState::Active
                | FallbackState::FadingIn
                | FallbackState::SilentDeleted
                | FallbackState::FadingOutToDeleted
        ) {
            return;
        }
        self.ramp_start_gain = self.current_gain;
        self.ramp_cursor = 0;
        self.state = FallbackState::FadingIn;
        self.total_fade_transitions = self.total_fade_transitions.saturating_add(1);
    }

    fn advance_gain(&mut self) -> f64 {
        match self.state {
            FallbackState::Active => {
                self.current_gain = 1.0;
                1.0
            }
            FallbackState::SilentMuted | FallbackState::SilentDeleted => {
                self.current_gain = 0.0;
                0.0
            }
            FallbackState::FadingOutToMute => {
                self.ramp_cursor = self.ramp_cursor.saturating_add(1);
                let progress = (self.ramp_cursor as f64) / (self.ramp_samples as f64);
                let shaped = 1.0 - self.fade_curve.gain_at(progress);
                self.current_gain = (self.ramp_start_gain * shaped).clamp(0.0, 1.0);
                if self.ramp_cursor >= self.ramp_samples {
                    self.current_gain = 0.0;
                    self.state = FallbackState::SilentMuted;
                }
                self.current_gain
            }
            FallbackState::FadingOutToDeleted => {
                self.ramp_cursor = self.ramp_cursor.saturating_add(1);
                let progress = (self.ramp_cursor as f64) / (self.ramp_samples as f64);
                let shaped = 1.0 - self.fade_curve.gain_at(progress);
                self.current_gain = (self.ramp_start_gain * shaped).clamp(0.0, 1.0);
                if self.ramp_cursor >= self.ramp_samples {
                    self.current_gain = 0.0;
                    self.state = FallbackState::SilentDeleted;
                }
                self.current_gain
            }
            FallbackState::FadingIn => {
                self.ramp_cursor = self.ramp_cursor.saturating_add(1);
                let progress = (self.ramp_cursor as f64) / (self.ramp_samples as f64);
                let shaped = self.fade_curve.gain_at(progress);
                self.current_gain =
                    (self.ramp_start_gain + (1.0 - self.ramp_start_gain) * shaped).clamp(0.0, 1.0);
                if self.ramp_cursor >= self.ramp_samples {
                    self.current_gain = 1.0;
                    self.state = FallbackState::Active;
                }
                self.current_gain
            }
        }
    }

    fn sanitize_sample(
        &mut self,
        sample: f64,
        channel_index: usize,
        sample_index: usize,
    ) -> Result<f64, SidechainError> {
        if !sample.is_finite() {
            if self.strict_non_finite {
                return Err(SidechainError::NonFiniteSampleDetected {
                    channel_index,
                    sample_index,
                });
            }
            self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(1);
            return Ok(0.0);
        }
        if sample != 0.0 && sample.abs() < DENORMAL_THRESHOLD {
            self.denormal_flushed_count = self.denormal_flushed_count.saturating_add(1);
            return Ok(0.0);
        }
        Ok(sample)
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
        channel_index: usize,
    ) -> Result<(), SidechainError> {
        if input.len() != output.len() {
            return Err(SidechainError::BufferLengthMismatch {
                expected: input.len(),
                actual: output.len(),
            });
        }
        for (idx, sample) in input.iter().enumerate() {
            let clean = self.sanitize_sample(*sample, channel_index, idx)?;
            let gain = self.advance_gain();
            let out = if self.state.is_silent() {
                self.total_muted_samples = self.total_muted_samples.saturating_add(1);
                0.0
            } else {
                clean * gain
            };
            if self.has_last_output {
                let delta = (out - self.last_output_sample).abs();
                if delta > self.max_step_delta {
                    self.max_step_delta = delta;
                }
            }
            self.last_output_sample = out;
            self.has_last_output = true;
            output[idx] = out;
            self.total_samples_processed = self.total_samples_processed.saturating_add(1);
        }
        Ok(())
    }

    pub fn telemetry(&self) -> FallbackTelemetry {
        FallbackTelemetry {
            total_samples_processed: self.total_samples_processed,
            total_muted_samples: self.total_muted_samples,
            total_fade_transitions: self.total_fade_transitions,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
            denormal_flushed_count: self.denormal_flushed_count,
            max_step_delta: self.max_step_delta,
            current_state: self.state,
            current_gain: self.current_gain,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SidechainRuntimeChannel {
    pub route_id: RouteId,
    pub main_delay_line: SampleDelayLine,
    pub sidechain_delay_line: SampleDelayLine,
    pub fallback_gate: SilentFallbackGate,
    pub active_plan: LatencyAlignmentPlan,
}

impl SidechainRuntimeChannel {
    pub fn from_plan(
        plan: LatencyAlignmentPlan,
        config: &SidechainBusConfig,
    ) -> Result<Self, SidechainError> {
        let mut main_delay_line = SampleDelayLine::new(config.max_compensation_samples)?;
        let mut sidechain_delay_line = SampleDelayLine::new(config.max_compensation_samples)?;
        match plan.compensation_target {
            CompensationTarget::AlignedZeroDiff => {}
            CompensationTarget::DelayMainChain => {
                main_delay_line.set_delay(plan.compensation_delay_samples)?;
            }
            CompensationTarget::DelaySidechainFeed => {
                sidechain_delay_line.set_delay(plan.compensation_delay_samples)?;
            }
        }
        let fallback_gate = SilentFallbackGate::new(
            config.ramp_samples,
            config.fade_curve,
            config.strict_non_finite,
        )?;
        Ok(Self {
            route_id: plan.route_id,
            main_delay_line,
            sidechain_delay_line,
            fallback_gate,
            active_plan: plan,
        })
    }

    pub fn apply_alignment_plan(
        &mut self,
        next_plan: LatencyAlignmentPlan,
        crossfade_samples: usize,
    ) -> Result<AlignmentTransitionPlan, SidechainError> {
        let prev_delay = self.active_plan.compensation_delay_samples;
        let prev_target = self.active_plan.compensation_target;
        let next_delay = next_plan.compensation_delay_samples;
        let next_target = next_plan.compensation_target;
        match next_target {
            CompensationTarget::AlignedZeroDiff => {
                self.main_delay_line.set_delay(0)?;
                self.sidechain_delay_line.set_delay(0)?;
            }
            CompensationTarget::DelayMainChain => {
                self.main_delay_line.set_delay(next_delay)?;
                self.sidechain_delay_line.set_delay(0)?;
            }
            CompensationTarget::DelaySidechainFeed => {
                self.main_delay_line.set_delay(0)?;
                self.sidechain_delay_line.set_delay(next_delay)?;
            }
        }
        let changed = prev_delay != next_delay || prev_target != next_target;
        self.active_plan = next_plan;
        Ok(AlignmentTransitionPlan {
            route_id: self.route_id,
            previous_delay_samples: prev_delay,
            next_delay_samples: next_delay,
            previous_target: prev_target,
            next_target,
            crossfade_samples: if changed { crossfade_samples } else { 0 },
            requires_crossfade: changed,
        })
    }

    pub fn process_aligned_pair(
        &mut self,
        main_in: &[f64],
        sidechain_in: &[f64],
        main_out: &mut [f64],
        sidechain_out: &mut [f64],
    ) -> Result<(), SidechainError> {
        if main_in.len() != main_out.len() {
            return Err(SidechainError::BufferLengthMismatch {
                expected: main_in.len(),
                actual: main_out.len(),
            });
        }
        if sidechain_in.len() != sidechain_out.len() {
            return Err(SidechainError::BufferLengthMismatch {
                expected: sidechain_in.len(),
                actual: sidechain_out.len(),
            });
        }
        if main_in.len() != sidechain_in.len() {
            return Err(SidechainError::BufferLengthMismatch {
                expected: main_in.len(),
                actual: sidechain_in.len(),
            });
        }
        let mut gated_sc = vec![0.0; sidechain_in.len()];
        self.fallback_gate
            .process_block(sidechain_in, &mut gated_sc, 1)?;
        self.main_delay_line.process_block(main_in, main_out)?;
        self.sidechain_delay_line
            .process_block(&gated_sc, sidechain_out)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapExtractionResult {
    pub route_id: RouteId,
    pub tap_point: SidechainTapPoint,
    pub effective_gain_left: f64,
    pub effective_gain_right: f64,
    pub muted_by_policy: bool,
    pub fallback_state: FallbackState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphAuditSummary {
    pub track_count: usize,
    pub active_track_count: usize,
    pub muted_track_count: usize,
    pub deleted_track_count: usize,
    pub bus_count: usize,
    pub route_count: usize,
    pub max_compensation_delay_samples: usize,
    pub cycle_free: bool,
    pub state_checksum: u64,
}

#[derive(Debug, Clone)]
pub struct SidechainAlignmentGraph {
    tracks: BTreeMap<TrackId, TrackNodeSpec>,
    buses: BTreeMap<SidechainBusId, SidechainBusConfig>,
    routes: BTreeMap<RouteId, SidechainRouteSpec>,
    runtimes: BTreeMap<RouteId, SidechainRuntimeChannel>,
    revision: u64,
}

impl Default for SidechainAlignmentGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl SidechainAlignmentGraph {
    pub fn new() -> Self {
        Self {
            tracks: BTreeMap::new(),
            buses: BTreeMap::new(),
            routes: BTreeMap::new(),
            runtimes: BTreeMap::new(),
            revision: 0,
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn register_track(&mut self, spec: TrackNodeSpec) -> Result<(), SidechainError> {
        if self.tracks.contains_key(&spec.track_id) {
            return Err(SidechainError::TrackAlreadyExists {
                track_id: spec.track_id,
            });
        }
        if !spec.fader_gain_linear.is_finite() || spec.fader_gain_linear < 0.0 {
            return Err(SidechainError::InvalidGain {
                reason: "轨道推子增益必须为非负有限值",
            });
        }
        if !spec.pan.is_finite() || !(-1.0..=1.0).contains(&spec.pan) {
            return Err(SidechainError::InvalidPan {
                reason: "轨道声像必须位于 -1.0 至 1.0 之间",
            });
        }
        if spec.plugins.len() > MAX_PLUGINS_PER_CHAIN {
            return Err(SidechainError::PluginLimitExceeded {
                track_id: spec.track_id,
                limit: MAX_PLUGINS_PER_CHAIN,
            });
        }
        self.tracks.insert(spec.track_id, spec);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn insert_plugin(
        &mut self,
        track_id: TrackId,
        plugin: PluginNodeSpec,
    ) -> Result<Vec<AlignmentTransitionPlan>, SidechainError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(SidechainError::TrackNotFound { track_id })?;
        if track.lifecycle == TrackLifecycle::Deleted {
            return Err(SidechainError::TrackDeleted { track_id });
        }
        if track.plugins.contains_key(&plugin.slot_id) {
            return Err(SidechainError::PluginAlreadyExists {
                track_id,
                slot_id: plugin.slot_id,
            });
        }
        if track.plugins.len() >= MAX_PLUGINS_PER_CHAIN {
            return Err(SidechainError::PluginLimitExceeded {
                track_id,
                limit: MAX_PLUGINS_PER_CHAIN,
            });
        }
        track.plugins.insert(plugin.slot_id, plugin);
        self.revision = self.revision.saturating_add(1);
        self.recompute_all_alignments()
    }

    pub fn set_plugin_latency(
        &mut self,
        track_id: TrackId,
        slot_id: PluginSlotId,
        latency_samples: u64,
    ) -> Result<Vec<AlignmentTransitionPlan>, SidechainError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(SidechainError::TrackNotFound { track_id })?;
        if track.lifecycle == TrackLifecycle::Deleted {
            return Err(SidechainError::TrackDeleted { track_id });
        }
        let plugin = track
            .plugins
            .get_mut(&slot_id)
            .ok_or(SidechainError::PluginNotFound { track_id, slot_id })?;
        plugin.latency_samples = latency_samples;
        self.revision = self.revision.saturating_add(1);
        self.recompute_all_alignments()
    }

    pub fn set_plugin_bypassed(
        &mut self,
        track_id: TrackId,
        slot_id: PluginSlotId,
        bypassed: bool,
    ) -> Result<Vec<AlignmentTransitionPlan>, SidechainError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(SidechainError::TrackNotFound { track_id })?;
        if track.lifecycle == TrackLifecycle::Deleted {
            return Err(SidechainError::TrackDeleted { track_id });
        }
        let plugin = track
            .plugins
            .get_mut(&slot_id)
            .ok_or(SidechainError::PluginNotFound { track_id, slot_id })?;
        plugin.bypassed = bypassed;
        self.revision = self.revision.saturating_add(1);
        self.recompute_all_alignments()
    }

    pub fn set_track_fader_gain(
        &mut self,
        track_id: TrackId,
        fader_gain_linear: f64,
    ) -> Result<(), SidechainError> {
        if !fader_gain_linear.is_finite() || fader_gain_linear < 0.0 {
            return Err(SidechainError::InvalidGain {
                reason: "轨道推子增益必须为非负有限值",
            });
        }
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(SidechainError::TrackNotFound { track_id })?;
        if track.lifecycle == TrackLifecycle::Deleted {
            return Err(SidechainError::TrackDeleted { track_id });
        }
        track.fader_gain_linear = fader_gain_linear;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn set_track_pan(&mut self, track_id: TrackId, pan: f64) -> Result<(), SidechainError> {
        if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
            return Err(SidechainError::InvalidPan {
                reason: "轨道声像必须位于 -1.0 至 1.0 之间",
            });
        }
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(SidechainError::TrackNotFound { track_id })?;
        if track.lifecycle == TrackLifecycle::Deleted {
            return Err(SidechainError::TrackDeleted { track_id });
        }
        track.pan = pan;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn add_audio_edge(
        &mut self,
        source_track: TrackId,
        dest_track: TrackId,
    ) -> Result<Vec<AlignmentTransitionPlan>, SidechainError> {
        if source_track == dest_track {
            return Err(SidechainError::AudioLoopDetected {
                cycle: vec![source_track, dest_track],
            });
        }
        if !self.tracks.contains_key(&source_track) {
            return Err(SidechainError::TrackNotFound {
                track_id: source_track,
            });
        }
        if !self.tracks.contains_key(&dest_track) {
            return Err(SidechainError::TrackNotFound {
                track_id: dest_track,
            });
        }
        if let Some(track) = self.tracks.get_mut(&dest_track) {
            track.upstream_audio_sources.insert(source_track);
        }
        if let Some(cycle) = self.detect_any_cycle() {
            if let Some(track) = self.tracks.get_mut(&dest_track) {
                track.upstream_audio_sources.remove(&source_track);
            }
            return Err(SidechainError::AudioLoopDetected { cycle });
        }
        self.revision = self.revision.saturating_add(1);
        self.recompute_all_alignments()
    }

    pub fn register_bus(&mut self, config: SidechainBusConfig) -> Result<(), SidechainError> {
        config.validate()?;
        if self.buses.len() >= MAX_BUSES_PER_GRAPH {
            return Err(SidechainError::BusLimitExceeded {
                limit: MAX_BUSES_PER_GRAPH,
            });
        }
        if self.buses.contains_key(&config.bus_id) {
            return Err(SidechainError::BusAlreadyExists {
                bus_id: config.bus_id,
            });
        }
        let target_track =
            self.tracks
                .get(&config.target_track)
                .ok_or(SidechainError::TrackNotFound {
                    track_id: config.target_track,
                })?;
        if target_track.lifecycle == TrackLifecycle::Deleted {
            return Err(SidechainError::TrackDeleted {
                track_id: config.target_track,
            });
        }
        if !target_track.plugins.contains_key(&config.target_plugin) {
            return Err(SidechainError::PluginNotFound {
                track_id: config.target_track,
                slot_id: config.target_plugin,
            });
        }
        self.buses.insert(config.bus_id, config);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn connect_sidechain(
        &mut self,
        route: SidechainRouteSpec,
    ) -> Result<LatencyAlignmentPlan, SidechainError> {
        route.validate()?;
        if self.routes.len() >= MAX_SIDECHAIN_ROUTES {
            return Err(SidechainError::RouteLimitExceeded {
                limit: MAX_SIDECHAIN_ROUTES,
            });
        }
        if self.routes.contains_key(&route.route_id) {
            return Err(SidechainError::RouteAlreadyExists {
                route_id: route.route_id,
            });
        }
        let bus = self
            .buses
            .get(&route.target_bus)
            .ok_or(SidechainError::BusNotFound {
                bus_id: route.target_bus,
            })?
            .clone();
        let source_track =
            self.tracks
                .get(&route.source_track)
                .ok_or(SidechainError::TrackNotFound {
                    track_id: route.source_track,
                })?;
        if source_track.lifecycle == TrackLifecycle::Deleted {
            return Err(SidechainError::TrackDeleted {
                track_id: route.source_track,
            });
        }
        if route.source_track == bus.target_track {
            return Err(SidechainError::SelfSidechainForbidden {
                track_id: route.source_track,
            });
        }

        let candidate_id = route.route_id;
        self.routes.insert(candidate_id, route.clone());
        if let Some(cycle) = self.detect_any_cycle() {
            self.routes.remove(&candidate_id);
            return Err(SidechainError::CircularSidechainDetected { cycle });
        }

        let plan = match self.compute_alignment_plan(&route) {
            Ok(p) => p,
            Err(err) => {
                self.routes.remove(&candidate_id);
                return Err(err);
            }
        };
        let mut runtime = match SidechainRuntimeChannel::from_plan(plan.clone(), &bus) {
            Ok(rt) => rt,
            Err(err) => {
                self.routes.remove(&candidate_id);
                return Err(err);
            }
        };
        if self.should_mute_route(&route, source_track.lifecycle) {
            runtime.fallback_gate.trigger_mute();
        }
        self.runtimes.insert(candidate_id, runtime);
        self.revision = self.revision.saturating_add(1);
        Ok(plan)
    }

    fn should_mute_route(&self, route: &SidechainRouteSpec, lifecycle: TrackLifecycle) -> bool {
        match lifecycle {
            TrackLifecycle::Deleted => true,
            TrackLifecycle::Active => !route.enabled,
            TrackLifecycle::Muted => {
                if !route.enabled {
                    return true;
                }
                match route.tap_point {
                    SidechainTapPoint::PostFader | SidechainTapPoint::PostPan => true,
                    SidechainTapPoint::PreFx | SidechainTapPoint::PreFader => !matches!(
                        route.pre_fader_mute_policy,
                        PreFaderMutePolicy::IgnoreSourceMute
                    ),
                }
            }
        }
    }

    pub fn set_track_muted(
        &mut self,
        track_id: TrackId,
        muted: bool,
    ) -> Result<usize, SidechainError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(SidechainError::TrackNotFound { track_id })?;
        if track.lifecycle == TrackLifecycle::Deleted {
            return Err(SidechainError::TrackDeleted { track_id });
        }
        let next_lifecycle = if muted {
            TrackLifecycle::Muted
        } else {
            TrackLifecycle::Active
        };
        track.lifecycle = next_lifecycle;
        let mut affected = 0usize;
        for route in self.routes.values() {
            if route.source_track == track_id {
                let should_mute = self.should_mute_route(route, next_lifecycle);
                if let Some(runtime) = self.runtimes.get_mut(&route.route_id) {
                    if should_mute {
                        runtime.fallback_gate.trigger_mute();
                    } else {
                        runtime.fallback_gate.trigger_restore_active();
                    }
                    affected = affected.saturating_add(1);
                }
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(affected)
    }

    pub fn delete_source_track(
        &mut self,
        track_id: TrackId,
    ) -> Result<Vec<RouteId>, SidechainError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(SidechainError::TrackNotFound { track_id })?;
        track.lifecycle = TrackLifecycle::Deleted;
        let mut affected_routes = Vec::new();
        for route in self.routes.values() {
            if route.source_track == track_id {
                if let Some(runtime) = self.runtimes.get_mut(&route.route_id) {
                    runtime.fallback_gate.trigger_source_deleted();
                    affected_routes.push(route.route_id);
                }
            }
        }
        self.revision = self.revision.saturating_add(1);
        Ok(affected_routes)
    }

    pub fn extract_tap_gains(
        &self,
        route_id: RouteId,
        channels: usize,
    ) -> Result<TapExtractionResult, SidechainError> {
        let route = self
            .routes
            .get(&route_id)
            .ok_or(SidechainError::RouteNotFound { route_id })?;
        let source = self
            .tracks
            .get(&route.source_track)
            .ok_or(SidechainError::TrackNotFound {
                track_id: route.source_track,
            })?;
        let runtime = self
            .runtimes
            .get(&route_id)
            .ok_or(SidechainError::RouteNotFound { route_id })?;
        if route.tap_point.applies_pan() && channels < 2 {
            return Err(SidechainError::EmptyStereoRequired);
        }
        let muted_by_policy = self.should_mute_route(route, source.lifecycle);
        if muted_by_policy {
            return Ok(TapExtractionResult {
                route_id,
                tap_point: route.tap_point,
                effective_gain_left: 0.0,
                effective_gain_right: 0.0,
                muted_by_policy: true,
                fallback_state: runtime.fallback_gate.state(),
            });
        }
        let fader = if route.tap_point.applies_fader_gain() {
            source.fader_gain_linear
        } else {
            1.0
        };
        let (pan_left, pan_right) = if route.tap_point.applies_pan() {
            let angle = (source.pan + 1.0) * 0.25 * core::f64::consts::PI;
            (angle.cos(), angle.sin())
        } else {
            (1.0, 1.0)
        };
        let base_gain = fader * route.send_gain_linear;
        Ok(TapExtractionResult {
            route_id,
            tap_point: route.tap_point,
            effective_gain_left: base_gain * pan_left,
            effective_gain_right: base_gain * pan_right,
            muted_by_policy: false,
            fallback_state: runtime.fallback_gate.state(),
        })
    }

    pub fn process_route_pair(
        &mut self,
        route_id: RouteId,
        main_in: &[f64],
        source_tap_in: &[f64],
        main_out: &mut [f64],
        sidechain_out: &mut [f64],
    ) -> Result<(), SidechainError> {
        let tap = self.extract_tap_gains(
            route_id,
            1.max(if self.is_post_pan(route_id) { 2 } else { 1 }),
        )?;
        let mut scaled_source = vec![0.0; source_tap_in.len()];
        let route_gain = tap.effective_gain_left;
        for (idx, sample) in source_tap_in.iter().enumerate() {
            scaled_source[idx] = *sample * route_gain;
        }
        let runtime = self
            .runtimes
            .get_mut(&route_id)
            .ok_or(SidechainError::RouteNotFound { route_id })?;
        runtime.process_aligned_pair(main_in, &scaled_source, main_out, sidechain_out)
    }

    fn is_post_pan(&self, route_id: RouteId) -> bool {
        self.routes
            .get(&route_id)
            .is_some_and(|r| r.tap_point.applies_pan())
    }

    pub fn runtime_mut(&mut self, route_id: RouteId) -> Option<&mut SidechainRuntimeChannel> {
        self.runtimes.get_mut(&route_id)
    }

    pub fn runtime(&self, route_id: RouteId) -> Option<&SidechainRuntimeChannel> {
        self.runtimes.get(&route_id)
    }

    pub fn compute_track_arrival_latency(
        &self,
        track_id: TrackId,
        memo: &mut BTreeMap<TrackId, u64>,
    ) -> Result<u64, SidechainError> {
        if let Some(cached) = memo.get(&track_id) {
            return Ok(*cached);
        }
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(SidechainError::TrackNotFound { track_id })?;
        let mut max_upstream = 0u64;
        for upstream_id in &track.upstream_audio_sources {
            let upstream_total = self.compute_track_total_output_latency(*upstream_id, memo)?;
            if upstream_total > max_upstream {
                max_upstream = upstream_total;
            }
        }
        let arrival = track
            .base_input_latency_samples
            .checked_add(max_upstream)
            .ok_or(SidechainError::LatencyOverflow {
                context: "轨道输入到达延迟累加",
            })?;
        memo.insert(track_id, arrival);
        Ok(arrival)
    }

    fn compute_track_total_output_latency(
        &self,
        track_id: TrackId,
        memo: &mut BTreeMap<TrackId, u64>,
    ) -> Result<u64, SidechainError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(SidechainError::TrackNotFound { track_id })?;
        let arrival = self.compute_track_arrival_latency(track_id, memo)?;
        let pre = track.pre_fader_plugin_latency()?;
        let post = track.post_fader_plugin_latency()?;
        arrival
            .checked_add(pre)
            .and_then(|v| v.checked_add(post))
            .ok_or(SidechainError::LatencyOverflow {
                context: "轨道总输出延迟累加",
            })
    }

    pub fn compute_alignment_plan(
        &self,
        route: &SidechainRouteSpec,
    ) -> Result<LatencyAlignmentPlan, SidechainError> {
        let bus = self
            .buses
            .get(&route.target_bus)
            .ok_or(SidechainError::BusNotFound {
                bus_id: route.target_bus,
            })?;
        let source = self
            .tracks
            .get(&route.source_track)
            .ok_or(SidechainError::TrackNotFound {
                track_id: route.source_track,
            })?;
        let target = self
            .tracks
            .get(&bus.target_track)
            .ok_or(SidechainError::TrackNotFound {
                track_id: bus.target_track,
            })?;

        let mut memo = BTreeMap::new();
        let target_arrival = self.compute_track_arrival_latency(target.track_id, &mut memo)?;
        let target_pre_plugin = target.latency_up_to_plugin(bus.target_plugin)?;
        let main_path_latency = target_arrival.checked_add(target_pre_plugin).ok_or(
            SidechainError::LatencyOverflow {
                context: "目标插件主链到达延迟累加",
            },
        )?;

        let source_arrival = self.compute_track_arrival_latency(source.track_id, &mut memo)?;
        let mut sc_plugin_latency = 0u64;
        if route.tap_point.includes_pre_fader_plugins() {
            sc_plugin_latency = sc_plugin_latency
                .checked_add(source.pre_fader_plugin_latency()?)
                .ok_or(SidechainError::LatencyOverflow {
                    context: "侧链源轨道推子前插件延迟累加",
                })?;
        }
        if route.tap_point.includes_post_fader_plugins() {
            sc_plugin_latency = sc_plugin_latency
                .checked_add(source.post_fader_plugin_latency()?)
                .ok_or(SidechainError::LatencyOverflow {
                    context: "侧链源轨道推子后插件延迟累加",
                })?;
        }
        let sidechain_path_latency = source_arrival.checked_add(sc_plugin_latency).ok_or(
            SidechainError::LatencyOverflow {
                context: "侧链路径总延迟累加",
            },
        )?;

        let delta_signed = (main_path_latency as i128) - (sidechain_path_latency as i128);
        let (target_kind, comp_u64, aligned_total) = if delta_signed == 0 {
            (CompensationTarget::AlignedZeroDiff, 0u64, main_path_latency)
        } else if delta_signed > 0 {
            let diff = main_path_latency - sidechain_path_latency;
            (
                CompensationTarget::DelaySidechainFeed,
                diff,
                main_path_latency,
            )
        } else {
            let diff = sidechain_path_latency - main_path_latency;
            (
                CompensationTarget::DelayMainChain,
                diff,
                sidechain_path_latency,
            )
        };

        let comp_samples =
            usize::try_from(comp_u64).map_err(|_| SidechainError::DelayCompensationExceeded {
                required_samples: usize::MAX,
                limit_samples: bus.max_compensation_samples,
            })?;
        if comp_samples > bus.max_compensation_samples {
            return Err(SidechainError::DelayCompensationExceeded {
                required_samples: comp_samples,
                limit_samples: bus.max_compensation_samples,
            });
        }

        Ok(LatencyAlignmentPlan {
            route_id: route.route_id,
            bus_id: bus.bus_id,
            source_track: source.track_id,
            target_track: target.track_id,
            target_plugin: bus.target_plugin,
            tap_point: route.tap_point,
            main_path_latency_samples: main_path_latency,
            sidechain_path_latency_samples: sidechain_path_latency,
            target_aligned_latency_samples: aligned_total,
            compensation_target: target_kind,
            compensation_delay_samples: comp_samples,
            latency_delta_signed: delta_signed,
        })
    }

    pub fn recompute_all_alignments(
        &mut self,
    ) -> Result<Vec<AlignmentTransitionPlan>, SidechainError> {
        let mut transitions = Vec::new();
        let route_list: Vec<SidechainRouteSpec> = self.routes.values().cloned().collect();
        for route in route_list {
            let plan = self.compute_alignment_plan(&route)?;
            let crossfade_samples = self
                .buses
                .get(&route.target_bus)
                .map_or(DEFAULT_RAMP_SAMPLES, |b| b.ramp_samples);
            if let Some(runtime) = self.runtimes.get_mut(&route.route_id) {
                let transition = runtime.apply_alignment_plan(plan, crossfade_samples)?;
                transitions.push(transition);
            }
        }
        Ok(transitions)
    }

    fn build_directed_adjacency(&self) -> BTreeMap<TrackId, BTreeSet<TrackId>> {
        let mut adj: BTreeMap<TrackId, BTreeSet<TrackId>> = BTreeMap::new();
        for track_id in self.tracks.keys() {
            adj.entry(*track_id).or_default();
        }
        for (dest_id, track) in &self.tracks {
            for src_id in &track.upstream_audio_sources {
                adj.entry(*src_id).or_default().insert(*dest_id);
            }
        }
        for route in self.routes.values() {
            if let Some(bus) = self.buses.get(&route.target_bus) {
                adj.entry(route.source_track)
                    .or_default()
                    .insert(bus.target_track);
            }
        }
        adj
    }

    pub fn detect_any_cycle(&self) -> Option<Vec<TrackId>> {
        let adj = self.build_directed_adjacency();
        let mut color: BTreeMap<TrackId, u8> = BTreeMap::new();
        let mut stack: Vec<TrackId> = Vec::new();
        for node in adj.keys() {
            if matches!(color.get(node).copied(), None | Some(0)) {
                if let Some(cycle) = dfs_find_cycle(*node, &adj, &mut color, &mut stack) {
                    return Some(cycle);
                }
            }
        }
        None
    }

    pub fn audit(&self) -> GraphAuditSummary {
        let mut active_track_count = 0usize;
        let mut muted_track_count = 0usize;
        let mut deleted_track_count = 0usize;
        for track in self.tracks.values() {
            match track.lifecycle {
                TrackLifecycle::Active => active_track_count += 1,
                TrackLifecycle::Muted => muted_track_count += 1,
                TrackLifecycle::Deleted => deleted_track_count += 1,
            }
        }
        let mut max_compensation_delay_samples = 0usize;
        for runtime in self.runtimes.values() {
            if runtime.active_plan.compensation_delay_samples > max_compensation_delay_samples {
                max_compensation_delay_samples = runtime.active_plan.compensation_delay_samples;
            }
        }
        let cycle_free = self.detect_any_cycle().is_none();
        GraphAuditSummary {
            track_count: self.tracks.len(),
            active_track_count,
            muted_track_count,
            deleted_track_count,
            bus_count: self.buses.len(),
            route_count: self.routes.len(),
            max_compensation_delay_samples,
            cycle_free,
            state_checksum: self.compute_checksum(),
        }
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_u64(&mut hash, self.revision);
        fnv1a_u64(&mut hash, self.tracks.len() as u64);
        for (tid, track) in &self.tracks {
            fnv1a_u64(&mut hash, tid.0);
            fnv1a_u64(&mut hash, track.base_input_latency_samples);
            fnv1a_u64(&mut hash, track.fader_gain_linear.to_bits());
            fnv1a_u64(&mut hash, track.pan.to_bits());
            fnv1a_u8(&mut hash, track.lifecycle as u8);
            for (slot, plugin) in &track.plugins {
                fnv1a_u64(&mut hash, slot.0);
                fnv1a_u64(&mut hash, plugin.effective_latency());
            }
        }
        fnv1a_u64(&mut hash, self.routes.len() as u64);
        for (rid, route) in &self.routes {
            fnv1a_u64(&mut hash, rid.0);
            fnv1a_u64(&mut hash, route.source_track.0);
            fnv1a_u64(&mut hash, route.target_bus.0);
            fnv1a_u8(&mut hash, route.tap_point as u8);
            fnv1a_u8(&mut hash, route.enabled as u8);
            if let Some(rt) = self.runtimes.get(rid) {
                fnv1a_u64(&mut hash, rt.active_plan.compensation_delay_samples as u64);
                fnv1a_u8(&mut hash, rt.active_plan.compensation_target as u8);
            }
        }
        hash
    }
}

fn dfs_find_cycle(
    node: TrackId,
    adj: &BTreeMap<TrackId, BTreeSet<TrackId>>,
    color: &mut BTreeMap<TrackId, u8>,
    stack: &mut Vec<TrackId>,
) -> Option<Vec<TrackId>> {
    color.insert(node, 1);
    stack.push(node);
    if let Some(neighbors) = adj.get(&node) {
        for next in neighbors {
            let state = match color.get(next).copied() {
                Some(v) => v,
                None => 0,
            };
            if state == 1 {
                if let Some(pos) = stack.iter().position(|item| item == next) {
                    let mut cycle = stack[pos..].to_vec();
                    cycle.push(*next);
                    return Some(cycle);
                }
            } else if state == 0 {
                if let Some(cycle) = dfs_find_cycle(*next, adj, color, stack) {
                    return Some(cycle);
                }
            }
        }
    }
    stack.pop();
    color.insert(node, 2);
    None
}

fn fnv1a_u8(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(FNV1A_PRIME);
}

fn fnv1a_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        fnv1a_u8(hash, byte);
    }
}

#[cfg(test)]
mod tests;
