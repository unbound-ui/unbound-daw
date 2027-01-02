use core::f64::consts::PI;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_LFO_HZ: f64 = 0.01;
const MAX_LFO_HZ: f64 = 200.0;
const FNV1A_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModSourceId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModRouteId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModTargetId {
    pub track_id: u32,
    pub plugin_slot: u16,
    pub param_id: u32,
}

impl ModTargetId {
    pub fn new(track_id: u32, plugin_slot: u16, param_id: u32) -> Self {
        Self {
            track_id,
            plugin_slot,
            param_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModSourceParamKind {
    RateScale,
    DepthScale,
    PhaseOffset,
    EnvelopeGainDb,
    EnvelopeThresholdDb,
    SampleHoldStepScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModNodeTarget {
    PluginParam(ModTargetId),
    SourceParam {
        source_id: ModSourceId,
        param: ModSourceParamKind,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SourcePolarity {
    Bipolar,
    Unipolar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoutePolarity {
    Unipolar,
    Bipolar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    Pulse,
    ExponentialRise,
    ExponentialFall,
    SteppedRamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeatDivision {
    FourBars,
    TwoBars,
    Whole,
    Half,
    DottedHalf,
    Quarter,
    DottedQuarter,
    QuarterTriplet,
    Eighth,
    DottedEighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    Ratio { numerator: u16, denominator: u16 },
}

impl BeatDivision {
    pub fn beats_per_cycle(self) -> Result<f64, ModMatrixError> {
        let beats = match self {
            Self::FourBars => 16.0,
            Self::TwoBars => 8.0,
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::DottedHalf => 3.0,
            Self::Quarter => 1.0,
            Self::DottedQuarter => 1.5,
            Self::QuarterTriplet => 2.0 / 3.0,
            Self::Eighth => 0.5,
            Self::DottedEighth => 0.75,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::Sixteenth => 0.25,
            Self::SixteenthTriplet => 1.0 / 6.0,
            Self::ThirtySecond => 0.125,
            Self::Ratio {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 {
                    return Err(ModMatrixError::InvalidParameter(format!(
                        "节拍分频比例 {}/{} 无效，分子与分母均须大于零",
                        numerator, denominator
                    )));
                }
                4.0 * (f64::from(numerator) / f64::from(denominator))
            }
        };
        Ok(beats)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LfoRateMode {
    FreeHz(f64),
    TempoSync(BeatDivision),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RetriggerPolicy {
    FreeRunning,
    TransportPlayStart,
    BarDownbeat,
    BeatGrid(BeatDivision),
    MidiNoteOn {
        track_id: Option<u32>,
        min_velocity: u8,
    },
    AudioTransient {
        trigger_source_id: ModSourceId,
        holdoff_ms: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn beats_per_bar(self) -> Result<f64, ModMatrixError> {
        if self.numerator == 0 || !matches!(self.denominator, 1 | 2 | 4 | 8 | 16) {
            return Err(ModMatrixError::InvalidParameter(format!(
                "无效拍号 {}/{}，分子须大于零且分母须为二的幂",
                self.numerator, self.denominator
            )));
        }
        Ok(f64::from(self.numerator) * (4.0 / f64::from(self.denominator)))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoSourceConfig {
    pub waveform: LfoWaveform,
    pub rate_mode: LfoRateMode,
    pub phase_offset_norm: f64,
    pub shape_skew: f64,
    pub slew_ms: f64,
    pub fade_in_ms: f64,
    pub polarity: SourcePolarity,
    pub retrigger: RetriggerPolicy,
    pub stepped_levels: u8,
    pub invert: bool,
}

impl Default for LfoSourceConfig {
    fn default() -> Self {
        Self {
            waveform: LfoWaveform::Sine,
            rate_mode: LfoRateMode::TempoSync(BeatDivision::Quarter),
            phase_offset_norm: 0.0,
            shape_skew: 0.5,
            slew_ms: 0.0,
            fade_in_ms: 0.0,
            polarity: SourcePolarity::Bipolar,
            retrigger: RetriggerPolicy::FreeRunning,
            stepped_levels: 8,
            invert: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioTapPoint {
    PreFader,
    PostFader,
    PostInsert(u16),
    SidechainBus(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelExtractMode {
    MonoSum,
    LeftOnly,
    RightOnly,
    MaxPeak,
    Mid,
    Side,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AudioTriggerTap {
    pub track_id: u32,
    pub tap_point: AudioTapPoint,
    pub channel_mode: ChannelExtractMode,
}

impl AudioTriggerTap {
    pub fn new(track_id: u32, tap_point: AudioTapPoint, channel_mode: ChannelExtractMode) -> Self {
        Self {
            track_id,
            tap_point,
            channel_mode,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EnvelopeDetectMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SidechainFilterBand {
    FullBand,
    HighPassHz(f64),
    LowPassHz(f64),
    BandPass { low_hz: f64, high_hz: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EnvelopeCurve {
    Linear,
    Logarithmic,
    Exponential(f64),
    ThresholdGate,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeFollowerConfig {
    pub audio_tap: AudioTriggerTap,
    pub detect_mode: EnvelopeDetectMode,
    pub sidechain_filter: SidechainFilterBand,
    pub input_gain_db: f64,
    pub threshold_db: f64,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub rms_window_ms: f64,
    pub transient_delta_threshold: f64,
    pub curve: EnvelopeCurve,
    pub polarity: SourcePolarity,
    pub invert: bool,
}

impl Default for EnvelopeFollowerConfig {
    fn default() -> Self {
        Self {
            audio_tap: AudioTriggerTap::new(
                1,
                AudioTapPoint::PostFader,
                ChannelExtractMode::MonoSum,
            ),
            detect_mode: EnvelopeDetectMode::Peak,
            sidechain_filter: SidechainFilterBand::FullBand,
            input_gain_db: 0.0,
            threshold_db: -36.0,
            attack_ms: 5.0,
            hold_ms: 10.0,
            release_ms: 80.0,
            rms_window_ms: 20.0,
            transient_delta_threshold: 0.18,
            curve: EnvelopeCurve::Linear,
            polarity: SourcePolarity::Unipolar,
            invert: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RandomDistribution {
    Uniform,
    Triangular,
    BinaryStep,
    QuantizedSteps(u8),
    DrunkWalk { max_step: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SampleHoldClock {
    RateMode(LfoRateMode),
    OnLfoCycle(ModSourceId),
    OnAudioTransient(ModSourceId),
    OnMidiNote {
        track_id: Option<u32>,
        min_velocity: u8,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SampleAndHoldConfig {
    pub seed: u64,
    pub distribution: RandomDistribution,
    pub clock: SampleHoldClock,
    pub glide_ms: f64,
    pub polarity: SourcePolarity,
    pub retrigger_seed_on_transport_start: bool,
}

impl Default for SampleAndHoldConfig {
    fn default() -> Self {
        Self {
            seed: 0x9e37_79b9_7f4a_7c15,
            distribution: RandomDistribution::Uniform,
            clock: SampleHoldClock::RateMode(LfoRateMode::TempoSync(BeatDivision::Eighth)),
            glide_ms: 0.0,
            polarity: SourcePolarity::Bipolar,
            retrigger_seed_on_transport_start: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModSourceKind {
    Lfo(LfoSourceConfig),
    EnvelopeFollower(EnvelopeFollowerConfig),
    SampleAndHold(SampleAndHoldConfig),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModSourceSpec {
    pub id: ModSourceId,
    pub label: String,
    pub kind: ModSourceKind,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ParamScaling {
    Linear,
    Logarithmic,
    Semitone,
    Decibel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetClampPolicy {
    HardClamp,
    SoftClipTanh,
    FoldBack,
    WrapAround,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ModSummationMode {
    Additive,
    Average,
    MaxAbs,
    BoundedSum { max_total_delta: f64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModTargetSpec {
    pub id: ModTargetId,
    pub label: String,
    pub base_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub scaling: ParamScaling,
    pub clamp_policy: TargetClampPolicy,
    pub summation_mode: ModSummationMode,
    pub smoothing_ms: f64,
}

impl ModTargetSpec {
    pub fn normalized_default(id: ModTargetId, label: impl Into<String>, base_value: f64) -> Self {
        Self {
            id,
            label: label.into(),
            base_value,
            min_value: 0.0,
            max_value: 1.0,
            default_value: base_value,
            scaling: ParamScaling::Linear,
            clamp_policy: TargetClampPolicy::HardClamp,
            summation_mode: ModSummationMode::Additive,
            smoothing_ms: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ModTransferCurve {
    Linear,
    Exponential(f64),
    SCurve(f64),
    Deadzone { radius: f64 },
    Quantized(u8),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModRouteSpec {
    pub route_id: ModRouteId,
    pub source_id: ModSourceId,
    pub target: ModNodeTarget,
    pub polarity: RoutePolarity,
    pub depth: f64,
    pub via_source_id: Option<ModSourceId>,
    pub via_depth: f64,
    pub curve: ModTransferCurve,
    pub priority: u16,
    pub enabled: bool,
    pub bypassed: bool,
}

impl ModRouteSpec {
    pub fn to_plugin(
        route_id: ModRouteId,
        source_id: ModSourceId,
        target: ModTargetId,
        polarity: RoutePolarity,
        depth: f64,
    ) -> Self {
        Self {
            route_id,
            source_id,
            target: ModNodeTarget::PluginParam(target),
            polarity,
            depth,
            via_source_id: None,
            via_depth: 0.0,
            curve: ModTransferCurve::Linear,
            priority: 100,
            enabled: true,
            bypassed: false,
        }
    }

    pub fn to_source_param(
        route_id: ModRouteId,
        source_id: ModSourceId,
        target_source_id: ModSourceId,
        param: ModSourceParamKind,
        polarity: RoutePolarity,
        depth: f64,
    ) -> Self {
        Self {
            route_id,
            source_id,
            target: ModNodeTarget::SourceParam {
                source_id: target_source_id,
                param,
            },
            polarity,
            depth,
            via_source_id: None,
            via_depth: 0.0,
            curve: ModTransferCurve::Linear,
            priority: 100,
            enabled: true,
            bypassed: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CycleResolutionPolicy {
    Reject,
    BypassCycleEdges,
    DelayByOneBlock,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModMatrixConfig {
    pub max_sources: usize,
    pub max_targets: usize,
    pub max_routes: usize,
    pub max_fan_in_per_target: usize,
    pub max_depth_abs: f64,
    pub max_via_depth_abs: f64,
    pub cycle_policy: CycleResolutionPolicy,
    pub delayed_feedback_gain_limit: f64,
    pub reject_audio_track_feedback: bool,
    pub max_retrigger_log_entries: usize,
}

impl Default for ModMatrixConfig {
    fn default() -> Self {
        Self {
            max_sources: 128,
            max_targets: 512,
            max_routes: 512,
            max_fan_in_per_target: 32,
            max_depth_abs: 2.0,
            max_via_depth_abs: 1.0,
            cycle_policy: CycleResolutionPolicy::Reject,
            delayed_feedback_gain_limit: 0.92,
            reject_audio_track_feedback: true,
            max_retrigger_log_entries: 256,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransportClockSnapshot {
    pub sample_rate_hz: f64,
    pub bpm: f64,
    pub time_signature: TimeSignature,
    pub sample_position: u64,
    pub beat_position: f64,
    pub block_frames: usize,
    pub is_playing: bool,
    pub transport_just_started: bool,
}

impl TransportClockSnapshot {
    pub fn validate(&self) -> Result<(), ModMatrixError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ModMatrixError::InvalidParameter(format!(
                "无效采样率 {} 赫兹，须位于 {} 至 {} 赫兹",
                self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            )));
        }
        if !self.bpm.is_finite() || self.bpm < MIN_BPM || self.bpm > MAX_BPM {
            return Err(ModMatrixError::InvalidParameter(format!(
                "无效速度值 {} 拍每分钟，须位于 {} 至 {} 范围内",
                self.bpm, MIN_BPM, MAX_BPM
            )));
        }
        let _ = self.time_signature.beats_per_bar()?;
        if !self.beat_position.is_finite() || self.beat_position < 0.0 {
            return Err(ModMatrixError::InvalidParameter(format!(
                "拍位位置 {} 无效，须为非负有限值",
                self.beat_position
            )));
        }
        if self.block_frames == 0 {
            return Err(ModMatrixError::InvalidParameter(String::from(
                "音频处理块帧数不能为零",
            )));
        }
        Ok(())
    }

    pub fn block_duration_sec(&self) -> f64 {
        (self.block_frames as f64) / self.sample_rate_hz
    }

    pub fn block_duration_beats(&self) -> f64 {
        self.block_duration_sec() * (self.bpm / 60.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TriggerEvent {
    MidiNoteOn {
        track_id: u32,
        note: u8,
        velocity: u8,
    },
    ManualRetrigger {
        source_id: ModSourceId,
    },
    TransportJump {
        new_beat_position: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioStereoBlock {
    pub left: Vec<f64>,
    pub right: Vec<f64>,
}

impl AudioStereoBlock {
    pub fn mono(samples: Vec<f64>) -> Self {
        Self {
            right: samples.clone(),
            left: samples,
        }
    }

    pub fn stereo(left: Vec<f64>, right: Vec<f64>) -> Self {
        Self { left, right }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RetriggerRecord {
    pub source_id: ModSourceId,
    pub sample_position: u64,
    pub beat_position: f64,
    pub reason: String,
    pub reset_phase_norm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteContribution {
    pub route_id: ModRouteId,
    pub source_id: ModSourceId,
    pub source_value: f64,
    pub polarity: RoutePolarity,
    pub effective_depth: f64,
    pub delta: f64,
    pub used_one_block_delay: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulatedTargetOutput {
    pub target_id: ModTargetId,
    pub base_value: f64,
    pub unclamped_delta: f64,
    pub applied_delta: f64,
    pub final_value: f64,
    pub was_clamped: bool,
    pub active_route_count: usize,
    pub contributions: Vec<RouteContribution>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopologyCycleInfo {
    pub nodes: Vec<ModSourceId>,
    pub route_ids: BTreeSet<ModRouteId>,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioFeedbackConflict {
    pub source_id: ModSourceId,
    pub route_id: ModRouteId,
    pub track_id: u32,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TopologyValidationReport {
    pub is_acyclic: bool,
    pub evaluation_order: Vec<ModSourceId>,
    pub cycles: Vec<TopologyCycleInfo>,
    pub bypassed_cycle_routes: BTreeSet<ModRouteId>,
    pub delayed_feedback_routes: BTreeSet<ModRouteId>,
    pub audio_feedback_conflicts: Vec<AudioFeedbackConflict>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockProcessReport {
    pub sample_position: u64,
    pub beat_position: f64,
    pub source_outputs: BTreeMap<ModSourceId, f64>,
    pub transient_triggers: BTreeSet<ModSourceId>,
    pub target_outputs: BTreeMap<ModTargetId, ModulatedTargetOutput>,
    pub retrigger_events: Vec<RetriggerRecord>,
    pub clamped_target_count: usize,
    pub non_finite_sanitized_count: u64,
    pub state_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModMatrixError {
    DuplicateEntity {
        kind: &'static str,
        detail: String,
    },
    EntityNotFound {
        kind: &'static str,
        detail: String,
    },
    CapacityExceeded {
        resource: &'static str,
        limit: usize,
    },
    InvalidParameter(String),
    SelfModulationNotAllowed {
        route_id: ModRouteId,
        source_id: ModSourceId,
    },
    ModulationCycleDetected {
        cycles: Vec<Vec<ModSourceId>>,
        route_ids: BTreeSet<ModRouteId>,
    },
    AudioTrackFeedbackLoop {
        source_id: ModSourceId,
        route_id: ModRouteId,
        track_id: u32,
    },
}

impl fmt::Display for ModMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateEntity { kind, detail } => write!(f, "{}重复：{}", kind, detail),
            Self::EntityNotFound { kind, detail } => write!(f, "未找到{}：{}", kind, detail),
            Self::CapacityExceeded { resource, limit } => {
                write!(f, "{}超出容量上限：最大允许 {} 项", resource, limit)
            }
            Self::InvalidParameter(msg) => write!(f, "参数校验失败：{}", msg),
            Self::SelfModulationNotAllowed {
                route_id,
                source_id,
            } => write!(
                f,
                "禁止自调制环路：路由 {} 将调制源 {} 连接至自身",
                route_id.0, source_id.0
            ),
            Self::ModulationCycleDetected { cycles, route_ids } => write!(
                f,
                "检测到 {} 处调制环路拓扑冲突，涉及 {} 条路由",
                cycles.len(),
                route_ids.len()
            ),
            Self::AudioTrackFeedbackLoop {
                source_id,
                route_id,
                track_id,
            } => write!(
                f,
                "检测到音频触发源反馈环：包络源 {} 抽头自轨道 {}，路由 {} 又反调制同轨参数",
                source_id.0, track_id, route_id.0
            ),
        }
    }
}

impl std::error::Error for ModMatrixError {}

#[derive(Debug, Clone)]
struct LfoRuntimeState {
    phase_norm: f64,
    smoothed_output: f64,
    fade_elapsed_ms: f64,
    holdoff_remaining_ms: f64,
    wrapped_this_block: bool,
    last_bar_index: Option<i64>,
    last_grid_index: Option<i64>,
}

impl LfoRuntimeState {
    fn new(initial_phase: f64) -> Self {
        Self {
            phase_norm: wrap_unit_interval(initial_phase),
            smoothed_output: 0.0,
            fade_elapsed_ms: 0.0,
            holdoff_remaining_ms: 0.0,
            wrapped_this_block: false,
            last_bar_index: None,
            last_grid_index: None,
        }
    }
}

#[derive(Debug, Clone)]
struct EnvelopeRuntimeState {
    envelope_linear: f64,
    prev_envelope_linear: f64,
    hold_remaining_ms: f64,
    rms_energy_ema: f64,
    filter_lp_state: f64,
    filter_hp_state: f64,
    filter_prev_input: f64,
    transient_fired: bool,
}

impl EnvelopeRuntimeState {
    fn new() -> Self {
        Self {
            envelope_linear: 0.0,
            prev_envelope_linear: 0.0,
            hold_remaining_ms: 0.0,
            rms_energy_ema: 0.0,
            filter_lp_state: 0.0,
            filter_hp_state: 0.0,
            filter_prev_input: 0.0,
            transient_fired: false,
        }
    }
}

#[derive(Debug, Clone)]
struct SplitMix64State {
    state: u64,
}

impl SplitMix64State {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_unit_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
    }
}

#[derive(Debug, Clone)]
struct SampleAndHoldRuntimeState {
    prng: SplitMix64State,
    phase_norm: f64,
    held_bipolar: f64,
    smoothed_bipolar: f64,
    initialized: bool,
}

impl SampleAndHoldRuntimeState {
    fn new(seed: u64) -> Self {
        Self {
            prng: SplitMix64State::new(seed),
            phase_norm: 0.0,
            held_bipolar: 0.0,
            smoothed_bipolar: 0.0,
            initialized: false,
        }
    }
}

#[derive(Debug, Clone)]
enum SourceRuntimeState {
    Lfo(LfoRuntimeState),
    Envelope(EnvelopeRuntimeState),
    SampleAndHold(SampleAndHoldRuntimeState),
}

#[derive(Debug, Clone, Default)]
struct SourceParamOffsets {
    rate_scale_delta: f64,
    depth_scale_delta: f64,
    phase_offset_delta: f64,
    envelope_gain_db_delta: f64,
    envelope_threshold_db_delta: f64,
    sample_hold_step_delta: f64,
}

#[derive(Debug, Clone)]
pub struct ModMatrixEngine {
    config: ModMatrixConfig,
    sources: BTreeMap<ModSourceId, ModSourceSpec>,
    source_states: BTreeMap<ModSourceId, SourceRuntimeState>,
    targets: BTreeMap<ModTargetId, ModTargetSpec>,
    target_smoothed_values: BTreeMap<ModTargetId, f64>,
    routes: BTreeMap<ModRouteId, ModRouteSpec>,
    prev_source_values: BTreeMap<ModSourceId, f64>,
    retrigger_history: VecDeque<RetriggerRecord>,
    total_non_finite_sanitized: u64,
    total_blocks_processed: u64,
}

impl ModMatrixEngine {
    pub fn new(config: ModMatrixConfig) -> Result<Self, ModMatrixError> {
        validate_matrix_config(&config)?;
        Ok(Self {
            config,
            sources: BTreeMap::new(),
            source_states: BTreeMap::new(),
            targets: BTreeMap::new(),
            target_smoothed_values: BTreeMap::new(),
            routes: BTreeMap::new(),
            prev_source_values: BTreeMap::new(),
            retrigger_history: VecDeque::new(),
            total_non_finite_sanitized: 0,
            total_blocks_processed: 0,
        })
    }

    pub fn config(&self) -> &ModMatrixConfig {
        &self.config
    }

    pub fn source_count(&self) -> usize {
        self.sources.len()
    }

    pub fn target_count(&self) -> usize {
        self.targets.len()
    }

    pub fn route_count(&self) -> usize {
        self.routes.len()
    }

    pub fn total_blocks_processed(&self) -> u64 {
        self.total_blocks_processed
    }

    pub fn total_non_finite_sanitized(&self) -> u64 {
        self.total_non_finite_sanitized
    }

    pub fn retrigger_history(&self) -> &VecDeque<RetriggerRecord> {
        &self.retrigger_history
    }

    pub fn register_source(&mut self, spec: ModSourceSpec) -> Result<(), ModMatrixError> {
        if self.sources.len() >= self.config.max_sources {
            return Err(ModMatrixError::CapacityExceeded {
                resource: "调制源",
                limit: self.config.max_sources,
            });
        }
        if self.sources.contains_key(&spec.id) {
            return Err(ModMatrixError::DuplicateEntity {
                kind: "调制源",
                detail: format!("编号 {}", spec.id.0),
            });
        }
        validate_source_spec(&spec)?;
        let runtime = match &spec.kind {
            ModSourceKind::Lfo(cfg) => {
                SourceRuntimeState::Lfo(LfoRuntimeState::new(cfg.phase_offset_norm))
            }
            ModSourceKind::EnvelopeFollower(_) => {
                SourceRuntimeState::Envelope(EnvelopeRuntimeState::new())
            }
            ModSourceKind::SampleAndHold(cfg) => {
                SourceRuntimeState::SampleAndHold(SampleAndHoldRuntimeState::new(cfg.seed))
            }
        };
        self.source_states.insert(spec.id, runtime);
        self.prev_source_values.insert(spec.id, 0.0);
        self.sources.insert(spec.id, spec);
        Ok(())
    }

    pub fn remove_source(
        &mut self,
        source_id: ModSourceId,
    ) -> Result<ModSourceSpec, ModMatrixError> {
        let removed = match self.sources.remove(&source_id) {
            Some(spec) => spec,
            None => {
                return Err(ModMatrixError::EntityNotFound {
                    kind: "调制源",
                    detail: format!("编号 {}", source_id.0),
                });
            }
        };
        self.source_states.remove(&source_id);
        self.prev_source_values.remove(&source_id);
        let stale: Vec<ModRouteId> = self
            .routes
            .iter()
            .filter_map(|(rid, r)| {
                let hit = r.source_id == source_id
                    || r.via_source_id == Some(source_id)
                    || matches!(
                        r.target,
                        ModNodeTarget::SourceParam { source_id: tid, .. } if tid == source_id
                    );
                if hit { Some(*rid) } else { None }
            })
            .collect();
        for rid in stale {
            self.routes.remove(&rid);
        }
        Ok(removed)
    }

    pub fn register_target(&mut self, spec: ModTargetSpec) -> Result<(), ModMatrixError> {
        if self.targets.len() >= self.config.max_targets {
            return Err(ModMatrixError::CapacityExceeded {
                resource: "插件参数目标",
                limit: self.config.max_targets,
            });
        }
        if self.targets.contains_key(&spec.id) {
            return Err(ModMatrixError::DuplicateEntity {
                kind: "插件参数目标",
                detail: format!(
                    "轨道 {} 槽位 {} 参数 {}",
                    spec.id.track_id, spec.id.plugin_slot, spec.id.param_id
                ),
            });
        }
        validate_target_spec(&spec)?;
        let initial = spec.base_value.clamp(spec.min_value, spec.max_value);
        self.target_smoothed_values.insert(spec.id, initial);
        self.targets.insert(spec.id, spec);
        Ok(())
    }

    pub fn update_target_base_value(
        &mut self,
        target_id: ModTargetId,
        base_value: f64,
    ) -> Result<(), ModMatrixError> {
        if !base_value.is_finite() {
            return Err(ModMatrixError::InvalidParameter(format!(
                "目标基础值 {} 必须为有限浮点数",
                base_value
            )));
        }
        let target = match self.targets.get_mut(&target_id) {
            Some(item) => item,
            None => {
                return Err(ModMatrixError::EntityNotFound {
                    kind: "插件参数目标",
                    detail: format!(
                        "轨道 {} 槽位 {} 参数 {}",
                        target_id.track_id, target_id.plugin_slot, target_id.param_id
                    ),
                });
            }
        };
        target.base_value = base_value.clamp(target.min_value, target.max_value);
        Ok(())
    }

    pub fn add_route(
        &mut self,
        route: ModRouteSpec,
    ) -> Result<TopologyValidationReport, ModMatrixError> {
        if self.routes.len() >= self.config.max_routes {
            return Err(ModMatrixError::CapacityExceeded {
                resource: "调制路由",
                limit: self.config.max_routes,
            });
        }
        if self.routes.contains_key(&route.route_id) {
            return Err(ModMatrixError::DuplicateEntity {
                kind: "调制路由",
                detail: format!("编号 {}", route.route_id.0),
            });
        }
        self.validate_single_route(&route)?;
        let fan_in = self
            .routes
            .values()
            .filter(|r| r.target == route.target)
            .count();
        if fan_in >= self.config.max_fan_in_per_target {
            return Err(ModMatrixError::CapacityExceeded {
                resource: "单目标调制扇入路由",
                limit: self.config.max_fan_in_per_target,
            });
        }
        let route_id = route.route_id;
        self.routes.insert(route_id, route);
        match self.validate_topology() {
            Ok(report) => Ok(report),
            Err(err) => {
                self.routes.remove(&route_id);
                Err(err)
            }
        }
    }

    pub fn remove_route(&mut self, route_id: ModRouteId) -> Result<ModRouteSpec, ModMatrixError> {
        match self.routes.remove(&route_id) {
            Some(route) => Ok(route),
            None => Err(ModMatrixError::EntityNotFound {
                kind: "调制路由",
                detail: format!("编号 {}", route_id.0),
            }),
        }
    }

    pub fn set_route_depth(
        &mut self,
        route_id: ModRouteId,
        depth: f64,
    ) -> Result<(), ModMatrixError> {
        if !depth.is_finite() || depth.abs() > self.config.max_depth_abs {
            return Err(ModMatrixError::InvalidParameter(format!(
                "调制路由 {} 深度值 {} 超出允许范围 [-{}, {}]",
                route_id.0, depth, self.config.max_depth_abs, self.config.max_depth_abs
            )));
        }
        let route = match self.routes.get_mut(&route_id) {
            Some(item) => item,
            None => {
                return Err(ModMatrixError::EntityNotFound {
                    kind: "调制路由",
                    detail: format!("编号 {}", route_id.0),
                });
            }
        };
        route.depth = depth;
        Ok(())
    }

    pub fn set_route_enabled(
        &mut self,
        route_id: ModRouteId,
        enabled: bool,
    ) -> Result<(), ModMatrixError> {
        let route = match self.routes.get_mut(&route_id) {
            Some(item) => item,
            None => {
                return Err(ModMatrixError::EntityNotFound {
                    kind: "调制路由",
                    detail: format!("编号 {}", route_id.0),
                });
            }
        };
        route.enabled = enabled;
        Ok(())
    }

    pub fn validate_topology(&self) -> Result<TopologyValidationReport, ModMatrixError> {
        let mut adj: BTreeMap<ModSourceId, Vec<(ModSourceId, ModRouteId)>> = BTreeMap::new();
        let mut audio_conflicts = Vec::new();
        let mut warnings = Vec::new();

        for &sid in self.sources.keys() {
            adj.insert(sid, Vec::new());
        }

        for (&sid, spec) in &self.sources {
            let upstream_opt = match &spec.kind {
                ModSourceKind::Lfo(cfg) => match cfg.retrigger {
                    RetriggerPolicy::AudioTransient {
                        trigger_source_id, ..
                    } => Some(trigger_source_id),
                    _ => None,
                },
                ModSourceKind::SampleAndHold(cfg) => match cfg.clock {
                    SampleHoldClock::OnLfoCycle(u) | SampleHoldClock::OnAudioTransient(u) => {
                        Some(u)
                    }
                    _ => None,
                },
                ModSourceKind::EnvelopeFollower(_) => None,
            };
            if let Some(upstream) = upstream_opt {
                if !self.sources.contains_key(&upstream) {
                    return Err(ModMatrixError::EntityNotFound {
                        kind: "触发上游调制源",
                        detail: format!("编号 {}", upstream.0),
                    });
                }
                if upstream == sid {
                    return Err(ModMatrixError::SelfModulationNotAllowed {
                        route_id: ModRouteId(0),
                        source_id: sid,
                    });
                }
                if let Some(edges) = adj.get_mut(&upstream) {
                    edges.push((sid, ModRouteId(0)));
                }
            }
        }

        for route in self.routes.values() {
            if !route.enabled || route.bypassed {
                continue;
            }
            if let ModNodeTarget::SourceParam {
                source_id: target_sid,
                ..
            } = route.target
            {
                if let Some(edges) = adj.get_mut(&route.source_id) {
                    edges.push((target_sid, route.route_id));
                }
                if let Some(via_sid) = route.via_source_id {
                    if via_sid == target_sid {
                        return Err(ModMatrixError::SelfModulationNotAllowed {
                            route_id: route.route_id,
                            source_id: via_sid,
                        });
                    }
                    if let Some(edges) = adj.get_mut(&via_sid) {
                        edges.push((target_sid, route.route_id));
                    }
                }
            }
            if let ModNodeTarget::PluginParam(target_id) = route.target {
                if let Some(src_spec) = self.sources.get(&route.source_id) {
                    if let ModSourceKind::EnvelopeFollower(env_cfg) = &src_spec.kind {
                        if env_cfg.audio_tap.track_id == target_id.track_id {
                            let conflict = AudioFeedbackConflict {
                                source_id: route.source_id,
                                route_id: route.route_id,
                                track_id: target_id.track_id,
                                description: format!(
                                    "包络跟随器 {} 从轨道 {} 抽头并经路由 {} 反向调制同轨参数",
                                    route.source_id.0, target_id.track_id, route.route_id.0
                                ),
                            };
                            if self.config.reject_audio_track_feedback {
                                return Err(ModMatrixError::AudioTrackFeedbackLoop {
                                    source_id: route.source_id,
                                    route_id: route.route_id,
                                    track_id: target_id.track_id,
                                });
                            }
                            warnings.push(conflict.description.clone());
                            audio_conflicts.push(conflict);
                        }
                    }
                }
            }
        }

        let cycles = detect_directed_cycles(&adj);
        let mut all_cycle_routes = BTreeSet::new();
        for cyc in &cycles {
            for &rid in &cyc.route_ids {
                if rid.0 != 0 {
                    all_cycle_routes.insert(rid);
                }
            }
        }

        let mut bypassed_cycle_routes = BTreeSet::new();
        let mut delayed_feedback_routes = BTreeSet::new();

        if !cycles.is_empty() {
            match self.config.cycle_policy {
                CycleResolutionPolicy::Reject => {
                    return Err(ModMatrixError::ModulationCycleDetected {
                        cycles: cycles.iter().map(|c| c.nodes.clone()).collect(),
                        route_ids: all_cycle_routes,
                    });
                }
                CycleResolutionPolicy::BypassCycleEdges => {
                    bypassed_cycle_routes = select_feedback_arc_routes(&cycles);
                    warnings.push(format!(
                        "检测到 {} 处调制环路，已自动旁路 {} 条成环路由",
                        cycles.len(),
                        bypassed_cycle_routes.len()
                    ));
                }
                CycleResolutionPolicy::DelayByOneBlock => {
                    delayed_feedback_routes = select_feedback_arc_routes(&cycles);
                    warnings.push(format!(
                        "检测到 {} 处调制环路，已对 {} 条反馈路由启用单块延迟（增益上限 {:.2}）",
                        cycles.len(),
                        delayed_feedback_routes.len(),
                        self.config.delayed_feedback_gain_limit
                    ));
                }
            }
        }

        let mut filtered_adj: BTreeMap<ModSourceId, Vec<ModSourceId>> = BTreeMap::new();
        for (&u, edges) in &adj {
            let next_nodes: Vec<ModSourceId> = edges
                .iter()
                .filter(|(_, rid)| {
                    !bypassed_cycle_routes.contains(rid) && !delayed_feedback_routes.contains(rid)
                })
                .map(|(v, _)| *v)
                .collect();
            filtered_adj.insert(u, next_nodes);
        }

        Ok(TopologyValidationReport {
            is_acyclic: cycles.is_empty(),
            evaluation_order: kahn_topological_order(&filtered_adj),
            cycles,
            bypassed_cycle_routes,
            delayed_feedback_routes,
            audio_feedback_conflicts: audio_conflicts,
            warnings,
        })
    }

    pub fn process_block(
        &mut self,
        clock: &TransportClockSnapshot,
        sidechain_audio: &BTreeMap<AudioTriggerTap, AudioStereoBlock>,
        events: &[TriggerEvent],
    ) -> Result<BlockProcessReport, ModMatrixError> {
        clock.validate()?;
        let topology = self.validate_topology()?;
        let mut non_finite_count = 0u64;
        let mut block_retriggers = Vec::new();
        let mut current_values: BTreeMap<ModSourceId, f64> = BTreeMap::new();
        let mut transient_triggers: BTreeSet<ModSourceId> = BTreeSet::new();
        let mut lfo_wrapped_sources: BTreeSet<ModSourceId> = BTreeSet::new();

        let effective_beat = resolve_effective_beat(clock.beat_position, events);
        let block_dt_sec = clock.block_duration_sec();
        let block_dt_ms = block_dt_sec * 1000.0;
        let beats_per_bar = clock.time_signature.beats_per_bar()?;

        for &source_id in &topology.evaluation_order {
            let spec = match self.sources.get(&source_id) {
                Some(s) => s.clone(),
                None => continue,
            };
            if !spec.enabled {
                current_values.insert(source_id, 0.0);
                continue;
            }
            let offsets = self.compute_source_param_offsets(
                source_id,
                &current_values,
                &topology.bypassed_cycle_routes,
                &topology.delayed_feedback_routes,
                &mut non_finite_count,
            );
            let (val, fired_transient, wrapped_cycle) = match &spec.kind {
                ModSourceKind::Lfo(cfg) => self.step_lfo(
                    source_id,
                    cfg,
                    &offsets,
                    clock,
                    effective_beat,
                    beats_per_bar,
                    block_dt_sec,
                    block_dt_ms,
                    events,
                    &transient_triggers,
                    &mut block_retriggers,
                    &mut non_finite_count,
                )?,
                ModSourceKind::EnvelopeFollower(cfg) => self.step_envelope_follower(
                    source_id,
                    cfg,
                    &offsets,
                    clock,
                    sidechain_audio.get(&cfg.audio_tap),
                    &mut non_finite_count,
                ),
                ModSourceKind::SampleAndHold(cfg) => self.step_sample_and_hold(
                    source_id,
                    cfg,
                    &offsets,
                    clock,
                    block_dt_sec,
                    block_dt_ms,
                    events,
                    &lfo_wrapped_sources,
                    &transient_triggers,
                    &mut block_retriggers,
                    &mut non_finite_count,
                )?,
            };
            if fired_transient {
                transient_triggers.insert(source_id);
            }
            if wrapped_cycle {
                lfo_wrapped_sources.insert(source_id);
            }
            current_values.insert(source_id, val);
        }

        let mut target_outputs = BTreeMap::new();
        let mut clamped_target_count = 0usize;
        let target_ids: Vec<ModTargetId> = self.targets.keys().copied().collect();
        for target_id in target_ids {
            let target_spec = match self.targets.get(&target_id) {
                Some(t) => t.clone(),
                None => continue,
            };
            let output = self.evaluate_plugin_target(
                &target_spec,
                &current_values,
                &topology.bypassed_cycle_routes,
                &topology.delayed_feedback_routes,
                block_dt_ms,
                &mut non_finite_count,
            );
            if output.was_clamped {
                clamped_target_count += 1;
            }
            target_outputs.insert(target_id, output);
        }

        self.prev_source_values = current_values.clone();
        self.total_non_finite_sanitized = self
            .total_non_finite_sanitized
            .saturating_add(non_finite_count);
        self.total_blocks_processed = self.total_blocks_processed.saturating_add(1);

        for rec in &block_retriggers {
            if self.config.max_retrigger_log_entries > 0 {
                if self.retrigger_history.len() >= self.config.max_retrigger_log_entries {
                    self.retrigger_history.pop_front();
                }
                self.retrigger_history.push_back(rec.clone());
            }
        }

        let fingerprint = compute_block_fingerprint(
            clock.sample_position,
            &current_values,
            &target_outputs,
            &block_retriggers,
        );

        Ok(BlockProcessReport {
            sample_position: clock.sample_position,
            beat_position: effective_beat,
            source_outputs: current_values,
            transient_triggers,
            target_outputs,
            retrigger_events: block_retriggers,
            clamped_target_count,
            non_finite_sanitized_count: non_finite_count,
            state_fingerprint: fingerprint,
        })
    }

    pub fn summary_zh(&self) -> String {
        let topo_status = match self.validate_topology() {
            Ok(report) if report.is_acyclic => String::from("无环拓扑正常"),
            Ok(report) => format!(
                "含 {} 处环路（已旁路 {} 条 / 延迟 {} 条）",
                report.cycles.len(),
                report.bypassed_cycle_routes.len(),
                report.delayed_feedback_routes.len()
            ),
            Err(err) => format!("拓扑校验失败：{}", err),
        };
        format!(
            "调制矩阵摘要：调制源 {} 个，插件目标 {} 个，路由 {} 条，已处理音频块 {} 次，非有限值清洗 {} 次，拓扑状态：{}",
            self.sources.len(),
            self.targets.len(),
            self.routes.len(),
            self.total_blocks_processed,
            self.total_non_finite_sanitized,
            topo_status
        )
    }

    fn validate_single_route(&self, route: &ModRouteSpec) -> Result<(), ModMatrixError> {
        if !self.sources.contains_key(&route.source_id) {
            return Err(ModMatrixError::EntityNotFound {
                kind: "调制源",
                detail: format!("编号 {}", route.source_id.0),
            });
        }
        if !route.depth.is_finite() || route.depth.abs() > self.config.max_depth_abs {
            return Err(ModMatrixError::InvalidParameter(format!(
                "调制路由 {} 深度值 {} 超出 [-{}, {}]",
                route.route_id.0, route.depth, self.config.max_depth_abs, self.config.max_depth_abs
            )));
        }
        if !route.via_depth.is_finite() || route.via_depth.abs() > self.config.max_via_depth_abs {
            return Err(ModMatrixError::InvalidParameter(format!(
                "调制路由 {} 次级调制深度 {} 超出 [-{}, {}]",
                route.route_id.0,
                route.via_depth,
                self.config.max_via_depth_abs,
                self.config.max_via_depth_abs
            )));
        }
        if let Some(via_id) = route.via_source_id {
            if !self.sources.contains_key(&via_id) {
                return Err(ModMatrixError::EntityNotFound {
                    kind: "次级调制源",
                    detail: format!("编号 {}", via_id.0),
                });
            }
            if via_id == route.source_id {
                return Err(ModMatrixError::SelfModulationNotAllowed {
                    route_id: route.route_id,
                    source_id: via_id,
                });
            }
        }
        validate_transfer_curve(route.route_id, route.curve)?;
        match route.target {
            ModNodeTarget::PluginParam(tid) => {
                if !self.targets.contains_key(&tid) {
                    return Err(ModMatrixError::EntityNotFound {
                        kind: "插件参数目标",
                        detail: format!(
                            "轨道 {} 槽位 {} 参数 {}",
                            tid.track_id, tid.plugin_slot, tid.param_id
                        ),
                    });
                }
            }
            ModNodeTarget::SourceParam { source_id, .. } => {
                if !self.sources.contains_key(&source_id) {
                    return Err(ModMatrixError::EntityNotFound {
                        kind: "目标调制源",
                        detail: format!("编号 {}", source_id.0),
                    });
                }
                if source_id == route.source_id {
                    return Err(ModMatrixError::SelfModulationNotAllowed {
                        route_id: route.route_id,
                        source_id,
                    });
                }
            }
        }
        Ok(())
    }

    fn compute_source_param_offsets(
        &self,
        target_source_id: ModSourceId,
        current_values: &BTreeMap<ModSourceId, f64>,
        bypassed_routes: &BTreeSet<ModRouteId>,
        delayed_routes: &BTreeSet<ModRouteId>,
        non_finite_count: &mut u64,
    ) -> SourceParamOffsets {
        let mut offsets = SourceParamOffsets::default();
        let mut matching: Vec<&ModRouteSpec> = self
            .routes
            .values()
            .filter(|r| {
                r.enabled
                    && !r.bypassed
                    && !bypassed_routes.contains(&r.route_id)
                    && matches!(
                        r.target,
                        ModNodeTarget::SourceParam { source_id, .. } if source_id == target_source_id
                    )
            })
            .collect();
        matching.sort_by_key(|r| (r.priority, r.route_id));

        for route in matching {
            let param_kind = match route.target {
                ModNodeTarget::SourceParam { param, .. } => param,
                ModNodeTarget::PluginParam(_) => continue,
            };
            let used_delay = delayed_routes.contains(&route.route_id);
            let raw_src = self.lookup_source_value(route.source_id, current_values, used_delay);
            let mapped = map_polarity_and_curve(
                raw_src,
                self.source_polarity_of(route.source_id),
                route.polarity,
                route.curve,
            );
            let via_scale = self.compute_via_scale(route, current_values, used_delay);
            let mut eff_depth = route.depth * via_scale;
            if used_delay {
                eff_depth = eff_depth.clamp(
                    -self.config.delayed_feedback_gain_limit,
                    self.config.delayed_feedback_gain_limit,
                );
            }
            let delta = sanitize_finite(mapped * eff_depth, non_finite_count);
            match param_kind {
                ModSourceParamKind::RateScale => offsets.rate_scale_delta += delta,
                ModSourceParamKind::DepthScale => offsets.depth_scale_delta += delta,
                ModSourceParamKind::PhaseOffset => offsets.phase_offset_delta += delta,
                ModSourceParamKind::EnvelopeGainDb => {
                    offsets.envelope_gain_db_delta += delta * 24.0
                }
                ModSourceParamKind::EnvelopeThresholdDb => {
                    offsets.envelope_threshold_db_delta += delta * 24.0
                }
                ModSourceParamKind::SampleHoldStepScale => offsets.sample_hold_step_delta += delta,
            }
        }
        offsets
    }

    fn compute_via_scale(
        &self,
        route: &ModRouteSpec,
        current_values: &BTreeMap<ModSourceId, f64>,
        force_previous: bool,
    ) -> f64 {
        match route.via_source_id {
            Some(via_id) => {
                let via_raw = self.lookup_source_value(via_id, current_values, force_previous);
                let via_uni = to_unipolar(via_raw, self.source_polarity_of(via_id));
                (1.0 + via_uni * route.via_depth).clamp(-2.0, 2.0)
            }
            None => 1.0,
        }
    }

    fn lookup_source_value(
        &self,
        source_id: ModSourceId,
        current_values: &BTreeMap<ModSourceId, f64>,
        force_previous: bool,
    ) -> f64 {
        if !force_previous {
            if let Some(&v) = current_values.get(&source_id) {
                return v;
            }
        }
        match self.prev_source_values.get(&source_id) {
            Some(&v) => v,
            None => 0.0,
        }
    }

    fn source_polarity_of(&self, source_id: ModSourceId) -> SourcePolarity {
        match self.sources.get(&source_id) {
            Some(spec) => match &spec.kind {
                ModSourceKind::Lfo(cfg) => cfg.polarity,
                ModSourceKind::EnvelopeFollower(cfg) => cfg.polarity,
                ModSourceKind::SampleAndHold(cfg) => cfg.polarity,
            },
            None => SourcePolarity::Bipolar,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step_lfo(
        &mut self,
        source_id: ModSourceId,
        cfg: &LfoSourceConfig,
        offsets: &SourceParamOffsets,
        clock: &TransportClockSnapshot,
        beat_position: f64,
        beats_per_bar: f64,
        block_dt_sec: f64,
        block_dt_ms: f64,
        events: &[TriggerEvent],
        transient_triggers: &BTreeSet<ModSourceId>,
        retriggers: &mut Vec<RetriggerRecord>,
        non_finite_count: &mut u64,
    ) -> Result<(f64, bool, bool), ModMatrixError> {
        let state = match self.source_states.get_mut(&source_id) {
            Some(SourceRuntimeState::Lfo(st)) => st,
            _ => {
                return Err(ModMatrixError::EntityNotFound {
                    kind: "低频振荡器状态",
                    detail: format!("编号 {}", source_id.0),
                });
            }
        };

        state.wrapped_this_block = false;
        if state.holdoff_remaining_ms > 0.0 {
            state.holdoff_remaining_ms = (state.holdoff_remaining_ms - block_dt_ms).max(0.0);
        }

        let reset_phase = wrap_unit_interval(cfg.phase_offset_norm + offsets.phase_offset_delta);
        let mut reason = events.iter().find_map(|ev| match ev {
            TriggerEvent::ManualRetrigger { source_id: t } if *t == source_id => {
                Some(String::from("手动重触发相位归零"))
            }
            _ => None,
        });

        if reason.is_none() {
            reason = evaluate_lfo_retrigger(
                cfg.retrigger,
                state,
                clock,
                beat_position,
                beats_per_bar,
                events,
                transient_triggers,
            )?;
        }

        if let Some(msg) = reason {
            state.phase_norm = reset_phase;
            state.fade_elapsed_ms = 0.0;
            retriggers.push(RetriggerRecord {
                source_id,
                sample_position: clock.sample_position,
                beat_position,
                reason: msg,
                reset_phase_norm: reset_phase,
            });
        }

        let base_hz = rate_mode_to_hz(cfg.rate_mode, clock.bpm)?;
        let eff_hz = (base_hz * (1.0 + offsets.rate_scale_delta).clamp(0.05, 8.0))
            .clamp(MIN_LFO_HZ, MAX_LFO_HZ);

        let eval_phase = wrap_unit_interval(state.phase_norm + offsets.phase_offset_delta);
        let mut raw =
            evaluate_lfo_waveform(cfg.waveform, eval_phase, cfg.shape_skew, cfg.stepped_levels);
        if cfg.invert {
            raw = -raw;
        }
        raw = (raw * (1.0 + offsets.depth_scale_delta).clamp(0.0, 2.0)).clamp(-1.0, 1.0);
        if cfg.fade_in_ms > 0.0 {
            raw *= (state.fade_elapsed_ms / cfg.fade_in_ms).clamp(0.0, 1.0);
            state.fade_elapsed_ms = (state.fade_elapsed_ms + block_dt_ms).min(cfg.fade_in_ms);
        }

        let mapped = match cfg.polarity {
            SourcePolarity::Bipolar => raw,
            SourcePolarity::Unipolar => (raw + 1.0) * 0.5,
        };
        let smoothed = if cfg.slew_ms > 0.0 {
            let coeff = 1.0 - (-block_dt_ms / cfg.slew_ms).exp();
            state.smoothed_output + (mapped - state.smoothed_output) * coeff
        } else {
            mapped
        };
        state.smoothed_output = sanitize_finite(smoothed, non_finite_count);

        let next_phase = state.phase_norm + eff_hz * block_dt_sec;
        if next_phase >= 1.0 {
            state.wrapped_this_block = true;
        }
        state.phase_norm = wrap_unit_interval(next_phase);
        Ok((state.smoothed_output, false, state.wrapped_this_block))
    }

    fn step_envelope_follower(
        &mut self,
        source_id: ModSourceId,
        cfg: &EnvelopeFollowerConfig,
        offsets: &SourceParamOffsets,
        clock: &TransportClockSnapshot,
        audio_opt: Option<&AudioStereoBlock>,
        non_finite_count: &mut u64,
    ) -> (f64, bool, bool) {
        let state = match self.source_states.get_mut(&source_id) {
            Some(SourceRuntimeState::Envelope(st)) => st,
            _ => return (0.0, false, false),
        };
        state.prev_envelope_linear = state.envelope_linear;
        state.transient_fired = false;

        let gain_lin =
            db_to_linear((cfg.input_gain_db + offsets.envelope_gain_db_delta).clamp(-48.0, 48.0));
        let thresh_lin = db_to_linear(
            (cfg.threshold_db + offsets.envelope_threshold_db_delta).clamp(-96.0, 0.0),
        );
        let sr = clock.sample_rate_hz;
        let sample_dt_ms = 1000.0 / sr;
        let attack_coeff = time_ms_to_coeff(cfg.attack_ms, sr);
        let release_coeff = time_ms_to_coeff(cfg.release_ms, sr);
        let rms_coeff = time_ms_to_coeff(cfg.rms_window_ms.max(1.0), sr);

        let frames = match audio_opt {
            Some(blk) => blk.left.len().min(blk.right.len()).max(clock.block_frames),
            None => clock.block_frames,
        };

        for idx in 0..frames {
            let (l, r) = match audio_opt {
                Some(blk) => (
                    sanitize_finite(slice_or_zero(&blk.left, idx), non_finite_count),
                    sanitize_finite(slice_or_zero(&blk.right, idx), non_finite_count),
                ),
                None => (0.0, 0.0),
            };
            let extracted = extract_channel_sample(l, r, cfg.audio_tap.channel_mode) * gain_lin;
            let filtered = apply_sidechain_filter(
                extracted,
                cfg.sidechain_filter,
                sr,
                &mut state.filter_lp_state,
                &mut state.filter_hp_state,
                &mut state.filter_prev_input,
            );
            let level = match cfg.detect_mode {
                EnvelopeDetectMode::Peak => filtered.abs(),
                EnvelopeDetectMode::Rms => {
                    state.rms_energy_ema +=
                        (filtered * filtered - state.rms_energy_ema) * rms_coeff;
                    state.rms_energy_ema.max(0.0).sqrt()
                }
            };
            if level >= state.envelope_linear {
                state.envelope_linear += (level - state.envelope_linear) * attack_coeff;
                if level >= thresh_lin {
                    state.hold_remaining_ms = cfg.hold_ms.max(0.0);
                }
            } else if state.hold_remaining_ms > 0.0 {
                state.hold_remaining_ms = (state.hold_remaining_ms - sample_dt_ms).max(0.0);
            } else {
                state.envelope_linear += (level - state.envelope_linear) * release_coeff;
            }
        }

        state.envelope_linear =
            sanitize_finite(state.envelope_linear.clamp(0.0, 4.0), non_finite_count);
        if state.envelope_linear >= thresh_lin
            && (state.envelope_linear - state.prev_envelope_linear) >= cfg.transient_delta_threshold
        {
            state.transient_fired = true;
        }

        let above = if state.envelope_linear <= thresh_lin {
            0.0
        } else {
            ((state.envelope_linear - thresh_lin) / (1.0 - thresh_lin).max(1e-6)).clamp(0.0, 1.0)
        };
        let mut shaped = match cfg.curve {
            EnvelopeCurve::Linear => above,
            EnvelopeCurve::Logarithmic => (1.0 + 9.0 * above).ln() / 10.0_f64.ln(),
            EnvelopeCurve::Exponential(p) => above.powf(p.clamp(0.1, 8.0)),
            EnvelopeCurve::ThresholdGate => {
                if state.envelope_linear >= thresh_lin {
                    1.0
                } else {
                    0.0
                }
            }
        };
        if cfg.invert {
            shaped = 1.0 - shaped;
        }
        shaped = (shaped * (1.0 + offsets.depth_scale_delta).clamp(0.0, 2.0)).clamp(0.0, 1.0);
        let out = match cfg.polarity {
            SourcePolarity::Unipolar => shaped,
            SourcePolarity::Bipolar => shaped * 2.0 - 1.0,
        };
        (
            sanitize_finite(out, non_finite_count),
            state.transient_fired,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn step_sample_and_hold(
        &mut self,
        source_id: ModSourceId,
        cfg: &SampleAndHoldConfig,
        offsets: &SourceParamOffsets,
        clock: &TransportClockSnapshot,
        block_dt_sec: f64,
        block_dt_ms: f64,
        events: &[TriggerEvent],
        lfo_wrapped_sources: &BTreeSet<ModSourceId>,
        transient_triggers: &BTreeSet<ModSourceId>,
        retriggers: &mut Vec<RetriggerRecord>,
        non_finite_count: &mut u64,
    ) -> Result<(f64, bool, bool), ModMatrixError> {
        let state = match self.source_states.get_mut(&source_id) {
            Some(SourceRuntimeState::SampleAndHold(st)) => st,
            _ => {
                return Err(ModMatrixError::EntityNotFound {
                    kind: "采样保持状态",
                    detail: format!("编号 {}", source_id.0),
                });
            }
        };

        if clock.transport_just_started && cfg.retrigger_seed_on_transport_start {
            state.prng = SplitMix64State::new(cfg.seed);
            state.phase_norm = 0.0;
            state.initialized = false;
            retriggers.push(RetriggerRecord {
                source_id,
                sample_position: clock.sample_position,
                beat_position: clock.beat_position,
                reason: String::from("走带启动重置采样保持随机种子"),
                reset_phase_norm: 0.0,
            });
        }

        let manual = events.iter().any(
            |ev| matches!(ev, TriggerEvent::ManualRetrigger { source_id: t } if *t == source_id),
        );
        let mut should_sample = !state.initialized || manual;
        match cfg.clock {
            SampleHoldClock::RateMode(mode) => {
                let eff_hz = (rate_mode_to_hz(mode, clock.bpm)?
                    * (1.0 + offsets.rate_scale_delta).clamp(0.05, 8.0))
                .clamp(MIN_LFO_HZ, MAX_LFO_HZ);
                let next_phase = state.phase_norm + eff_hz * block_dt_sec;
                if next_phase >= 1.0 {
                    should_sample = true;
                }
                state.phase_norm = wrap_unit_interval(next_phase);
            }
            SampleHoldClock::OnLfoCycle(id) => {
                if lfo_wrapped_sources.contains(&id) {
                    should_sample = true;
                }
            }
            SampleHoldClock::OnAudioTransient(id) => {
                if transient_triggers.contains(&id) {
                    should_sample = true;
                }
            }
            SampleHoldClock::OnMidiNote {
                track_id,
                min_velocity,
            } => {
                if events.iter().any(|ev| match ev {
                    TriggerEvent::MidiNoteOn {
                        track_id: et,
                        velocity,
                        ..
                    } => {
                        let tm = match track_id {
                            Some(t) => t == *et,
                            None => true,
                        };
                        tm && *velocity >= min_velocity
                    }
                    _ => false,
                }) {
                    should_sample = true;
                }
            }
        }

        if should_sample {
            state.initialized = true;
            let step_scale = (1.0 + offsets.sample_hold_step_delta).clamp(0.1, 4.0);
            let sample = draw_random_sample(
                &mut state.prng,
                cfg.distribution,
                state.held_bipolar,
                step_scale,
            );
            state.held_bipolar = sanitize_finite(sample.clamp(-1.0, 1.0), non_finite_count);
        }

        let target = (state.held_bipolar * (1.0 + offsets.depth_scale_delta).clamp(0.0, 2.0))
            .clamp(-1.0, 1.0);
        if cfg.glide_ms > 0.0 {
            let coeff = 1.0 - (-block_dt_ms / cfg.glide_ms).exp();
            state.smoothed_bipolar += (target - state.smoothed_bipolar) * coeff;
        } else {
            state.smoothed_bipolar = target;
        }
        state.smoothed_bipolar = sanitize_finite(state.smoothed_bipolar, non_finite_count);
        let out = match cfg.polarity {
            SourcePolarity::Bipolar => state.smoothed_bipolar,
            SourcePolarity::Unipolar => (state.smoothed_bipolar + 1.0) * 0.5,
        };
        Ok((out, false, false))
    }

    fn evaluate_plugin_target(
        &mut self,
        target: &ModTargetSpec,
        current_values: &BTreeMap<ModSourceId, f64>,
        bypassed_routes: &BTreeSet<ModRouteId>,
        delayed_routes: &BTreeSet<ModRouteId>,
        block_dt_ms: f64,
        non_finite_count: &mut u64,
    ) -> ModulatedTargetOutput {
        let mut active: Vec<&ModRouteSpec> = self
            .routes
            .values()
            .filter(|r| {
                r.enabled
                    && !r.bypassed
                    && !bypassed_routes.contains(&r.route_id)
                    && r.target == ModNodeTarget::PluginParam(target.id)
            })
            .collect();
        active.sort_by_key(|r| (r.priority, r.route_id));

        let span = target.max_value - target.min_value;
        let mut contributions = Vec::with_capacity(active.len());
        for route in &active {
            let used_delay = delayed_routes.contains(&route.route_id);
            let raw_src = self.lookup_source_value(route.source_id, current_values, used_delay);
            let shaped = map_polarity_and_curve(
                raw_src,
                self.source_polarity_of(route.source_id),
                route.polarity,
                route.curve,
            );
            let eff_depth = route.depth * self.compute_via_scale(route, current_values, used_delay);
            let delta = sanitize_finite(
                compute_scaled_delta(shaped, eff_depth, span, target.scaling),
                non_finite_count,
            );
            contributions.push(RouteContribution {
                route_id: route.route_id,
                source_id: route.source_id,
                source_value: raw_src,
                polarity: route.polarity,
                effective_depth: eff_depth,
                delta,
                used_one_block_delay: used_delay,
            });
        }

        let unclamped_delta = combine_deltas(&contributions, target.summation_mode);
        let raw_val = sanitize_finite(target.base_value + unclamped_delta, non_finite_count);
        let (clamped_val, was_clamped) = apply_target_clamp(
            raw_val,
            target.min_value,
            target.max_value,
            target.clamp_policy,
        );
        let final_value = if target.smoothing_ms > 0.0 {
            let prev = match self.target_smoothed_values.get(&target.id) {
                Some(&v) => v,
                None => clamped_val,
            };
            let coeff = 1.0 - (-block_dt_ms / target.smoothing_ms).exp();
            let sm =
                (prev + (clamped_val - prev) * coeff).clamp(target.min_value, target.max_value);
            self.target_smoothed_values.insert(target.id, sm);
            sm
        } else {
            self.target_smoothed_values.insert(target.id, clamped_val);
            clamped_val
        };

        ModulatedTargetOutput {
            target_id: target.id,
            base_value: target.base_value,
            unclamped_delta,
            applied_delta: final_value - target.base_value,
            final_value,
            was_clamped,
            active_route_count: contributions.len(),
            contributions,
        }
    }
}

fn evaluate_lfo_retrigger(
    policy: RetriggerPolicy,
    state: &mut LfoRuntimeState,
    clock: &TransportClockSnapshot,
    beat_position: f64,
    beats_per_bar: f64,
    events: &[TriggerEvent],
    transient_triggers: &BTreeSet<ModSourceId>,
) -> Result<Option<String>, ModMatrixError> {
    match policy {
        RetriggerPolicy::FreeRunning => Ok(None),
        RetriggerPolicy::TransportPlayStart => Ok(if clock.transport_just_started {
            Some(String::from("走带启动触发相位归零"))
        } else {
            None
        }),
        RetriggerPolicy::BarDownbeat => {
            if !clock.is_playing {
                return Ok(None);
            }
            let bar_idx = (beat_position / beats_per_bar).floor() as i64;
            let crossed = state.last_bar_index != Some(bar_idx);
            state.last_bar_index = Some(bar_idx);
            Ok(if crossed {
                Some(format!("小节第一拍重触发（第 {} 小节）", bar_idx + 1))
            } else {
                None
            })
        }
        RetriggerPolicy::BeatGrid(div) => {
            if !clock.is_playing {
                return Ok(None);
            }
            let grid_beats = div.beats_per_cycle()?;
            let grid_idx = (beat_position / grid_beats).floor() as i64;
            let crossed = state.last_grid_index != Some(grid_idx);
            state.last_grid_index = Some(grid_idx);
            Ok(if crossed {
                Some(format!("节拍网格重触发（格位 {}）", grid_idx))
            } else {
                None
            })
        }
        RetriggerPolicy::MidiNoteOn {
            track_id,
            min_velocity,
        } => {
            for ev in events {
                if let TriggerEvent::MidiNoteOn {
                    track_id: et,
                    note,
                    velocity,
                } = ev
                {
                    let tm = match track_id {
                        Some(t) => t == *et,
                        None => true,
                    };
                    if tm && *velocity >= min_velocity {
                        return Ok(Some(format!(
                            "音符按下重触发（音高 {} 力度 {}）",
                            note, velocity
                        )));
                    }
                }
            }
            Ok(None)
        }
        RetriggerPolicy::AudioTransient {
            trigger_source_id,
            holdoff_ms,
        } => {
            if transient_triggers.contains(&trigger_source_id) && state.holdoff_remaining_ms <= 0.0
            {
                state.holdoff_remaining_ms = holdoff_ms.max(0.0);
                Ok(Some(format!(
                    "音频瞬态重触发（来源包络 {}）",
                    trigger_source_id.0
                )))
            } else {
                Ok(None)
            }
        }
    }
}

fn rate_mode_to_hz(mode: LfoRateMode, bpm: f64) -> Result<f64, ModMatrixError> {
    match mode {
        LfoRateMode::FreeHz(hz) => Ok(hz),
        LfoRateMode::TempoSync(div) => Ok((bpm / 60.0) / div.beats_per_cycle()?),
    }
}

fn slice_or_zero(slice: &[f64], idx: usize) -> f64 {
    match slice.get(idx) {
        Some(&v) => v,
        None => 0.0,
    }
}

fn validate_matrix_config(config: &ModMatrixConfig) -> Result<(), ModMatrixError> {
    if config.max_sources == 0 || config.max_targets == 0 || config.max_routes == 0 {
        return Err(ModMatrixError::InvalidParameter(String::from(
            "矩阵源、目标与路由容量上限均须大于零",
        )));
    }
    if !config.max_depth_abs.is_finite() || config.max_depth_abs <= 0.0 {
        return Err(ModMatrixError::InvalidParameter(String::from(
            "最大调制深度须为正有限值",
        )));
    }
    if !config.max_via_depth_abs.is_finite() || config.max_via_depth_abs <= 0.0 {
        return Err(ModMatrixError::InvalidParameter(String::from(
            "最大次级调制深度须为正有限值",
        )));
    }
    if !config.delayed_feedback_gain_limit.is_finite()
        || config.delayed_feedback_gain_limit <= 0.0
        || config.delayed_feedback_gain_limit >= 1.0
    {
        return Err(ModMatrixError::InvalidParameter(String::from(
            "单块延迟反馈增益上限须位于 (0.0, 1.0) 区间内",
        )));
    }
    Ok(())
}

fn validate_source_spec(spec: &ModSourceSpec) -> Result<(), ModMatrixError> {
    if spec.label.trim().is_empty() {
        return Err(ModMatrixError::InvalidParameter(String::from(
            "调制源名称不能为空",
        )));
    }
    match &spec.kind {
        ModSourceKind::Lfo(cfg) => {
            validate_rate_mode(cfg.rate_mode)?;
            if !cfg.phase_offset_norm.is_finite()
                || cfg.phase_offset_norm < 0.0
                || cfg.phase_offset_norm >= 1.0
            {
                return Err(ModMatrixError::InvalidParameter(String::from(
                    "初始相位偏移须位于 [0.0, 1.0) 区间内",
                )));
            }
            if !cfg.shape_skew.is_finite() || cfg.shape_skew <= 0.0 || cfg.shape_skew >= 1.0 {
                return Err(ModMatrixError::InvalidParameter(String::from(
                    "波形偏斜系数须位于 (0.0, 1.0) 开区间内",
                )));
            }
            if !cfg.slew_ms.is_finite()
                || cfg.slew_ms < 0.0
                || !cfg.fade_in_ms.is_finite()
                || cfg.fade_in_ms < 0.0
                || cfg.stepped_levels < 2
            {
                return Err(ModMatrixError::InvalidParameter(String::from(
                    "低频振荡器平滑、淡入时间须非负且阶梯档位至少为 2",
                )));
            }
            if let RetriggerPolicy::BeatGrid(div) = cfg.retrigger {
                let _ = div.beats_per_cycle()?;
            }
            if let RetriggerPolicy::AudioTransient { holdoff_ms, .. } = cfg.retrigger {
                if !holdoff_ms.is_finite() || holdoff_ms < 0.0 {
                    return Err(ModMatrixError::InvalidParameter(String::from(
                        "瞬态重触发防抖时间须为非负有限值",
                    )));
                }
            }
        }
        ModSourceKind::EnvelopeFollower(cfg) => {
            if !cfg.attack_ms.is_finite()
                || cfg.attack_ms <= 0.0
                || !cfg.release_ms.is_finite()
                || cfg.release_ms <= 0.0
                || !cfg.hold_ms.is_finite()
                || cfg.hold_ms < 0.0
                || !cfg.input_gain_db.is_finite()
                || !cfg.threshold_db.is_finite()
                || !cfg.transient_delta_threshold.is_finite()
                || cfg.transient_delta_threshold <= 0.0
            {
                return Err(ModMatrixError::InvalidParameter(String::from(
                    "包络跟随器时间、增益、门限或瞬态跃变参数无效",
                )));
            }
            match cfg.sidechain_filter {
                SidechainFilterBand::FullBand => {}
                SidechainFilterBand::HighPassHz(hz) | SidechainFilterBand::LowPassHz(hz) => {
                    if !hz.is_finite() || !(20.0..=20_000.0).contains(&hz) {
                        return Err(ModMatrixError::InvalidParameter(String::from(
                            "侧链滤波截止频率须位于 20 至 20000 赫兹",
                        )));
                    }
                }
                SidechainFilterBand::BandPass { low_hz, high_hz } => {
                    if !low_hz.is_finite()
                        || !high_hz.is_finite()
                        || low_hz < 20.0
                        || high_hz > 20_000.0
                        || low_hz >= high_hz
                    {
                        return Err(ModMatrixError::InvalidParameter(String::from(
                            "侧链带通滤波上下限频率无效",
                        )));
                    }
                }
            }
        }
        ModSourceKind::SampleAndHold(cfg) => {
            if !cfg.glide_ms.is_finite() || cfg.glide_ms < 0.0 {
                return Err(ModMatrixError::InvalidParameter(String::from(
                    "采样保持滑音时间须为非负有限值",
                )));
            }
            if let RandomDistribution::QuantizedSteps(levels) = cfg.distribution {
                if levels < 2 {
                    return Err(ModMatrixError::InvalidParameter(String::from(
                        "量化随机阶梯档位至少为 2",
                    )));
                }
            }
            if let RandomDistribution::DrunkWalk { max_step } = cfg.distribution {
                if !max_step.is_finite() || max_step <= 0.0 || max_step > 2.0 {
                    return Err(ModMatrixError::InvalidParameter(String::from(
                        "随机游走最大步幅须位于 (0.0, 2.0]",
                    )));
                }
            }
            if let SampleHoldClock::RateMode(mode) = cfg.clock {
                validate_rate_mode(mode)?;
            }
        }
    }
    Ok(())
}

fn validate_rate_mode(mode: LfoRateMode) -> Result<(), ModMatrixError> {
    match mode {
        LfoRateMode::FreeHz(hz) => {
            if !hz.is_finite() || !(MIN_LFO_HZ..=MAX_LFO_HZ).contains(&hz) {
                return Err(ModMatrixError::InvalidParameter(format!(
                    "自由频率 {} 赫兹超出有效范围 [{}, {}]",
                    hz, MIN_LFO_HZ, MAX_LFO_HZ
                )));
            }
            Ok(())
        }
        LfoRateMode::TempoSync(div) => {
            let _ = div.beats_per_cycle()?;
            Ok(())
        }
    }
}

fn validate_target_spec(spec: &ModTargetSpec) -> Result<(), ModMatrixError> {
    if spec.label.trim().is_empty() {
        return Err(ModMatrixError::InvalidParameter(String::from(
            "插件参数目标名称不能为空",
        )));
    }
    if !spec.min_value.is_finite()
        || !spec.max_value.is_finite()
        || !spec.base_value.is_finite()
        || !spec.default_value.is_finite()
        || spec.min_value >= spec.max_value
    {
        return Err(ModMatrixError::InvalidParameter(format!(
            "插件参数目标（轨道 {} 槽位 {} 参数 {}）边界或基准值无效",
            spec.id.track_id, spec.id.plugin_slot, spec.id.param_id
        )));
    }
    if !spec.smoothing_ms.is_finite() || spec.smoothing_ms < 0.0 {
        return Err(ModMatrixError::InvalidParameter(String::from(
            "目标平滑时间须为非负有限值",
        )));
    }
    if let ModSummationMode::BoundedSum { max_total_delta } = spec.summation_mode {
        if !max_total_delta.is_finite() || max_total_delta <= 0.0 {
            return Err(ModMatrixError::InvalidParameter(String::from(
                "总调制偏移上限须为正有限值",
            )));
        }
    }
    Ok(())
}

fn validate_transfer_curve(
    route_id: ModRouteId,
    curve: ModTransferCurve,
) -> Result<(), ModMatrixError> {
    let valid = match curve {
        ModTransferCurve::Linear => true,
        ModTransferCurve::Exponential(p) => p.is_finite() && p > 0.05 && p <= 12.0,
        ModTransferCurve::SCurve(s) => s.is_finite() && s > 0.0 && s <= 16.0,
        ModTransferCurve::Deadzone { radius } => {
            radius.is_finite() && (0.0..0.95).contains(&radius)
        }
        ModTransferCurve::Quantized(steps) => steps >= 2,
    };
    if !valid {
        return Err(ModMatrixError::InvalidParameter(format!(
            "调制路由 {} 的传输曲线参数无效",
            route_id.0
        )));
    }
    Ok(())
}

fn detect_directed_cycles(
    adj: &BTreeMap<ModSourceId, Vec<(ModSourceId, ModRouteId)>>,
) -> Vec<TopologyCycleInfo> {
    let mut color: BTreeMap<ModSourceId, u8> = BTreeMap::new();
    let mut stack_nodes = Vec::new();
    let mut stack_routes = Vec::new();
    let mut seen_sigs: BTreeSet<Vec<u32>> = BTreeSet::new();
    let mut cycles = Vec::new();

    for &start in adj.keys() {
        if color.get(&start).copied() == Some(2) {
            continue;
        }
        dfs_cycles(
            start,
            adj,
            &mut color,
            &mut stack_nodes,
            &mut stack_routes,
            &mut seen_sigs,
            &mut cycles,
        );
    }
    cycles
}

fn dfs_cycles(
    u: ModSourceId,
    adj: &BTreeMap<ModSourceId, Vec<(ModSourceId, ModRouteId)>>,
    color: &mut BTreeMap<ModSourceId, u8>,
    stack_nodes: &mut Vec<ModSourceId>,
    stack_routes: &mut Vec<ModRouteId>,
    seen_sigs: &mut BTreeSet<Vec<u32>>,
    cycles: &mut Vec<TopologyCycleInfo>,
) {
    color.insert(u, 1);
    stack_nodes.push(u);

    if let Some(edges) = adj.get(&u) {
        let mut sorted = edges.clone();
        sorted.sort_by_key(|(v, rid)| (*v, *rid));
        for (v, rid) in sorted {
            let v_color = match color.get(&v) {
                Some(&c) => c,
                None => 0,
            };
            if v_color == 1 {
                if let Some(pos) = stack_nodes.iter().position(|n| *n == v) {
                    let cyc_nodes = stack_nodes[pos..].to_vec();
                    let mut cyc_routes = BTreeSet::new();
                    for &er in &stack_routes[pos..] {
                        if er.0 != 0 {
                            cyc_routes.insert(er);
                        }
                    }
                    if rid.0 != 0 {
                        cyc_routes.insert(rid);
                    }
                    let sig = canonical_cycle_signature(&cyc_nodes);
                    if seen_sigs.insert(sig) {
                        let desc: Vec<String> =
                            cyc_nodes.iter().map(|n| format!("源{}", n.0)).collect();
                        cycles.push(TopologyCycleInfo {
                            nodes: cyc_nodes,
                            route_ids: cyc_routes,
                            description: format!("检测到调制环路：{}", desc.join(" -> ")),
                        });
                    }
                }
            } else if v_color == 0 {
                stack_routes.push(rid);
                dfs_cycles(v, adj, color, stack_nodes, stack_routes, seen_sigs, cycles);
                stack_routes.pop();
            }
        }
    }

    stack_nodes.pop();
    color.insert(u, 2);
}

fn canonical_cycle_signature(nodes: &[ModSourceId]) -> Vec<u32> {
    if nodes.is_empty() {
        return Vec::new();
    }
    let mut min_idx = 0usize;
    for (idx, item) in nodes.iter().enumerate() {
        if item.0 < nodes[min_idx].0 {
            min_idx = idx;
        }
    }
    (0..nodes.len())
        .map(|o| nodes[(min_idx + o) % nodes.len()].0)
        .collect()
}

fn select_feedback_arc_routes(cycles: &[TopologyCycleInfo]) -> BTreeSet<ModRouteId> {
    let mut chosen = BTreeSet::new();
    for cyc in cycles {
        if !cyc.route_ids.iter().any(|rid| chosen.contains(rid)) {
            if let Some(&max_rid) = cyc.route_ids.iter().next_back() {
                chosen.insert(max_rid);
            }
        }
    }
    chosen
}

fn kahn_topological_order(adj: &BTreeMap<ModSourceId, Vec<ModSourceId>>) -> Vec<ModSourceId> {
    let mut indegree: BTreeMap<ModSourceId, usize> = adj.keys().map(|&n| (n, 0)).collect();
    for neighbors in adj.values() {
        for &v in neighbors {
            if let Some(cnt) = indegree.get_mut(&v) {
                *cnt += 1;
            }
        }
    }
    let mut ready: BTreeSet<ModSourceId> = indegree
        .iter()
        .filter_map(|(&n, &d)| if d == 0 { Some(n) } else { None })
        .collect();

    let mut order = Vec::with_capacity(adj.len());
    while let Some(&u) = ready.iter().next() {
        ready.remove(&u);
        order.push(u);
        if let Some(neighbors) = adj.get(&u) {
            for &v in neighbors {
                if let Some(deg) = indegree.get_mut(&v) {
                    if *deg > 0 {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(v);
                        }
                    }
                }
            }
        }
    }
    if order.len() < adj.len() {
        let placed: BTreeSet<ModSourceId> = order.iter().copied().collect();
        for &node in adj.keys() {
            if !placed.contains(&node) {
                order.push(node);
            }
        }
    }
    order
}

fn resolve_effective_beat(base_beat: f64, events: &[TriggerEvent]) -> f64 {
    let mut beat = base_beat;
    for ev in events {
        if let TriggerEvent::TransportJump { new_beat_position } = ev {
            if new_beat_position.is_finite() && *new_beat_position >= 0.0 {
                beat = *new_beat_position;
            }
        }
    }
    beat
}

fn wrap_unit_interval(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let frac = phase - phase.floor();
    if !(0.0..1.0).contains(&frac) {
        0.0
    } else {
        frac
    }
}

fn evaluate_lfo_waveform(waveform: LfoWaveform, phase: f64, skew: f64, stepped_levels: u8) -> f64 {
    let p = wrap_unit_interval(phase);
    let s = skew.clamp(0.05, 0.95);
    match waveform {
        LfoWaveform::Sine => (2.0 * PI * p).sin(),
        LfoWaveform::Triangle => {
            if p < s {
                -1.0 + 2.0 * (p / s)
            } else {
                1.0 - 2.0 * ((p - s) / (1.0 - s))
            }
        }
        LfoWaveform::SawUp => 2.0 * p - 1.0,
        LfoWaveform::SawDown => 1.0 - 2.0 * p,
        LfoWaveform::Square => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        LfoWaveform::Pulse => {
            if p < s {
                1.0
            } else {
                -1.0
            }
        }
        LfoWaveform::ExponentialRise => {
            let k = 4.0 * s + 1.0;
            2.0 * ((p * k).exp_m1() / k.exp_m1()) - 1.0
        }
        LfoWaveform::ExponentialFall => {
            let k = 4.0 * s + 1.0;
            2.0 * (((1.0 - p) * k).exp_m1() / k.exp_m1()) - 1.0
        }
        LfoWaveform::SteppedRamp => {
            let n = f64::from(stepped_levels.max(2));
            let idx = (p * n).floor().min(n - 1.0);
            2.0 * (idx / (n - 1.0)) - 1.0
        }
    }
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (time_ms.max(0.05) * 0.001) * sample_rate_hz;
    (1.0 - (-1.0 / samples).exp()).clamp(0.0, 1.0)
}

fn extract_channel_sample(left: f64, right: f64, mode: ChannelExtractMode) -> f64 {
    match mode {
        ChannelExtractMode::MonoSum | ChannelExtractMode::Mid => 0.5 * (left + right),
        ChannelExtractMode::LeftOnly => left,
        ChannelExtractMode::RightOnly => right,
        ChannelExtractMode::MaxPeak => {
            if left.abs() >= right.abs() {
                left
            } else {
                right
            }
        }
        ChannelExtractMode::Side => 0.5 * (left - right),
    }
}

fn apply_sidechain_filter(
    input: f64,
    band: SidechainFilterBand,
    sr: f64,
    lp_state: &mut f64,
    hp_state: &mut f64,
    prev_input: &mut f64,
) -> f64 {
    match band {
        SidechainFilterBand::FullBand => {
            *prev_input = input;
            input
        }
        SidechainFilterBand::LowPassHz(hz) => {
            let alpha = (1.0 - (-2.0 * PI * hz.clamp(20.0, sr * 0.45) / sr).exp()).clamp(0.0, 1.0);
            *lp_state += alpha * (input - *lp_state);
            *prev_input = input;
            *lp_state
        }
        SidechainFilterBand::HighPassHz(hz) => {
            let rc = 1.0 / (2.0 * PI * hz.clamp(20.0, sr * 0.45));
            let alpha = (rc / (rc + 1.0 / sr)).clamp(0.0, 0.9999);
            let out = alpha * (*hp_state + input - *prev_input);
            *hp_state = out;
            *prev_input = input;
            out
        }
        SidechainFilterBand::BandPass { low_hz, high_hz } => {
            let rc = 1.0 / (2.0 * PI * low_hz.clamp(20.0, sr * 0.45));
            let hp_alpha = (rc / (rc + 1.0 / sr)).clamp(0.0, 0.9999);
            let hp_out = hp_alpha * (*hp_state + input - *prev_input);
            *hp_state = hp_out;
            *prev_input = input;
            let lp_alpha =
                (1.0 - (-2.0 * PI * high_hz.clamp(20.0, sr * 0.45) / sr).exp()).clamp(0.0, 1.0);
            *lp_state += lp_alpha * (hp_out - *lp_state);
            *lp_state
        }
    }
}

fn draw_random_sample(
    prng: &mut SplitMix64State,
    dist: RandomDistribution,
    prev_bipolar: f64,
    step_scale: f64,
) -> f64 {
    match dist {
        RandomDistribution::Uniform => prng.next_unit_f64() * 2.0 - 1.0,
        RandomDistribution::Triangular => prng.next_unit_f64() + prng.next_unit_f64() - 1.0,
        RandomDistribution::BinaryStep => {
            if prng.next_unit_f64() >= 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        RandomDistribution::QuantizedSteps(levels) => {
            let n = f64::from(levels.max(2));
            let bucket = (prng.next_unit_f64() * n).floor().min(n - 1.0);
            (bucket / (n - 1.0)) * 2.0 - 1.0
        }
        RandomDistribution::DrunkWalk { max_step } => {
            let delta = (prng.next_unit_f64() * 2.0 - 1.0) * max_step * step_scale;
            (prev_bipolar + delta).clamp(-1.0, 1.0)
        }
    }
}

fn to_unipolar(raw: f64, src_polarity: SourcePolarity) -> f64 {
    match src_polarity {
        SourcePolarity::Unipolar => raw.clamp(0.0, 1.0),
        SourcePolarity::Bipolar => (raw.clamp(-1.0, 1.0) + 1.0) * 0.5,
    }
}

fn map_polarity_and_curve(
    raw: f64,
    src_polarity: SourcePolarity,
    route_polarity: RoutePolarity,
    curve: ModTransferCurve,
) -> f64 {
    let aligned = match (src_polarity, route_polarity) {
        (SourcePolarity::Unipolar, RoutePolarity::Unipolar) => raw.clamp(0.0, 1.0),
        (SourcePolarity::Bipolar, RoutePolarity::Unipolar) => (raw.clamp(-1.0, 1.0) + 1.0) * 0.5,
        (SourcePolarity::Unipolar, RoutePolarity::Bipolar) => raw.clamp(0.0, 1.0) * 2.0 - 1.0,
        (SourcePolarity::Bipolar, RoutePolarity::Bipolar) => raw.clamp(-1.0, 1.0),
    };
    match curve {
        ModTransferCurve::Linear => aligned,
        ModTransferCurve::Exponential(p) => match route_polarity {
            RoutePolarity::Unipolar => aligned.clamp(0.0, 1.0).powf(p),
            RoutePolarity::Bipolar => aligned.signum() * aligned.abs().clamp(0.0, 1.0).powf(p),
        },
        ModTransferCurve::SCurve(s) => match route_polarity {
            RoutePolarity::Unipolar => {
                let norm = ((aligned.clamp(0.0, 1.0) - 0.5) * 2.0 * s).tanh() / s.tanh();
                (norm + 1.0) * 0.5
            }
            RoutePolarity::Bipolar => (aligned.clamp(-1.0, 1.0) * s).tanh() / s.tanh(),
        },
        ModTransferCurve::Deadzone { radius } => {
            let mag = aligned.abs();
            if mag <= radius {
                0.0
            } else {
                aligned.signum() * ((mag - radius) / (1.0 - radius)).clamp(0.0, 1.0)
            }
        }
        ModTransferCurve::Quantized(steps) => {
            let n = f64::from(steps.max(2) - 1);
            match route_polarity {
                RoutePolarity::Unipolar => (aligned.clamp(0.0, 1.0) * n).round() / n,
                RoutePolarity::Bipolar => {
                    let q = (((aligned.clamp(-1.0, 1.0) + 1.0) * 0.5) * n).round() / n;
                    q * 2.0 - 1.0
                }
            }
        }
    }
}

fn compute_scaled_delta(
    shaped: f64,
    effective_depth: f64,
    span: f64,
    scaling: ParamScaling,
) -> f64 {
    let raw_norm = shaped * effective_depth;
    match scaling {
        ParamScaling::Logarithmic => {
            raw_norm.signum() * ((1.0 + 3.0 * raw_norm.abs()).ln() / 4.0_f64.ln()) * span
        }
        ParamScaling::Linear | ParamScaling::Semitone | ParamScaling::Decibel => raw_norm * span,
    }
}

fn combine_deltas(contributions: &[RouteContribution], mode: ModSummationMode) -> f64 {
    if contributions.is_empty() {
        return 0.0;
    }
    match mode {
        ModSummationMode::Additive => contributions.iter().map(|c| c.delta).sum(),
        ModSummationMode::Average => {
            contributions.iter().map(|c| c.delta).sum::<f64>() / (contributions.len() as f64)
        }
        ModSummationMode::MaxAbs => {
            let mut winner = 0.0_f64;
            for c in contributions {
                if c.delta.abs() > winner.abs() {
                    winner = c.delta;
                }
            }
            winner
        }
        ModSummationMode::BoundedSum { max_total_delta } => contributions
            .iter()
            .map(|c| c.delta)
            .sum::<f64>()
            .clamp(-max_total_delta, max_total_delta),
    }
}

fn apply_target_clamp(
    value: f64,
    min_value: f64,
    max_value: f64,
    policy: TargetClampPolicy,
) -> (f64, bool) {
    let out_of_range = value < min_value || value > max_value;
    match policy {
        TargetClampPolicy::HardClamp => (value.clamp(min_value, max_value), out_of_range),
        TargetClampPolicy::SoftClipTanh => {
            let center = 0.5 * (min_value + max_value);
            let half = 0.5 * (max_value - min_value);
            (
                (center + half * ((value - center) / half).tanh()).clamp(min_value, max_value),
                out_of_range,
            )
        }
        TargetClampPolicy::FoldBack => {
            if !out_of_range {
                return (value, false);
            }
            let span = max_value - min_value;
            let shifted = (value - min_value).rem_euclid(2.0 * span);
            let folded = if shifted <= span {
                min_value + shifted
            } else {
                max_value - (shifted - span)
            };
            (folded.clamp(min_value, max_value), true)
        }
        TargetClampPolicy::WrapAround => {
            if !out_of_range {
                return (value, false);
            }
            let span = max_value - min_value;
            (
                (min_value + (value - min_value).rem_euclid(span)).clamp(min_value, max_value),
                true,
            )
        }
    }
}

fn sanitize_finite(value: f64, counter: &mut u64) -> f64 {
    if value.is_finite() {
        value
    } else {
        *counter = counter.saturating_add(1);
        0.0
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn compute_block_fingerprint(
    sample_position: u64,
    source_outputs: &BTreeMap<ModSourceId, f64>,
    target_outputs: &BTreeMap<ModTargetId, ModulatedTargetOutput>,
    retriggers: &[RetriggerRecord],
) -> u64 {
    let mut hash = FNV1A_OFFSET;
    fnv1a_update(&mut hash, &sample_position.to_le_bytes());
    for (sid, val) in source_outputs {
        fnv1a_update(&mut hash, &sid.0.to_le_bytes());
        fnv1a_update(
            &mut hash,
            &((val * 1_000_000.0).round() as i64).to_le_bytes(),
        );
    }
    for (tid, out) in target_outputs {
        fnv1a_update(&mut hash, &tid.track_id.to_le_bytes());
        fnv1a_update(&mut hash, &tid.plugin_slot.to_le_bytes());
        fnv1a_update(&mut hash, &tid.param_id.to_le_bytes());
        fnv1a_update(
            &mut hash,
            &((out.final_value * 1_000_000.0).round() as i64).to_le_bytes(),
        );
    }
    fnv1a_update(&mut hash, &(retriggers.len() as u64).to_le_bytes());
    hash
}

#[cfg(test)]
mod tests;
