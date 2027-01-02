use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{Display, Formatter, Result as FmtResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DummyClipInputBypassMode {
    ForceMonitorIn,
    AudioSourceBypass,
    PreFxFeedThrough,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DummyClipLaunchQuantization {
    Immediate,
    EighthBeat,
    QuarterBeat,
    OneBeat,
    OneBar,
    TwoBars,
}

impl DummyClipLaunchQuantization {
    pub fn beats(self) -> f64 {
        match self {
            Self::Immediate => 0.0,
            Self::EighthBeat => 0.5,
            Self::QuarterBeat => 1.0,
            Self::OneBeat => 1.0,
            Self::OneBar => 4.0,
            Self::TwoBars => 8.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvelopeModulationCurve {
    Linear,
    Exponential,
    Logarithmic,
    SteppedHold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvelopeTargetMode {
    AbsoluteOverride,
    RelativeBipolar,
    MultiplicativeGain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SeamlessSwitchPolicy {
    CrossfadeLinear,
    EqualPowerCrossfade,
    ZeroCrossingSnap,
    ImmediateReset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RouteSlotState {
    Idle,
    Armed,
    Active,
    Releasing,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DummyClipRouteError {
    EmptyRouteId,
    InvalidSampleRate(u32),
    InvalidTempo(f64),
    InvalidChannelCount(u8),
    EmptyClipId,
    DuplicateClipId(String),
    ClipNotFound(String),
    ClipBlocked(String),
    ChannelMismatch { expected: u8, actual: u8 },
    InvalidCrossfadeMs(f64),
    InvalidClipLengthBeats(f64),
    EmptyParameterId,
    DuplicateParameterId(String),
    EmptyEnvelopePoints(String),
    EnvelopePointOutOfOrder { parameter_id: String, beat: f64 },
    EnvelopeValueOutOfRange { parameter_id: String, value: f64 },
    InvalidModulationDepth { parameter_id: String, depth: f64 },
    InvalidGainValue(f64),
    InvalidBeatPosition(f64),
    InvalidBypassConfiguration(String),
    NoReleasingClip,
}

impl Display for DummyClipRouteError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::EmptyRouteId => write!(f, "哑片段路由标识不能为空"),
            Self::InvalidSampleRate(rate) => write!(f, "采样率非法: {rate}"),
            Self::InvalidTempo(bpm) => write!(f, "速度非法: {bpm}"),
            Self::InvalidChannelCount(ch) => write!(f, "通道数非法: {ch}"),
            Self::EmptyClipId => write!(f, "哑片段标识不能为空"),
            Self::DuplicateClipId(id) => write!(f, "哑片段标识重复: {id}"),
            Self::ClipNotFound(id) => write!(f, "未找到哑片段: {id}"),
            Self::ClipBlocked(id) => write!(f, "哑片段当前已被锁定拦截: {id}"),
            Self::ChannelMismatch { expected, actual } => {
                write!(f, "通道数不匹配: 预期 {expected}，实际 {actual}")
            }
            Self::InvalidCrossfadeMs(ms) => write!(f, "交叉淡化时长非法: {ms} 毫秒"),
            Self::InvalidClipLengthBeats(beats) => write!(f, "片段拍长非法: {beats}"),
            Self::EmptyParameterId => write!(f, "调制参数标识不能为空"),
            Self::DuplicateParameterId(id) => write!(f, "调制参数标识重复: {id}"),
            Self::EmptyEnvelopePoints(id) => write!(f, "包络控制点列表不能为空: {id}"),
            Self::EnvelopePointOutOfOrder { parameter_id, beat } => {
                write!(f, "包络控制点时间顺序非法: {parameter_id} @ {beat}")
            }
            Self::EnvelopeValueOutOfRange {
                parameter_id,
                value,
            } => write!(f, "包络控制点数值越界: {parameter_id} = {value}"),
            Self::InvalidModulationDepth {
                parameter_id,
                depth,
            } => write!(f, "调制深度非法: {parameter_id} = {depth}"),
            Self::InvalidGainValue(gain) => write!(f, "监听直通增益非法: {gain}"),
            Self::InvalidBeatPosition(beat) => write!(f, "拍位参数非法: {beat}"),
            Self::InvalidBypassConfiguration(msg) => write!(f, "音频旁路配置非法: {msg}"),
            Self::NoReleasingClip => write!(f, "当前没有处于释放阶段的哑片段"),
        }
    }
}

impl Error for DummyClipRouteError {}

#[derive(Debug, Clone, PartialEq)]
pub struct DummyClipEnvelopePoint {
    pub position_beats: f64,
    pub normalized_value: f64,
    pub curve: EnvelopeModulationCurve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FxEnvelopeModulationLane {
    pub parameter_id: String,
    pub target_mode: EnvelopeTargetMode,
    pub depth: f64,
    pub points: Vec<DummyClipEnvelopePoint>,
}

impl FxEnvelopeModulationLane {
    pub fn validate(&self, max_beats: f64) -> Result<(), DummyClipRouteError> {
        if self.parameter_id.trim().is_empty() {
            return Err(DummyClipRouteError::EmptyParameterId);
        }
        if !self.depth.is_finite() || !(-1.0..=1.0).contains(&self.depth) {
            return Err(DummyClipRouteError::InvalidModulationDepth {
                parameter_id: self.parameter_id.clone(),
                depth: self.depth,
            });
        }
        if self.points.is_empty() {
            return Err(DummyClipRouteError::EmptyEnvelopePoints(
                self.parameter_id.clone(),
            ));
        }

        let mut prev_beat: Option<f64> = None;
        for pt in &self.points {
            if !pt.position_beats.is_finite()
                || pt.position_beats < 0.0
                || pt.position_beats > max_beats
            {
                return Err(DummyClipRouteError::EnvelopePointOutOfOrder {
                    parameter_id: self.parameter_id.clone(),
                    beat: pt.position_beats,
                });
            }
            if let Some(prev) = prev_beat
                && pt.position_beats < prev
            {
                return Err(DummyClipRouteError::EnvelopePointOutOfOrder {
                    parameter_id: self.parameter_id.clone(),
                    beat: pt.position_beats,
                });
            }
            if !pt.normalized_value.is_finite() || !(0.0..=1.0).contains(&pt.normalized_value) {
                return Err(DummyClipRouteError::EnvelopeValueOutOfRange {
                    parameter_id: self.parameter_id.clone(),
                    value: pt.normalized_value,
                });
            }
            prev_beat = Some(pt.position_beats);
        }
        Ok(())
    }

    pub fn sample_at_beat(&self, beat: f64) -> Option<f64> {
        let first = self.points.first()?;
        let last = self.points.last()?;
        if !beat.is_finite() || beat < 0.0 {
            return None;
        }
        let raw_norm = if beat <= first.position_beats {
            first.normalized_value
        } else if beat >= last.position_beats {
            last.normalized_value
        } else {
            let mut interpolated = last.normalized_value;
            for pair in self.points.windows(2) {
                let left = &pair[0];
                let right = &pair[1];
                if beat >= left.position_beats && beat <= right.position_beats {
                    let span = right.position_beats - left.position_beats;
                    if span <= f64::EPSILON {
                        interpolated = right.normalized_value;
                    } else {
                        let t = (beat - left.position_beats) / span;
                        let shaped = match left.curve {
                            EnvelopeModulationCurve::Linear => t,
                            EnvelopeModulationCurve::Exponential => t * t,
                            EnvelopeModulationCurve::Logarithmic => t.sqrt(),
                            EnvelopeModulationCurve::SteppedHold => 0.0,
                        };
                        interpolated = left.normalized_value
                            + (right.normalized_value - left.normalized_value) * shaped;
                    }
                    break;
                }
            }
            interpolated
        };

        let value = match self.target_mode {
            EnvelopeTargetMode::AbsoluteOverride => raw_norm * self.depth,
            EnvelopeTargetMode::RelativeBipolar => (raw_norm * 2.0 - 1.0) * self.depth,
            EnvelopeTargetMode::MultiplicativeGain => 1.0 + (raw_norm - 1.0) * self.depth.abs(),
        };
        Some(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DummyClipAudioBypassConfig {
    pub mode: DummyClipInputBypassMode,
    pub channel_count: u8,
    pub block_source_audio: bool,
    pub preserve_sidechain_tap: bool,
    pub monitor_pass_through_gain: f64,
}

impl DummyClipAudioBypassConfig {
    pub fn validate(&self, expected_channels: u8) -> Result<(), DummyClipRouteError> {
        if self.channel_count == 0 {
            return Err(DummyClipRouteError::InvalidChannelCount(self.channel_count));
        }
        if self.channel_count != expected_channels {
            return Err(DummyClipRouteError::ChannelMismatch {
                expected: expected_channels,
                actual: self.channel_count,
            });
        }
        if !self.monitor_pass_through_gain.is_finite()
            || !(0.0..=2.0).contains(&self.monitor_pass_through_gain)
        {
            return Err(DummyClipRouteError::InvalidGainValue(
                self.monitor_pass_through_gain,
            ));
        }
        if self.mode == DummyClipInputBypassMode::AudioSourceBypass && !self.block_source_audio {
            return Err(DummyClipRouteError::InvalidBypassConfiguration(
                String::from("音频源旁路模式必须开启源音频阻断"),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DummyClipSlotSpec {
    pub clip_id: String,
    pub label: String,
    pub bypass: DummyClipAudioBypassConfig,
    pub launch_quantization: DummyClipLaunchQuantization,
    pub switch_policy: SeamlessSwitchPolicy,
    pub crossfade_ms: f64,
    pub length_beats: f64,
    pub loop_enabled: bool,
    pub modulation_lanes: Vec<FxEnvelopeModulationLane>,
}

impl DummyClipSlotSpec {
    pub fn validate(&self, expected_channels: u8) -> Result<(), DummyClipRouteError> {
        if self.clip_id.trim().is_empty() {
            return Err(DummyClipRouteError::EmptyClipId);
        }
        self.bypass.validate(expected_channels)?;
        if !self.crossfade_ms.is_finite() || self.crossfade_ms < 0.0 || self.crossfade_ms > 5000.0 {
            return Err(DummyClipRouteError::InvalidCrossfadeMs(self.crossfade_ms));
        }
        if !self.length_beats.is_finite() || self.length_beats <= 0.0 {
            return Err(DummyClipRouteError::InvalidClipLengthBeats(
                self.length_beats,
            ));
        }
        let mut seen_params = BTreeSet::new();
        for lane in &self.modulation_lanes {
            lane.validate(self.length_beats)?;
            if !seen_params.insert(lane.parameter_id.clone()) {
                return Err(DummyClipRouteError::DuplicateParameterId(
                    lane.parameter_id.clone(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DummyClipSwitchPlan {
    pub from_clip_id: Option<String>,
    pub to_clip_id: String,
    pub trigger_sample: u64,
    pub quantized_execute_sample: u64,
    pub crossfade_samples: u64,
    pub policy: SeamlessSwitchPolicy,
    pub declick_required: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DummyClipRouteSnapshot {
    pub route_id: String,
    pub active_clip_id: Option<String>,
    pub armed_clip_id: Option<String>,
    pub state: RouteSlotState,
    pub bypass_active: bool,
    pub modulated_values: BTreeMap<String, f64>,
    pub blocked_clip_ids: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct DummyClipFxAutomationRouter {
    route_id: String,
    sample_rate_hz: u32,
    tempo_bpm: f64,
    expected_channels: u8,
    clips: BTreeMap<String, DummyClipSlotSpec>,
    state: RouteSlotState,
    active_clip_id: Option<String>,
    armed_clip_id: Option<String>,
    release_clip_id: Option<String>,
    blocked_clip_ids: BTreeSet<String>,
}

impl DummyClipFxAutomationRouter {
    pub fn new(
        route_id: impl Into<String>,
        sample_rate_hz: u32,
        tempo_bpm: f64,
        expected_channels: u8,
    ) -> Result<Self, DummyClipRouteError> {
        let route_id = route_id.into();
        if route_id.trim().is_empty() {
            return Err(DummyClipRouteError::EmptyRouteId);
        }
        if !(8000..=384000).contains(&sample_rate_hz) {
            return Err(DummyClipRouteError::InvalidSampleRate(sample_rate_hz));
        }
        if !tempo_bpm.is_finite() || !(20.0..=400.0).contains(&tempo_bpm) {
            return Err(DummyClipRouteError::InvalidTempo(tempo_bpm));
        }
        if expected_channels == 0 {
            return Err(DummyClipRouteError::InvalidChannelCount(expected_channels));
        }
        Ok(Self {
            route_id,
            sample_rate_hz,
            tempo_bpm,
            expected_channels,
            clips: BTreeMap::new(),
            state: RouteSlotState::Idle,
            active_clip_id: None,
            armed_clip_id: None,
            release_clip_id: None,
            blocked_clip_ids: BTreeSet::new(),
        })
    }

    pub fn register_clip(&mut self, spec: DummyClipSlotSpec) -> Result<(), DummyClipRouteError> {
        spec.validate(self.expected_channels)?;
        if self.clips.contains_key(&spec.clip_id) {
            return Err(DummyClipRouteError::DuplicateClipId(spec.clip_id));
        }
        self.clips.insert(spec.clip_id.clone(), spec);
        Ok(())
    }

    pub fn set_clip_blocked(
        &mut self,
        clip_id: &str,
        blocked: bool,
    ) -> Result<(), DummyClipRouteError> {
        if !self.clips.contains_key(clip_id) {
            return Err(DummyClipRouteError::ClipNotFound(clip_id.to_owned()));
        }
        if blocked {
            self.blocked_clip_ids.insert(clip_id.to_owned());
            if self.armed_clip_id.as_deref() == Some(clip_id) {
                self.armed_clip_id = None;
                self.state = if self.active_clip_id.is_some() {
                    RouteSlotState::Active
                } else {
                    RouteSlotState::Idle
                };
            }
        } else {
            self.blocked_clip_ids.remove(clip_id);
        }
        Ok(())
    }

    pub fn arm_clip(&mut self, clip_id: &str) -> Result<(), DummyClipRouteError> {
        if !self.clips.contains_key(clip_id) {
            return Err(DummyClipRouteError::ClipNotFound(clip_id.to_owned()));
        }
        if self.blocked_clip_ids.contains(clip_id) {
            return Err(DummyClipRouteError::ClipBlocked(clip_id.to_owned()));
        }
        self.armed_clip_id = Some(clip_id.to_owned());
        self.state = RouteSlotState::Armed;
        Ok(())
    }

    pub fn compute_quantized_sample(
        &self,
        current_sample: u64,
        quantization: DummyClipLaunchQuantization,
    ) -> u64 {
        let beats = quantization.beats();
        if beats <= 0.0 {
            return current_sample;
        }
        let samples_per_beat = (f64::from(self.sample_rate_hz) * 60.0) / self.tempo_bpm;
        let quantum_samples = (samples_per_beat * beats).round().max(1.0) as u64;
        let remainder = current_sample % quantum_samples;
        if remainder == 0 {
            current_sample
        } else {
            current_sample.saturating_add(quantum_samples - remainder)
        }
    }

    pub fn plan_seamless_switch(
        &self,
        target_clip_id: &str,
        trigger_sample: u64,
    ) -> Result<DummyClipSwitchPlan, DummyClipRouteError> {
        let target = self
            .clips
            .get(target_clip_id)
            .ok_or_else(|| DummyClipRouteError::ClipNotFound(target_clip_id.to_owned()))?;
        if self.blocked_clip_ids.contains(target_clip_id) {
            return Err(DummyClipRouteError::ClipBlocked(target_clip_id.to_owned()));
        }
        let quantized_execute_sample =
            self.compute_quantized_sample(trigger_sample, target.launch_quantization);
        let crossfade_samples = if target.switch_policy == SeamlessSwitchPolicy::ImmediateReset {
            0
        } else {
            ((target.crossfade_ms / 1000.0) * f64::from(self.sample_rate_hz))
                .round()
                .max(0.0) as u64
        };
        let declick_required = crossfade_samples == 0
            && target.switch_policy != SeamlessSwitchPolicy::ZeroCrossingSnap;

        Ok(DummyClipSwitchPlan {
            from_clip_id: self.active_clip_id.clone(),
            to_clip_id: target.clip_id.clone(),
            trigger_sample,
            quantized_execute_sample,
            crossfade_samples,
            policy: target.switch_policy,
            declick_required,
        })
    }

    pub fn commit_switch(&mut self, plan: &DummyClipSwitchPlan) -> Result<(), DummyClipRouteError> {
        if !self.clips.contains_key(&plan.to_clip_id) {
            return Err(DummyClipRouteError::ClipNotFound(plan.to_clip_id.clone()));
        }
        if self.blocked_clip_ids.contains(&plan.to_clip_id) {
            return Err(DummyClipRouteError::ClipBlocked(plan.to_clip_id.clone()));
        }
        if plan.from_clip_id.is_some() && plan.crossfade_samples > 0 {
            self.release_clip_id = plan.from_clip_id.clone();
            self.state = RouteSlotState::Releasing;
        } else {
            self.release_clip_id = None;
            self.state = RouteSlotState::Active;
        }
        self.active_clip_id = Some(plan.to_clip_id.clone());
        if self.armed_clip_id.as_deref() == Some(plan.to_clip_id.as_str()) {
            self.armed_clip_id = None;
        }
        Ok(())
    }

    pub fn finish_release(&mut self) -> Result<(), DummyClipRouteError> {
        if self.release_clip_id.is_none() {
            return Err(DummyClipRouteError::NoReleasingClip);
        }
        self.release_clip_id = None;
        self.state = if self.active_clip_id.is_some() {
            RouteSlotState::Active
        } else {
            RouteSlotState::Idle
        };
        Ok(())
    }

    pub fn evaluate_modulation_at_beat(
        &self,
        beat_position: f64,
    ) -> Result<BTreeMap<String, f64>, DummyClipRouteError> {
        if !beat_position.is_finite() || beat_position < 0.0 {
            return Err(DummyClipRouteError::InvalidBeatPosition(beat_position));
        }
        let mut out = BTreeMap::new();
        let Some(active_id) = self.active_clip_id.as_deref() else {
            return Ok(out);
        };
        let Some(clip) = self.clips.get(active_id) else {
            return Err(DummyClipRouteError::ClipNotFound(active_id.to_owned()));
        };
        let local_beat = if clip.loop_enabled {
            beat_position % clip.length_beats
        } else {
            beat_position.min(clip.length_beats)
        };
        for lane in &clip.modulation_lanes {
            if let Some(val) = lane.sample_at_beat(local_beat) {
                out.insert(lane.parameter_id.clone(), val);
            }
        }
        Ok(out)
    }

    pub fn blend_modulation_values(
        from: &BTreeMap<String, f64>,
        to: &BTreeMap<String, f64>,
        alpha: f64,
        policy: SeamlessSwitchPolicy,
    ) -> BTreeMap<String, f64> {
        let clamped = alpha.clamp(0.0, 1.0);
        let (gain_from, gain_to) = match policy {
            SeamlessSwitchPolicy::CrossfadeLinear => (1.0 - clamped, clamped),
            SeamlessSwitchPolicy::EqualPowerCrossfade => {
                let angle = clamped * std::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            SeamlessSwitchPolicy::ZeroCrossingSnap | SeamlessSwitchPolicy::ImmediateReset => {
                if clamped >= 0.5 {
                    (0.0, 1.0)
                } else {
                    (1.0, 0.0)
                }
            }
        };

        let mut keys = BTreeSet::new();
        for key in from.keys() {
            keys.insert(key.clone());
        }
        for key in to.keys() {
            keys.insert(key.clone());
        }

        let mut blended = BTreeMap::new();
        for key in keys {
            let a = from.get(&key).copied().unwrap_or(0.0);
            let b = to.get(&key).copied().unwrap_or(0.0);
            blended.insert(key, a * gain_from + b * gain_to);
        }
        blended
    }

    pub fn audio_bypass_active(&self) -> bool {
        let Some(active_id) = self.active_clip_id.as_deref() else {
            return false;
        };
        self.clips
            .get(active_id)
            .is_some_and(|clip| clip.bypass.block_source_audio)
    }

    pub fn snapshot(
        &self,
        beat_position: f64,
    ) -> Result<DummyClipRouteSnapshot, DummyClipRouteError> {
        let modulated_values = self.evaluate_modulation_at_beat(beat_position)?;
        Ok(DummyClipRouteSnapshot {
            route_id: self.route_id.clone(),
            active_clip_id: self.active_clip_id.clone(),
            armed_clip_id: self.armed_clip_id.clone(),
            state: self.state,
            bypass_active: self.audio_bypass_active(),
            modulated_values,
            blocked_clip_ids: self.blocked_clip_ids.clone(),
        })
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }
}

#[cfg(test)]
mod tests;
