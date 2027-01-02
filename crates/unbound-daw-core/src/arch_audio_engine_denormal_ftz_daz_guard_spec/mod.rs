use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const DEFAULT_ANTI_DENORMAL_OFFSET: f64 = 1.0e-20;
const MAX_ANTI_DENORMAL_OFFSET: f64 = 1.0e-12;
const DEFAULT_OVERLOAD_CEILING_DBFS: f64 = 24.0;
const MAX_OVERLOAD_CEILING_DBFS: f64 = 60.0;
const DEFAULT_MUTE_HOLD_FRAMES: u32 = 128;
const DEFAULT_RECOVERY_RAMP_FRAMES: u32 = 256;
const MIN_DBFS_FLOOR: f64 = -300.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardSpecError {
    InvalidSampleRate,
    InvalidSubnormalThreshold,
    InvalidAntiDenormalOffset,
    InvalidOverloadCeilingDbfs,
    InvalidRecoveryRampFrames,
    EmptyPluginNodeId,
    EmptyAudioBlock,
    ChannelBufferMismatch,
    UnknownPluginNode(String),
}

impl fmt::Display for GuardSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                write!(f, "采样率必须为有限正数且位于八千至七十六万八千赫兹之间")
            }
            Self::InvalidSubnormalThreshold => {
                write!(f, "亚正规数刷零阈值必须为有限非负数")
            }
            Self::InvalidAntiDenormalOffset => {
                write!(f, "反非正规交替偏置幅值必须为有限非负数且不得超过安全上限")
            }
            Self::InvalidOverloadCeilingDbfs => {
                write!(f, "过载熔断上限分贝值必须为有限正数且不得超过六十")
            }
            Self::InvalidRecoveryRampFrames => {
                write!(f, "自动静音恢复斜坡帧数必须大于零")
            }
            Self::EmptyPluginNodeId => {
                write!(f, "插件节点标识不能为空或纯空白字符")
            }
            Self::EmptyAudioBlock => {
                write!(f, "音频处理块不能不包含任何声道")
            }
            Self::ChannelBufferMismatch => {
                write!(f, "多声道音频缓冲区帧数不一致")
            }
            Self::UnknownPluginNode(node_id) => {
                write!(f, "未注册的插件节点标识：{}", node_id)
            }
        }
    }
}

impl Error for GuardSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FloatPrecision {
    F32,
    F64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SubnormalClassification {
    Normal,
    Zero,
    Subnormal,
    Infinite,
    NotANumber,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FtzDazMode {
    Off,
    SoftFlushToZero,
    StrictThresholdFlush,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FtzDazPolicy {
    pub mode: FtzDazMode,
    pub f32_flush_threshold: f32,
    pub f64_flush_threshold: f64,
    pub normalize_negative_zero: bool,
}

impl Default for FtzDazPolicy {
    fn default() -> Self {
        Self {
            mode: FtzDazMode::SoftFlushToZero,
            f32_flush_threshold: f32::MIN_POSITIVE,
            f64_flush_threshold: f64::MIN_POSITIVE,
            normalize_negative_zero: true,
        }
    }
}

impl FtzDazPolicy {
    pub fn validate(&self) -> Result<(), GuardSpecError> {
        if !self.f32_flush_threshold.is_finite() || self.f32_flush_threshold < 0.0 {
            return Err(GuardSpecError::InvalidSubnormalThreshold);
        }
        if !self.f64_flush_threshold.is_finite() || self.f64_flush_threshold < 0.0 {
            return Err(GuardSpecError::InvalidSubnormalThreshold);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AntiDenormalConfig {
    pub enabled: bool,
    pub amplitude: f64,
    pub alternate_polarity: bool,
    pub quiet_floor_threshold: Option<f64>,
}

impl Default for AntiDenormalConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            amplitude: DEFAULT_ANTI_DENORMAL_OFFSET,
            alternate_polarity: true,
            quiet_floor_threshold: None,
        }
    }
}

impl AntiDenormalConfig {
    pub fn validate(&self) -> Result<(), GuardSpecError> {
        if !self.amplitude.is_finite()
            || self.amplitude < 0.0
            || self.amplitude > MAX_ANTI_DENORMAL_OFFSET
        {
            return Err(GuardSpecError::InvalidAntiDenormalOffset);
        }
        if let Some(floor) = self.quiet_floor_threshold
            && (!floor.is_finite() || floor < 0.0)
        {
            return Err(GuardSpecError::InvalidSubnormalThreshold);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverloadAction {
    HardMuteGate,
    SoftClipAndWarn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RampCurve {
    Linear,
    CosineSCurve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerProtectionConfig {
    pub overload_ceiling_dbfs: f64,
    pub overload_action: OverloadAction,
    pub mute_hold_frames: u32,
    pub recovery_ramp_frames: u32,
    pub ramp_curve: RampCurve,
    pub retrigger_on_fault_during_recovery: bool,
}

impl Default for SpeakerProtectionConfig {
    fn default() -> Self {
        Self {
            overload_ceiling_dbfs: DEFAULT_OVERLOAD_CEILING_DBFS,
            overload_action: OverloadAction::HardMuteGate,
            mute_hold_frames: DEFAULT_MUTE_HOLD_FRAMES,
            recovery_ramp_frames: DEFAULT_RECOVERY_RAMP_FRAMES,
            ramp_curve: RampCurve::CosineSCurve,
            retrigger_on_fault_during_recovery: true,
        }
    }
}

impl SpeakerProtectionConfig {
    pub fn validate(&self) -> Result<(), GuardSpecError> {
        if !self.overload_ceiling_dbfs.is_finite()
            || self.overload_ceiling_dbfs <= 0.0
            || self.overload_ceiling_dbfs > MAX_OVERLOAD_CEILING_DBFS
        {
            return Err(GuardSpecError::InvalidOverloadCeilingDbfs);
        }
        if self.recovery_ramp_frames == 0 {
            return Err(GuardSpecError::InvalidRecoveryRampFrames);
        }
        Ok(())
    }

    pub fn overload_linear_ceiling(&self) -> f64 {
        dbfs_to_linear(self.overload_ceiling_dbfs)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioEngineGuardConfig {
    pub sample_rate_hz: f64,
    pub ftz_daz: FtzDazPolicy,
    pub anti_denormal: AntiDenormalConfig,
    pub speaker_protection: SpeakerProtectionConfig,
}

impl Default for AudioEngineGuardConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            ftz_daz: FtzDazPolicy::default(),
            anti_denormal: AntiDenormalConfig::default(),
            speaker_protection: SpeakerProtectionConfig::default(),
        }
    }
}

impl AudioEngineGuardConfig {
    pub fn validate(&self) -> Result<(), GuardSpecError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(GuardSpecError::InvalidSampleRate);
        }
        self.ftz_daz.validate()?;
        self.anti_denormal.validate()?;
        self.speaker_protection.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FaultKind {
    SubnormalFlushed,
    NanDetected,
    InfDetected,
    OverloadSpike,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GatePhase {
    PassThrough,
    HardMuted {
        remaining_hold_frames: u32,
    },
    Recovering {
        completed_frames: u32,
        total_frames: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginNodeTelemetry {
    pub node_id: String,
    pub processed_blocks: u64,
    pub processed_frames: u64,
    pub subnormal_flushed_samples: u64,
    pub anti_denormal_injected_samples: u64,
    pub nan_fault_samples: u64,
    pub inf_fault_samples: u64,
    pub overload_spike_samples: u64,
    pub hard_mute_triggers: u64,
    pub completed_recoveries: u64,
    pub peak_linear_observed: f64,
    pub peak_dbfs_observed: f64,
    pub last_fault: Option<FaultKind>,
    pub fault_counts: BTreeMap<FaultKind, u64>,
}

impl PluginNodeTelemetry {
    fn new(node_id: String) -> Self {
        Self {
            node_id,
            processed_blocks: 0,
            processed_frames: 0,
            subnormal_flushed_samples: 0,
            anti_denormal_injected_samples: 0,
            nan_fault_samples: 0,
            inf_fault_samples: 0,
            overload_spike_samples: 0,
            hard_mute_triggers: 0,
            completed_recoveries: 0,
            peak_linear_observed: 0.0,
            peak_dbfs_observed: MIN_DBFS_FLOOR,
            last_fault: None,
            fault_counts: BTreeMap::new(),
        }
    }

    fn record_fault(&mut self, kind: FaultKind, count: u64) {
        if count == 0 {
            return;
        }
        let entry = self.fault_counts.entry(kind).or_insert(0);
        *entry = entry.saturating_add(count);
        self.last_fault = Some(kind);
    }

    fn observe_peak(&mut self, abs_linear: f64) {
        if abs_linear.is_finite() && abs_linear > self.peak_linear_observed {
            self.peak_linear_observed = abs_linear;
            self.peak_dbfs_observed = linear_to_dbfs(abs_linear);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockGuardOutcome {
    pub node_id: String,
    pub precision: FloatPrecision,
    pub frames_processed: usize,
    pub channels_processed: usize,
    pub subnormals_flushed: u64,
    pub anti_denormal_injections: u64,
    pub nan_intercepted: u64,
    pub inf_intercepted: u64,
    pub overload_spikes_intercepted: u64,
    pub mute_triggered: bool,
    pub gate_phase_after: GatePhase,
    pub max_output_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioEngineGuardTelemetryReport {
    pub total_nodes: usize,
    pub faulted_nodes: BTreeSet<String>,
    pub currently_muted_nodes: BTreeSet<String>,
    pub total_subnormals_flushed: u64,
    pub total_anti_denormal_injections: u64,
    pub total_nan_faults: u64,
    pub total_inf_faults: u64,
    pub total_overload_spikes: u64,
    pub total_hard_mute_triggers: u64,
    pub per_node: BTreeMap<String, PluginNodeTelemetry>,
}

#[derive(Debug, Clone)]
struct PluginNodeGuardState {
    gate_phase: GatePhase,
    anti_denormal_positive_phase: bool,
    telemetry: PluginNodeTelemetry,
}

impl PluginNodeGuardState {
    fn new(node_id: String) -> Self {
        Self {
            gate_phase: GatePhase::PassThrough,
            anti_denormal_positive_phase: true,
            telemetry: PluginNodeTelemetry::new(node_id),
        }
    }

    fn next_anti_denormal_offset(&mut self, config: &AntiDenormalConfig) -> f64 {
        let magnitude = config.amplitude;
        let offset = if self.anti_denormal_positive_phase {
            magnitude
        } else {
            -magnitude
        };
        if config.alternate_polarity {
            self.anti_denormal_positive_phase = !self.anti_denormal_positive_phase;
        }
        offset
    }
}

pub fn dbfs_to_linear(dbfs: f64) -> f64 {
    if !dbfs.is_finite() {
        return 0.0;
    }
    10.0_f64.powf(dbfs / 20.0)
}

pub fn linear_to_dbfs(amplitude: f64) -> f64 {
    if !amplitude.is_finite() || amplitude <= 0.0 {
        return MIN_DBFS_FLOOR;
    }
    let db = 20.0 * amplitude.log10();
    if db < MIN_DBFS_FLOOR {
        MIN_DBFS_FLOOR
    } else {
        db
    }
}

pub fn classify_f32(sample: f32) -> SubnormalClassification {
    if sample.is_nan() {
        SubnormalClassification::NotANumber
    } else if sample.is_infinite() {
        SubnormalClassification::Infinite
    } else if sample == 0.0 {
        SubnormalClassification::Zero
    } else if sample.is_subnormal() {
        SubnormalClassification::Subnormal
    } else {
        SubnormalClassification::Normal
    }
}

pub fn classify_f64(sample: f64) -> SubnormalClassification {
    if sample.is_nan() {
        SubnormalClassification::NotANumber
    } else if sample.is_infinite() {
        SubnormalClassification::Infinite
    } else if sample == 0.0 {
        SubnormalClassification::Zero
    } else if sample.is_subnormal() {
        SubnormalClassification::Subnormal
    } else {
        SubnormalClassification::Normal
    }
}

pub fn flush_subnormal_f32(sample: f32, policy: &FtzDazPolicy) -> (f32, bool) {
    if !sample.is_finite() {
        return (sample, false);
    }
    if sample == 0.0 {
        let zero = if policy.normalize_negative_zero {
            0.0_f32
        } else {
            sample
        };
        return (zero, false);
    }
    let should_flush = match policy.mode {
        FtzDazMode::Off => false,
        FtzDazMode::SoftFlushToZero => sample.is_subnormal(),
        FtzDazMode::StrictThresholdFlush => {
            sample.is_subnormal() || sample.abs() < policy.f32_flush_threshold
        }
    };
    if should_flush {
        (0.0_f32, true)
    } else {
        (sample, false)
    }
}

pub fn flush_subnormal_f64(sample: f64, policy: &FtzDazPolicy) -> (f64, bool) {
    if !sample.is_finite() {
        return (sample, false);
    }
    if sample == 0.0 {
        let zero = if policy.normalize_negative_zero {
            0.0_f64
        } else {
            sample
        };
        return (zero, false);
    }
    let should_flush = match policy.mode {
        FtzDazMode::Off => false,
        FtzDazMode::SoftFlushToZero => sample.is_subnormal(),
        FtzDazMode::StrictThresholdFlush => {
            sample.is_subnormal() || sample.abs() < policy.f64_flush_threshold
        }
    };
    if should_flush {
        (0.0_f64, true)
    } else {
        (sample, false)
    }
}

pub fn evaluate_ramp_gain(completed_frames: u32, total_frames: u32, curve: RampCurve) -> f64 {
    if total_frames == 0 {
        return 1.0;
    }
    let ratio = (f64::from(completed_frames) / f64::from(total_frames)).clamp(0.0, 1.0);
    match curve {
        RampCurve::Linear => ratio,
        RampCurve::CosineSCurve => 0.5 * (1.0 - (PI * ratio).cos()),
    }
}

#[derive(Debug, Clone)]
pub struct AudioEngineDenormalGuard {
    config: AudioEngineGuardConfig,
    nodes: BTreeMap<String, PluginNodeGuardState>,
}

impl AudioEngineDenormalGuard {
    pub fn new(config: AudioEngineGuardConfig) -> Result<Self, GuardSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            nodes: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &AudioEngineGuardConfig {
        &self.config
    }

    pub fn register_node(&mut self, node_id: impl Into<String>) -> Result<(), GuardSpecError> {
        let id = node_id.into();
        if id.trim().is_empty() {
            return Err(GuardSpecError::EmptyPluginNodeId);
        }
        self.nodes
            .entry(id.clone())
            .or_insert_with(|| PluginNodeGuardState::new(id));
        Ok(())
    }

    pub fn node_gate_phase(&self, node_id: &str) -> Result<GatePhase, GuardSpecError> {
        let state = self
            .nodes
            .get(node_id)
            .ok_or_else(|| GuardSpecError::UnknownPluginNode(node_id.to_string()))?;
        Ok(state.gate_phase)
    }

    pub fn node_telemetry(&self, node_id: &str) -> Result<&PluginNodeTelemetry, GuardSpecError> {
        let state = self
            .nodes
            .get(node_id)
            .ok_or_else(|| GuardSpecError::UnknownPluginNode(node_id.to_string()))?;
        Ok(&state.telemetry)
    }

    pub fn reset_node(&mut self, node_id: &str) -> Result<(), GuardSpecError> {
        let state = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| GuardSpecError::UnknownPluginNode(node_id.to_string()))?;
        state.gate_phase = GatePhase::PassThrough;
        state.anti_denormal_positive_phase = true;
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        node_id: &str,
        channels: &mut [&mut [f32]],
    ) -> Result<BlockGuardOutcome, GuardSpecError> {
        let frame_count = validate_channel_slices_f32(channels)?;
        let config = self.config;
        let state = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| GuardSpecError::UnknownPluginNode(node_id.to_string()))?;

        let ceiling = config.speaker_protection.overload_linear_ceiling();
        let ceiling_f32 = ceiling as f32;

        let mut subnormals_flushed: u64 = 0;
        let mut anti_denormal_injections: u64 = 0;
        let mut nan_intercepted: u64 = 0;
        let mut inf_intercepted: u64 = 0;
        let mut overload_spikes_intercepted: u64 = 0;
        let mut mute_triggered = false;
        let mut max_output_linear: f64 = 0.0;

        for frame_idx in 0..frame_count {
            let mut frame_force_mute = false;
            let frame_offset =
                if config.anti_denormal.enabled && config.anti_denormal.amplitude > 0.0 {
                    Some(state.next_anti_denormal_offset(&config.anti_denormal) as f32)
                } else {
                    None
                };

            for channel in channels.iter_mut() {
                let raw = channel[frame_idx];
                match classify_f32(raw) {
                    SubnormalClassification::NotANumber => {
                        nan_intercepted = nan_intercepted.saturating_add(1);
                        frame_force_mute = true;
                        channel[frame_idx] = 0.0;
                    }
                    SubnormalClassification::Infinite => {
                        inf_intercepted = inf_intercepted.saturating_add(1);
                        frame_force_mute = true;
                        channel[frame_idx] = 0.0;
                    }
                    SubnormalClassification::Normal
                    | SubnormalClassification::Zero
                    | SubnormalClassification::Subnormal => {
                        let abs_f64 = f64::from(raw.abs());
                        state.telemetry.observe_peak(abs_f64);

                        let (mut cleaned, flushed) = flush_subnormal_f32(raw, &config.ftz_daz);
                        if flushed {
                            subnormals_flushed = subnormals_flushed.saturating_add(1);
                        }

                        if abs_f64 > ceiling {
                            overload_spikes_intercepted =
                                overload_spikes_intercepted.saturating_add(1);
                            match config.speaker_protection.overload_action {
                                OverloadAction::HardMuteGate => {
                                    frame_force_mute = true;
                                }
                                OverloadAction::SoftClipAndWarn => {
                                    cleaned = cleaned.clamp(-ceiling_f32, ceiling_f32);
                                }
                            }
                        }

                        if !frame_force_mute
                            && let Some(offset) = frame_offset
                            && should_inject_offset(f64::from(cleaned.abs()), &config.anti_denormal)
                        {
                            cleaned += offset;
                            anti_denormal_injections = anti_denormal_injections.saturating_add(1);
                        }

                        channel[frame_idx] = cleaned;
                    }
                }
            }

            let (gain, triggered_now) =
                advance_gate_phase(state, &config.speaker_protection, frame_force_mute);
            if triggered_now {
                mute_triggered = true;
            }
            let gain_f32 = gain as f32;

            for channel in channels.iter_mut() {
                let output = if gain == 0.0 {
                    0.0_f32
                } else {
                    let scaled = channel[frame_idx] * gain_f32;
                    let (final_sample, post_flushed) = flush_subnormal_f32(scaled, &config.ftz_daz);
                    if post_flushed {
                        subnormals_flushed = subnormals_flushed.saturating_add(1);
                    }
                    final_sample
                };
                channel[frame_idx] = output;
                let out_abs = f64::from(output.abs());
                if out_abs > max_output_linear {
                    max_output_linear = out_abs;
                }
            }
        }

        record_block_telemetry(
            state,
            frame_count,
            subnormals_flushed,
            anti_denormal_injections,
            nan_intercepted,
            inf_intercepted,
            overload_spikes_intercepted,
        );

        Ok(BlockGuardOutcome {
            node_id: node_id.to_string(),
            precision: FloatPrecision::F32,
            frames_processed: frame_count,
            channels_processed: channels.len(),
            subnormals_flushed,
            anti_denormal_injections,
            nan_intercepted,
            inf_intercepted,
            overload_spikes_intercepted,
            mute_triggered,
            gate_phase_after: state.gate_phase,
            max_output_linear,
        })
    }

    pub fn process_block_f64(
        &mut self,
        node_id: &str,
        channels: &mut [&mut [f64]],
    ) -> Result<BlockGuardOutcome, GuardSpecError> {
        let frame_count = validate_channel_slices_f64(channels)?;
        let config = self.config;
        let state = self
            .nodes
            .get_mut(node_id)
            .ok_or_else(|| GuardSpecError::UnknownPluginNode(node_id.to_string()))?;

        let ceiling = config.speaker_protection.overload_linear_ceiling();

        let mut subnormals_flushed: u64 = 0;
        let mut anti_denormal_injections: u64 = 0;
        let mut nan_intercepted: u64 = 0;
        let mut inf_intercepted: u64 = 0;
        let mut overload_spikes_intercepted: u64 = 0;
        let mut mute_triggered = false;
        let mut max_output_linear: f64 = 0.0;

        for frame_idx in 0..frame_count {
            let mut frame_force_mute = false;
            let frame_offset =
                if config.anti_denormal.enabled && config.anti_denormal.amplitude > 0.0 {
                    Some(state.next_anti_denormal_offset(&config.anti_denormal))
                } else {
                    None
                };

            for channel in channels.iter_mut() {
                let raw = channel[frame_idx];
                match classify_f64(raw) {
                    SubnormalClassification::NotANumber => {
                        nan_intercepted = nan_intercepted.saturating_add(1);
                        frame_force_mute = true;
                        channel[frame_idx] = 0.0;
                    }
                    SubnormalClassification::Infinite => {
                        inf_intercepted = inf_intercepted.saturating_add(1);
                        frame_force_mute = true;
                        channel[frame_idx] = 0.0;
                    }
                    SubnormalClassification::Normal
                    | SubnormalClassification::Zero
                    | SubnormalClassification::Subnormal => {
                        let abs_f64 = raw.abs();
                        state.telemetry.observe_peak(abs_f64);

                        let (mut cleaned, flushed) = flush_subnormal_f64(raw, &config.ftz_daz);
                        if flushed {
                            subnormals_flushed = subnormals_flushed.saturating_add(1);
                        }

                        if abs_f64 > ceiling {
                            overload_spikes_intercepted =
                                overload_spikes_intercepted.saturating_add(1);
                            match config.speaker_protection.overload_action {
                                OverloadAction::HardMuteGate => {
                                    frame_force_mute = true;
                                }
                                OverloadAction::SoftClipAndWarn => {
                                    cleaned = cleaned.clamp(-ceiling, ceiling);
                                }
                            }
                        }

                        if !frame_force_mute
                            && let Some(offset) = frame_offset
                            && should_inject_offset(cleaned.abs(), &config.anti_denormal)
                        {
                            cleaned += offset;
                            anti_denormal_injections = anti_denormal_injections.saturating_add(1);
                        }

                        channel[frame_idx] = cleaned;
                    }
                }
            }

            let (gain, triggered_now) =
                advance_gate_phase(state, &config.speaker_protection, frame_force_mute);
            if triggered_now {
                mute_triggered = true;
            }

            for channel in channels.iter_mut() {
                let output = if gain == 0.0 {
                    0.0_f64
                } else {
                    let scaled = channel[frame_idx] * gain;
                    let (final_sample, post_flushed) = flush_subnormal_f64(scaled, &config.ftz_daz);
                    if post_flushed {
                        subnormals_flushed = subnormals_flushed.saturating_add(1);
                    }
                    final_sample
                };
                channel[frame_idx] = output;
                let out_abs = output.abs();
                if out_abs > max_output_linear {
                    max_output_linear = out_abs;
                }
            }
        }

        record_block_telemetry(
            state,
            frame_count,
            subnormals_flushed,
            anti_denormal_injections,
            nan_intercepted,
            inf_intercepted,
            overload_spikes_intercepted,
        );

        Ok(BlockGuardOutcome {
            node_id: node_id.to_string(),
            precision: FloatPrecision::F64,
            frames_processed: frame_count,
            channels_processed: channels.len(),
            subnormals_flushed,
            anti_denormal_injections,
            nan_intercepted,
            inf_intercepted,
            overload_spikes_intercepted,
            mute_triggered,
            gate_phase_after: state.gate_phase,
            max_output_linear,
        })
    }

    pub fn build_telemetry_report(&self) -> AudioEngineGuardTelemetryReport {
        let mut faulted_nodes = BTreeSet::new();
        let mut currently_muted_nodes = BTreeSet::new();
        let mut total_subnormals_flushed: u64 = 0;
        let mut total_anti_denormal_injections: u64 = 0;
        let mut total_nan_faults: u64 = 0;
        let mut total_inf_faults: u64 = 0;
        let mut total_overload_spikes: u64 = 0;
        let mut total_hard_mute_triggers: u64 = 0;
        let mut per_node = BTreeMap::new();

        for (node_id, state) in &self.nodes {
            let t = &state.telemetry;
            total_subnormals_flushed =
                total_subnormals_flushed.saturating_add(t.subnormal_flushed_samples);
            total_anti_denormal_injections =
                total_anti_denormal_injections.saturating_add(t.anti_denormal_injected_samples);
            total_nan_faults = total_nan_faults.saturating_add(t.nan_fault_samples);
            total_inf_faults = total_inf_faults.saturating_add(t.inf_fault_samples);
            total_overload_spikes = total_overload_spikes.saturating_add(t.overload_spike_samples);
            total_hard_mute_triggers =
                total_hard_mute_triggers.saturating_add(t.hard_mute_triggers);

            if t.nan_fault_samples > 0
                || t.inf_fault_samples > 0
                || t.overload_spike_samples > 0
                || t.subnormal_flushed_samples > 0
            {
                faulted_nodes.insert(node_id.clone());
            }

            if matches!(state.gate_phase, GatePhase::HardMuted { .. }) {
                currently_muted_nodes.insert(node_id.clone());
            }

            per_node.insert(node_id.clone(), t.clone());
        }

        AudioEngineGuardTelemetryReport {
            total_nodes: self.nodes.len(),
            faulted_nodes,
            currently_muted_nodes,
            total_subnormals_flushed,
            total_anti_denormal_injections,
            total_nan_faults,
            total_inf_faults,
            total_overload_spikes,
            total_hard_mute_triggers,
            per_node,
        }
    }
}

fn validate_channel_slices_f32(channels: &[&mut [f32]]) -> Result<usize, GuardSpecError> {
    let Some(first) = channels.first() else {
        return Err(GuardSpecError::EmptyAudioBlock);
    };
    let frame_count = first.len();
    for channel in channels.iter().skip(1) {
        if channel.len() != frame_count {
            return Err(GuardSpecError::ChannelBufferMismatch);
        }
    }
    Ok(frame_count)
}

fn validate_channel_slices_f64(channels: &[&mut [f64]]) -> Result<usize, GuardSpecError> {
    let Some(first) = channels.first() else {
        return Err(GuardSpecError::EmptyAudioBlock);
    };
    let frame_count = first.len();
    for channel in channels.iter().skip(1) {
        if channel.len() != frame_count {
            return Err(GuardSpecError::ChannelBufferMismatch);
        }
    }
    Ok(frame_count)
}

fn should_inject_offset(abs_sample: f64, config: &AntiDenormalConfig) -> bool {
    match config.quiet_floor_threshold {
        None => true,
        Some(threshold) => abs_sample <= threshold,
    }
}

fn advance_gate_phase(
    state: &mut PluginNodeGuardState,
    config: &SpeakerProtectionConfig,
    frame_force_mute: bool,
) -> (f64, bool) {
    if frame_force_mute {
        let should_trigger = match state.gate_phase {
            GatePhase::PassThrough => true,
            GatePhase::HardMuted { .. } => false,
            GatePhase::Recovering { .. } => config.retrigger_on_fault_during_recovery,
        };
        if should_trigger {
            state.telemetry.hard_mute_triggers =
                state.telemetry.hard_mute_triggers.saturating_add(1);
        }
        if matches!(state.gate_phase, GatePhase::Recovering { .. })
            && !config.retrigger_on_fault_during_recovery
        {
            return (0.0, false);
        }
        state.gate_phase = GatePhase::HardMuted {
            remaining_hold_frames: config.mute_hold_frames,
        };
        return (0.0, should_trigger);
    }

    match state.gate_phase {
        GatePhase::PassThrough => (1.0, false),
        GatePhase::HardMuted {
            remaining_hold_frames,
        } => {
            if remaining_hold_frames > 0 {
                state.gate_phase = GatePhase::HardMuted {
                    remaining_hold_frames: remaining_hold_frames - 1,
                };
                (0.0, false)
            } else {
                let total = config.recovery_ramp_frames;
                let completed = 1;
                let gain = evaluate_ramp_gain(completed, total, config.ramp_curve);
                if completed >= total {
                    state.gate_phase = GatePhase::PassThrough;
                    state.telemetry.completed_recoveries =
                        state.telemetry.completed_recoveries.saturating_add(1);
                    (1.0, false)
                } else {
                    state.gate_phase = GatePhase::Recovering {
                        completed_frames: completed,
                        total_frames: total,
                    };
                    (gain, false)
                }
            }
        }
        GatePhase::Recovering {
            completed_frames,
            total_frames,
        } => {
            let next_completed = completed_frames.saturating_add(1);
            if next_completed >= total_frames {
                state.gate_phase = GatePhase::PassThrough;
                state.telemetry.completed_recoveries =
                    state.telemetry.completed_recoveries.saturating_add(1);
                (1.0, false)
            } else {
                state.gate_phase = GatePhase::Recovering {
                    completed_frames: next_completed,
                    total_frames,
                };
                let gain = evaluate_ramp_gain(next_completed, total_frames, config.ramp_curve);
                (gain, false)
            }
        }
    }
}

fn record_block_telemetry(
    state: &mut PluginNodeGuardState,
    frame_count: usize,
    subnormals_flushed: u64,
    anti_denormal_injections: u64,
    nan_intercepted: u64,
    inf_intercepted: u64,
    overload_spikes_intercepted: u64,
) {
    state.telemetry.processed_blocks = state.telemetry.processed_blocks.saturating_add(1);
    state.telemetry.processed_frames = state
        .telemetry
        .processed_frames
        .saturating_add(frame_count as u64);
    state.telemetry.subnormal_flushed_samples = state
        .telemetry
        .subnormal_flushed_samples
        .saturating_add(subnormals_flushed);
    state.telemetry.anti_denormal_injected_samples = state
        .telemetry
        .anti_denormal_injected_samples
        .saturating_add(anti_denormal_injections);
    state.telemetry.nan_fault_samples = state
        .telemetry
        .nan_fault_samples
        .saturating_add(nan_intercepted);
    state.telemetry.inf_fault_samples = state
        .telemetry
        .inf_fault_samples
        .saturating_add(inf_intercepted);
    state.telemetry.overload_spike_samples = state
        .telemetry
        .overload_spike_samples
        .saturating_add(overload_spikes_intercepted);

    state
        .telemetry
        .record_fault(FaultKind::SubnormalFlushed, subnormals_flushed);
    state
        .telemetry
        .record_fault(FaultKind::NanDetected, nan_intercepted);
    state
        .telemetry
        .record_fault(FaultKind::InfDetected, inf_intercepted);
    state
        .telemetry
        .record_fault(FaultKind::OverloadSpike, overload_spikes_intercepted);
}

#[cfg(test)]
mod tests;
