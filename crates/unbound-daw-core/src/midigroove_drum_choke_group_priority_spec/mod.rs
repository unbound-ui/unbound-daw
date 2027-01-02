use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const MAX_MIDI_VALUE: u8 = 127;
const MAX_FADE_OUT_MS: f64 = 10_000.0;
const MIN_RESPONSE_GAMMA: f64 = 0.25;
const MAX_RESPONSE_GAMMA: f64 = 4.0;
const EXPONENTIAL_DECAY_K: f64 = 6.0;
const DEFAULT_MAX_POLYPHONY: usize = 4;
const DEFAULT_GROUP_FADE_OUT_MS: f64 = 8.0;
const DEFAULT_STEAL_FADE_OUT_MS: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PadId(u8);

impl PadId {
    pub fn new(value: u8) -> Result<Self, ChokeSpecError> {
        if value > MAX_MIDI_VALUE {
            return Err(ChokeSpecError::InvalidPadId { value });
        }
        Ok(Self(value))
    }

    pub fn raw(self) -> u8 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChokeGroupId(u16);

impl ChokeGroupId {
    pub fn new(value: u16) -> Result<Self, ChokeSpecError> {
        if value == 0 {
            return Err(ChokeSpecError::InvalidChokeGroupId);
        }
        Ok(Self(value))
    }

    pub fn raw(self) -> u16 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VoiceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleFrame(pub u64);

#[derive(Debug, Clone, PartialEq)]
pub enum ChokeSpecError {
    InvalidPadId {
        value: u8,
    },
    InvalidChokeGroupId,
    InvalidFadeOutMs {
        value: f64,
    },
    InvalidPolyphonyLimit {
        pad: PadId,
        limit: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidVelocity {
        value: u8,
    },
    InvalidCcValue {
        value: u8,
    },
    InvalidHiHatConfig {
        detail: &'static str,
    },
    SelfChokeRuleNotAllowed {
        pad: PadId,
    },
    FrameMismatch {
        expected: SampleFrame,
        actual: SampleFrame,
    },
    NonMonotonicFrame {
        current: SampleFrame,
        received: SampleFrame,
    },
    DuplicateTriggerSequence {
        sequence: u64,
    },
}

impl fmt::Display for ChokeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPadId { value } => {
                write!(f, "无效的鼓垫编号 {}，允许范围为 0 至 127", value)
            }
            Self::InvalidChokeGroupId => {
                write!(f, "无效的制音组编号，必须大于 0")
            }
            Self::InvalidFadeOutMs { value } => {
                write!(
                    f,
                    "无效的淡出时长 {} 毫秒，必须为有限非负数且不超过 10000 毫秒",
                    value
                )
            }
            Self::InvalidPolyphonyLimit { pad, limit } => {
                write!(
                    f,
                    "鼓垫 {} 的复音上限 {} 无效，必须至少为 1",
                    pad.raw(),
                    limit
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率 {} 无效，必须大于 0", sample_rate_hz)
            }
            Self::InvalidVelocity { value } => {
                write!(f, "触发力度 {} 无效，允许范围为 1 至 127", value)
            }
            Self::InvalidCcValue { value } => {
                write!(f, "踩镲控制器数值 {} 无效，允许范围为 0 至 127", value)
            }
            Self::InvalidHiHatConfig { detail } => {
                write!(f, "踩镲开合配置无效：{}", detail)
            }
            Self::SelfChokeRuleNotAllowed { pad } => {
                write!(
                    f,
                    "鼓垫 {} 不可配置指向自身的独立制音规则，请使用单垫复音上限控制",
                    pad.raw()
                )
            }
            Self::FrameMismatch { expected, actual } => {
                write!(
                    f,
                    "触发事件采样帧 {} 与当前处理帧 {} 不一致",
                    actual.0, expected.0
                )
            }
            Self::NonMonotonicFrame { current, received } => {
                write!(
                    f,
                    "采样帧不可倒退：当前帧为 {}，收到帧为 {}",
                    current.0, received.0
                )
            }
            Self::DuplicateTriggerSequence { sequence } => {
                write!(f, "同帧触发序列号 {} 重复，无法保证确定性仲裁", sequence)
            }
        }
    }
}

impl Error for ChokeSpecError {}

fn validate_fade_out_ms(value: f64) -> Result<(), ChokeSpecError> {
    if !value.is_finite() || value < 0.0 || value > MAX_FADE_OUT_MS {
        return Err(ChokeSpecError::InvalidFadeOutMs { value });
    }
    Ok(())
}

fn validate_velocity(value: u8) -> Result<(), ChokeSpecError> {
    if value == 0 || value > MAX_MIDI_VALUE {
        return Err(ChokeSpecError::InvalidVelocity { value });
    }
    Ok(())
}

fn validate_cc_value(value: u8) -> Result<(), ChokeSpecError> {
    if value > MAX_MIDI_VALUE {
        return Err(ChokeSpecError::InvalidCcValue { value });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChokeDirection {
    Unidirectional,
    Bidirectional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FadeOutCurve {
    Linear,
    EqualPower,
    Exponential,
}

impl FadeOutCurve {
    pub fn gain_at_progress(self, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => 1.0 - t,
            Self::EqualPower => (t * FRAC_PI_2).cos().clamp(0.0, 1.0),
            Self::Exponential => {
                let floor = (-EXPONENTIAL_DECAY_K).exp();
                let raw = (-EXPONENTIAL_DECAY_K * t).exp();
                ((raw - floor) / (1.0 - floor)).clamp(0.0, 1.0)
            }
        }
    }
}

pub fn fade_out_ms_to_samples(
    duration_ms: f64,
    sample_rate_hz: u32,
) -> Result<u64, ChokeSpecError> {
    if sample_rate_hz == 0 {
        return Err(ChokeSpecError::InvalidSampleRate { sample_rate_hz });
    }
    validate_fade_out_ms(duration_ms)?;
    if duration_ms == 0.0 {
        return Ok(0);
    }
    let samples = (duration_ms * f64::from(sample_rate_hz) / 1000.0).round() as u64;
    Ok(samples.max(1))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChokeReason {
    ChokeGroup(ChokeGroupId),
    ChokeMatrix { source_pad: PadId },
    PolyphonySteal,
    HiHatPedalClose,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChokeFadeSpec {
    pub fade_out_ms: f64,
    pub curve: FadeOutCurve,
    pub reason: ChokeReason,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChokeRule {
    pub source: PadId,
    pub target: PadId,
    pub fade_out_ms: f64,
    pub curve: FadeOutCurve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PadChokeConfig {
    pub pad: PadId,
    pub choke_group: Option<ChokeGroupId>,
    pub max_polyphony: usize,
    pub group_fade_out_ms: f64,
    pub steal_fade_out_ms: f64,
    pub fade_curve: FadeOutCurve,
}

impl PadChokeConfig {
    pub fn new(pad: PadId) -> Self {
        Self {
            pad,
            choke_group: None,
            max_polyphony: DEFAULT_MAX_POLYPHONY,
            group_fade_out_ms: DEFAULT_GROUP_FADE_OUT_MS,
            steal_fade_out_ms: DEFAULT_STEAL_FADE_OUT_MS,
            fade_curve: FadeOutCurve::EqualPower,
        }
    }

    pub fn validate(&self) -> Result<(), ChokeSpecError> {
        if self.max_polyphony == 0 {
            return Err(ChokeSpecError::InvalidPolyphonyLimit {
                pad: self.pad,
                limit: self.max_polyphony,
            });
        }
        validate_fade_out_ms(self.group_fade_out_ms)?;
        validate_fade_out_ms(self.steal_fade_out_ms)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChokeMatrix {
    pads: BTreeMap<PadId, PadChokeConfig>,
    rules: BTreeMap<(PadId, PadId), ChokeRule>,
}

impl ChokeMatrix {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_pad(&mut self, config: PadChokeConfig) -> Result<(), ChokeSpecError> {
        config.validate()?;
        self.pads.insert(config.pad, config);
        Ok(())
    }

    pub fn pad_config(&self, pad: PadId) -> Option<&PadChokeConfig> {
        self.pads.get(&pad)
    }

    pub fn effective_pad_config(&self, pad: PadId) -> PadChokeConfig {
        self.pads
            .get(&pad)
            .copied()
            .unwrap_or_else(|| PadChokeConfig::new(pad))
    }

    pub fn assign_choke_group(
        &mut self,
        pad: PadId,
        group: Option<ChokeGroupId>,
    ) -> Result<(), ChokeSpecError> {
        let mut config = self.effective_pad_config(pad);
        config.choke_group = group;
        self.register_pad(config)
    }

    pub fn set_pad_polyphony(
        &mut self,
        pad: PadId,
        max_polyphony: usize,
    ) -> Result<(), ChokeSpecError> {
        let mut config = self.effective_pad_config(pad);
        config.max_polyphony = max_polyphony;
        self.register_pad(config)
    }

    pub fn add_choke_rule(
        &mut self,
        source: PadId,
        target: PadId,
        direction: ChokeDirection,
        fade_out_ms: f64,
        curve: FadeOutCurve,
    ) -> Result<(), ChokeSpecError> {
        if source == target {
            return Err(ChokeSpecError::SelfChokeRuleNotAllowed { pad: source });
        }
        validate_fade_out_ms(fade_out_ms)?;
        self.rules.insert(
            (source, target),
            ChokeRule {
                source,
                target,
                fade_out_ms,
                curve,
            },
        );
        if direction == ChokeDirection::Bidirectional {
            self.rules.insert(
                (target, source),
                ChokeRule {
                    source: target,
                    target: source,
                    fade_out_ms,
                    curve,
                },
            );
        }
        Ok(())
    }

    pub fn remove_choke_rule(
        &mut self,
        source: PadId,
        target: PadId,
        direction: ChokeDirection,
    ) -> bool {
        let removed_forward = self.rules.remove(&(source, target)).is_some();
        let removed_reverse = if direction == ChokeDirection::Bidirectional {
            self.rules.remove(&(target, source)).is_some()
        } else {
            false
        };
        removed_forward || removed_reverse
    }

    pub fn pads_in_group(&self, group: ChokeGroupId) -> BTreeSet<PadId> {
        let mut result = BTreeSet::new();
        for (&pad, config) in &self.pads {
            if config.choke_group == Some(group) {
                result.insert(pad);
            }
        }
        result
    }

    pub fn does_choke(&self, source: PadId, target: PadId) -> bool {
        if source == target {
            return false;
        }
        if self.rules.contains_key(&(source, target)) {
            return true;
        }
        match (
            self.pads.get(&source).and_then(|c| c.choke_group),
            self.pads.get(&target).and_then(|c| c.choke_group),
        ) {
            (Some(a), Some(b)) => a == b,
            _ => false,
        }
    }

    pub fn resolve_choke_targets(&self, trigger_pad: PadId) -> BTreeMap<PadId, ChokeFadeSpec> {
        let mut targets = BTreeMap::new();
        if let Some(group) = self.pads.get(&trigger_pad).and_then(|c| c.choke_group) {
            for (&other_pad, other_config) in &self.pads {
                if other_pad != trigger_pad && other_config.choke_group == Some(group) {
                    targets.insert(
                        other_pad,
                        ChokeFadeSpec {
                            fade_out_ms: other_config.group_fade_out_ms,
                            curve: other_config.fade_curve,
                            reason: ChokeReason::ChokeGroup(group),
                        },
                    );
                }
            }
        }
        for (&(source, target), rule) in &self.rules {
            if source == trigger_pad {
                targets.insert(
                    target,
                    ChokeFadeSpec {
                        fade_out_ms: rule.fade_out_ms,
                        curve: rule.curve,
                        reason: ChokeReason::ChokeMatrix { source_pad: source },
                    },
                );
            }
        }
        targets
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HiHatArticulationZone {
    TightClosed,
    Closed,
    HalfOpen,
    LooseOpen,
    FullOpen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HiHatCcPolarity {
    HighValueClosed,
    HighValueOpen,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HiHatOpennessConfig {
    pub polarity: HiHatCcPolarity,
    pub closed_threshold: f64,
    pub half_open_threshold: f64,
    pub open_threshold: f64,
    pub response_gamma: f64,
    pub smoothing_ms: f64,
    pub choke_openness_ceiling: f64,
    pub pedal_choke_fade_ms: f64,
}

impl Default for HiHatOpennessConfig {
    fn default() -> Self {
        Self {
            polarity: HiHatCcPolarity::HighValueClosed,
            closed_threshold: 0.20,
            half_open_threshold: 0.50,
            open_threshold: 0.80,
            response_gamma: 1.0,
            smoothing_ms: 12.0,
            choke_openness_ceiling: 0.25,
            pedal_choke_fade_ms: 15.0,
        }
    }
}

impl HiHatOpennessConfig {
    pub fn validate(&self) -> Result<(), ChokeSpecError> {
        let thresholds = [
            self.closed_threshold,
            self.half_open_threshold,
            self.open_threshold,
            self.choke_openness_ceiling,
        ];
        if thresholds.iter().any(|v| !v.is_finite()) {
            return Err(ChokeSpecError::InvalidHiHatConfig {
                detail: "阈值必须为有限浮点数",
            });
        }
        if !(0.0 < self.closed_threshold
            && self.closed_threshold < self.half_open_threshold
            && self.half_open_threshold < self.open_threshold
            && self.open_threshold < 1.0)
        {
            return Err(ChokeSpecError::InvalidHiHatConfig {
                detail: "开合分段阈值必须满足严格递增且位于 0 与 1 之间",
            });
        }
        if !self.response_gamma.is_finite()
            || self.response_gamma < MIN_RESPONSE_GAMMA
            || self.response_gamma > MAX_RESPONSE_GAMMA
        {
            return Err(ChokeSpecError::InvalidHiHatConfig {
                detail: "响应曲线指数必须位于 0.25 至 4.0 之间",
            });
        }
        if !(0.0..=1.0).contains(&self.choke_openness_ceiling) {
            return Err(ChokeSpecError::InvalidHiHatConfig {
                detail: "踏板制音触发上限必须位于 0.0 至 1.0 之间",
            });
        }
        validate_fade_out_ms(self.smoothing_ms)?;
        validate_fade_out_ms(self.pedal_choke_fade_ms)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HiHatOpennessState {
    pub raw_cc4: u8,
    pub openness: f64,
    pub zone: HiHatArticulationZone,
    pub layer_weights: BTreeMap<HiHatArticulationZone, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HiHatMapper {
    config: HiHatOpennessConfig,
}

impl HiHatMapper {
    pub fn new(config: HiHatOpennessConfig) -> Result<Self, ChokeSpecError> {
        config.validate()?;
        Ok(Self { config })
    }

    pub fn config(&self) -> &HiHatOpennessConfig {
        &self.config
    }

    pub fn cc4_to_openness(&self, cc4: u8) -> Result<f64, ChokeSpecError> {
        validate_cc_value(cc4)?;
        let normalized = f64::from(cc4) / f64::from(MAX_MIDI_VALUE);
        let linear_openness = match self.config.polarity {
            HiHatCcPolarity::HighValueClosed => 1.0 - normalized,
            HiHatCcPolarity::HighValueOpen => normalized,
        };
        Ok(linear_openness
            .clamp(0.0, 1.0)
            .powf(self.config.response_gamma))
    }

    pub fn classify_zone(&self, openness: f64) -> HiHatArticulationZone {
        let clamped = openness.clamp(0.0, 1.0);
        let tight_limit = self.config.closed_threshold * 0.5;
        if clamped <= tight_limit {
            HiHatArticulationZone::TightClosed
        } else if clamped <= self.config.closed_threshold {
            HiHatArticulationZone::Closed
        } else if clamped <= self.config.half_open_threshold {
            HiHatArticulationZone::HalfOpen
        } else if clamped <= self.config.open_threshold {
            HiHatArticulationZone::LooseOpen
        } else {
            HiHatArticulationZone::FullOpen
        }
    }

    pub fn compute_layer_weights(&self, openness: f64) -> BTreeMap<HiHatArticulationZone, f64> {
        let x = openness.clamp(0.0, 1.0);
        let anchors = [
            (HiHatArticulationZone::TightClosed, 0.0),
            (HiHatArticulationZone::Closed, self.config.closed_threshold),
            (
                HiHatArticulationZone::HalfOpen,
                self.config.half_open_threshold,
            ),
            (HiHatArticulationZone::LooseOpen, self.config.open_threshold),
            (HiHatArticulationZone::FullOpen, 1.0),
        ];

        let mut weights = BTreeMap::new();
        for window in anchors.windows(2) {
            let (left_zone, left_pos) = window[0];
            let (right_zone, right_pos) = window[1];
            if x >= left_pos && x <= right_pos {
                let span = right_pos - left_pos;
                if span <= f64::EPSILON {
                    weights.insert(right_zone, 1.0);
                } else {
                    let right_weight = ((x - left_pos) / span).clamp(0.0, 1.0);
                    let left_weight = 1.0 - right_weight;
                    if left_weight > 0.0 {
                        weights.insert(left_zone, left_weight);
                    }
                    if right_weight > 0.0 {
                        weights.insert(right_zone, right_weight);
                    }
                }
                return weights;
            }
        }
        weights.insert(HiHatArticulationZone::FullOpen, 1.0);
        weights
    }

    pub fn map_cc4(&self, cc4: u8) -> Result<HiHatOpennessState, ChokeSpecError> {
        let openness = self.cc4_to_openness(cc4)?;
        Ok(self.state_from_openness(cc4, openness))
    }

    pub fn state_from_openness(&self, raw_cc4: u8, openness: f64) -> HiHatOpennessState {
        let clamped = openness.clamp(0.0, 1.0);
        HiHatOpennessState {
            raw_cc4,
            openness: clamped,
            zone: self.classify_zone(clamped),
            layer_weights: self.compute_layer_weights(clamped),
        }
    }

    pub fn smooth_openness(
        &self,
        current: f64,
        target: f64,
        delta_samples: u64,
        sample_rate_hz: u32,
    ) -> Result<f64, ChokeSpecError> {
        if sample_rate_hz == 0 {
            return Err(ChokeSpecError::InvalidSampleRate { sample_rate_hz });
        }
        let cur = current.clamp(0.0, 1.0);
        let tgt = target.clamp(0.0, 1.0);
        if self.config.smoothing_ms == 0.0 {
            return Ok(tgt);
        }
        if delta_samples == 0 {
            return Ok(cur);
        }
        let dt_ms = (delta_samples as f64) * 1000.0 / f64::from(sample_rate_hz);
        let alpha = 1.0 - (-dt_ms / self.config.smoothing_ms).exp();
        Ok((cur + (tgt - cur) * alpha).clamp(0.0, 1.0))
    }

    pub fn should_trigger_pedal_choke(&self, previous_openness: f64, next_openness: f64) -> bool {
        previous_openness > self.config.choke_openness_ceiling
            && next_openness <= self.config.choke_openness_ceiling
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PriorityPolicy {
    StrongestVelocity,
    LatestTrigger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerEvent {
    pub sequence: u64,
    pub frame: SampleFrame,
    pub pad: PadId,
    pub velocity: u8,
    pub hihat_cc4: Option<u8>,
}

impl TriggerEvent {
    pub fn validate(&self) -> Result<(), ChokeSpecError> {
        validate_velocity(self.velocity)?;
        if let Some(cc4) = self.hihat_cc4 {
            validate_cc_value(cc4)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SuppressionReason {
    SameFrameSamePad,
    SameFrameChokeConflict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SuppressedTrigger {
    pub event: TriggerEvent,
    pub reason: SuppressionReason,
    pub winner_sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArbitrationOutcome {
    pub frame: SampleFrame,
    pub accepted: Vec<TriggerEvent>,
    pub suppressed: Vec<SuppressedTrigger>,
}

fn compare_priority(a: &TriggerEvent, b: &TriggerEvent, policy: PriorityPolicy) -> Ordering {
    match policy {
        PriorityPolicy::StrongestVelocity => a
            .velocity
            .cmp(&b.velocity)
            .then_with(|| a.sequence.cmp(&b.sequence))
            .then_with(|| a.pad.cmp(&b.pad)),
        PriorityPolicy::LatestTrigger => a
            .sequence
            .cmp(&b.sequence)
            .then_with(|| a.velocity.cmp(&b.velocity))
            .then_with(|| a.pad.cmp(&b.pad)),
    }
}

pub fn arbitrate_same_frame(
    frame: SampleFrame,
    events: &[TriggerEvent],
    matrix: &ChokeMatrix,
    policy: PriorityPolicy,
) -> Result<ArbitrationOutcome, ChokeSpecError> {
    let mut seen_sequences = BTreeSet::new();
    for event in events {
        if event.frame != frame {
            return Err(ChokeSpecError::FrameMismatch {
                expected: frame,
                actual: event.frame,
            });
        }
        event.validate()?;
        if !seen_sequences.insert(event.sequence) {
            return Err(ChokeSpecError::DuplicateTriggerSequence {
                sequence: event.sequence,
            });
        }
    }

    let mut per_pad_winner: BTreeMap<PadId, TriggerEvent> = BTreeMap::new();
    let mut suppressed = Vec::new();

    for &event in events {
        if let Some(existing) = per_pad_winner.get(&event.pad).copied() {
            if compare_priority(&event, &existing, policy) == Ordering::Greater {
                suppressed.push(SuppressedTrigger {
                    event: existing,
                    reason: SuppressionReason::SameFrameSamePad,
                    winner_sequence: event.sequence,
                });
                per_pad_winner.insert(event.pad, event);
            } else {
                suppressed.push(SuppressedTrigger {
                    event,
                    reason: SuppressionReason::SameFrameSamePad,
                    winner_sequence: existing.sequence,
                });
            }
        } else {
            per_pad_winner.insert(event.pad, event);
        }
    }

    let mut candidates: Vec<TriggerEvent> = per_pad_winner.values().copied().collect();
    candidates.sort_by(|a, b| compare_priority(b, a, policy));

    let mut alive: BTreeMap<PadId, TriggerEvent> = BTreeMap::new();
    for candidate in candidates {
        let mut blocked_by: Option<u64> = None;
        for (&winner_pad, winner_event) in &alive {
            if matrix.does_choke(winner_pad, candidate.pad)
                && matrix.does_choke(candidate.pad, winner_pad)
            {
                blocked_by = Some(winner_event.sequence);
                break;
            }
        }
        if let Some(winner_sequence) = blocked_by {
            suppressed.push(SuppressedTrigger {
                event: candidate,
                reason: SuppressionReason::SameFrameChokeConflict,
                winner_sequence,
            });
        } else {
            alive.insert(candidate.pad, candidate);
        }
    }

    loop {
        let mut to_suppress: Vec<(PadId, u64)> = Vec::new();
        for (&victim_pad, _) in &alive {
            let mut chokers: Vec<TriggerEvent> = Vec::new();
            for (&source_pad, &source_event) in &alive {
                if source_pad != victim_pad
                    && matrix.does_choke(source_pad, victim_pad)
                    && !matrix.does_choke(victim_pad, source_pad)
                {
                    let source_is_choked = alive.keys().any(|&other| {
                        other != source_pad
                            && matrix.does_choke(other, source_pad)
                            && !matrix.does_choke(source_pad, other)
                    });
                    if !source_is_choked {
                        chokers.push(source_event);
                    }
                }
            }
            if !chokers.is_empty() {
                chokers.sort_by(|a, b| compare_priority(b, a, policy));
                to_suppress.push((victim_pad, chokers[0].sequence));
            }
        }
        if to_suppress.is_empty() {
            break;
        }
        for (victim_pad, winner_sequence) in to_suppress {
            if let Some(victim_event) = alive.remove(&victim_pad) {
                suppressed.push(SuppressedTrigger {
                    event: victim_event,
                    reason: SuppressionReason::SameFrameChokeConflict,
                    winner_sequence,
                });
            }
        }
    }

    let mut accepted: Vec<TriggerEvent> = alive.values().copied().collect();
    accepted.sort_by_key(|e| e.sequence);
    suppressed.sort_by_key(|s| s.event.sequence);

    Ok(ArbitrationOutcome {
        frame,
        accepted,
        suppressed,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceStealPolicy {
    OldestVoice,
    QuietestVoice,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VoiceStatus {
    Active,
    FadingOut {
        start_frame: SampleFrame,
        duration_samples: u64,
        start_gain: f64,
        curve: FadeOutCurve,
        reason: ChokeReason,
    },
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveVoice {
    pub id: VoiceId,
    pub pad: PadId,
    pub started_frame: SampleFrame,
    pub velocity: u8,
    pub openness: Option<f64>,
    pub status: VoiceStatus,
}

impl ActiveVoice {
    pub fn gain_at(&self, frame: SampleFrame) -> f64 {
        match self.status {
            VoiceStatus::Active => 1.0,
            VoiceStatus::Finished => 0.0,
            VoiceStatus::FadingOut {
                start_frame,
                duration_samples,
                start_gain,
                curve,
                ..
            } => {
                if duration_samples == 0
                    || frame.0 >= start_frame.0.saturating_add(duration_samples)
                {
                    return 0.0;
                }
                if frame.0 <= start_frame.0 {
                    return start_gain;
                }
                let elapsed = frame.0 - start_frame.0;
                let progress = (elapsed as f64) / (duration_samples as f64);
                (start_gain * curve.gain_at_progress(progress)).clamp(0.0, 1.0)
            }
        }
    }

    pub fn is_finished_at(&self, frame: SampleFrame) -> bool {
        match self.status {
            VoiceStatus::Finished => true,
            VoiceStatus::Active => false,
            VoiceStatus::FadingOut {
                start_frame,
                duration_samples,
                ..
            } => frame.0 >= start_frame.0.saturating_add(duration_samples),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChokedVoiceRecord {
    pub voice_id: VoiceId,
    pub pad: PadId,
    pub reason: ChokeReason,
    pub fade_out_samples: u64,
    pub curve: FadeOutCurve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineStepReport {
    pub frame: SampleFrame,
    pub arbitration: ArbitrationOutcome,
    pub spawned_voices: Vec<VoiceId>,
    pub choked_voices: Vec<ChokedVoiceRecord>,
    pub hihat_state: Option<HiHatOpennessState>,
}

#[derive(Debug, Clone)]
pub struct DrumChokeEngine {
    sample_rate_hz: u32,
    matrix: ChokeMatrix,
    priority_policy: PriorityPolicy,
    steal_policy: VoiceStealPolicy,
    hihat_mapper: Option<HiHatMapper>,
    hihat_pads: BTreeSet<PadId>,
    current_hihat_cc4: u8,
    current_hihat_openness: f64,
    voices: BTreeMap<VoiceId, ActiveVoice>,
    next_voice_id: u64,
    last_frame: SampleFrame,
    has_processed_frame: bool,
}

impl DrumChokeEngine {
    pub fn new(
        sample_rate_hz: u32,
        matrix: ChokeMatrix,
        priority_policy: PriorityPolicy,
        steal_policy: VoiceStealPolicy,
    ) -> Result<Self, ChokeSpecError> {
        if sample_rate_hz == 0 {
            return Err(ChokeSpecError::InvalidSampleRate { sample_rate_hz });
        }
        Ok(Self {
            sample_rate_hz,
            matrix,
            priority_policy,
            steal_policy,
            hihat_mapper: None,
            hihat_pads: BTreeSet::new(),
            current_hihat_cc4: 0,
            current_hihat_openness: 0.0,
            voices: BTreeMap::new(),
            next_voice_id: 1,
            last_frame: SampleFrame(0),
            has_processed_frame: false,
        })
    }

    pub fn configure_hihat(
        &mut self,
        mapper: HiHatMapper,
        hihat_pads: BTreeSet<PadId>,
        initial_cc4: u8,
    ) -> Result<HiHatOpennessState, ChokeSpecError> {
        let state = mapper.map_cc4(initial_cc4)?;
        self.current_hihat_cc4 = initial_cc4;
        self.current_hihat_openness = state.openness;
        self.hihat_mapper = Some(mapper);
        self.hihat_pads = hihat_pads;
        Ok(state)
    }

    pub fn matrix(&self) -> &ChokeMatrix {
        &self.matrix
    }

    pub fn matrix_mut(&mut self) -> &mut ChokeMatrix {
        &mut self.matrix
    }

    pub fn hihat_openness(&self) -> f64 {
        self.current_hihat_openness
    }

    pub fn voice(&self, id: VoiceId) -> Option<&ActiveVoice> {
        self.voices.get(&id)
    }

    pub fn voices(&self) -> &BTreeMap<VoiceId, ActiveVoice> {
        &self.voices
    }

    pub fn active_voice_count(&self, pad: PadId) -> usize {
        self.voices
            .values()
            .filter(|v| v.pad == pad && matches!(v.status, VoiceStatus::Active))
            .count()
    }

    pub fn total_living_voices(&self) -> usize {
        self.voices
            .values()
            .filter(|v| !matches!(v.status, VoiceStatus::Finished))
            .count()
    }

    pub fn advance_to(&mut self, frame: SampleFrame) -> Result<(), ChokeSpecError> {
        if self.has_processed_frame && frame < self.last_frame {
            return Err(ChokeSpecError::NonMonotonicFrame {
                current: self.last_frame,
                received: frame,
            });
        }
        self.retire_finished_voices(frame);
        self.last_frame = frame;
        self.has_processed_frame = true;
        Ok(())
    }

    fn retire_finished_voices(&mut self, frame: SampleFrame) {
        let finished_ids: Vec<VoiceId> = self
            .voices
            .iter()
            .filter_map(|(&id, voice)| {
                if voice.is_finished_at(frame) {
                    Some(id)
                } else {
                    None
                }
            })
            .collect();
        for id in finished_ids {
            self.voices.remove(&id);
        }
    }

    fn initiate_voice_choke(
        &mut self,
        voice_id: VoiceId,
        frame: SampleFrame,
        fade_out_samples: u64,
        curve: FadeOutCurve,
        reason: ChokeReason,
    ) -> Option<ChokedVoiceRecord> {
        let voice = self.voices.get_mut(&voice_id)?;
        let current_gain = voice.gain_at(frame);
        if current_gain <= 0.0 {
            voice.status = VoiceStatus::Finished;
            return None;
        }
        if let VoiceStatus::FadingOut {
            start_frame,
            duration_samples,
            ..
        } = voice.status
        {
            let existing_end = start_frame.0.saturating_add(duration_samples);
            let candidate_end = frame.0.saturating_add(fade_out_samples);
            if existing_end <= candidate_end {
                return None;
            }
        }
        let pad = voice.pad;
        if fade_out_samples == 0 {
            voice.status = VoiceStatus::Finished;
        } else {
            voice.status = VoiceStatus::FadingOut {
                start_frame: frame,
                duration_samples: fade_out_samples,
                start_gain: current_gain,
                curve,
                reason,
            };
        }
        Some(ChokedVoiceRecord {
            voice_id,
            pad,
            reason,
            fade_out_samples,
            curve,
        })
    }

    fn select_victim_for_polyphony_steal(&self, pad: PadId) -> Option<VoiceId> {
        let mut candidates: Vec<&ActiveVoice> = self
            .voices
            .values()
            .filter(|v| v.pad == pad && matches!(v.status, VoiceStatus::Active))
            .collect();
        if candidates.is_empty() {
            return None;
        }
        match self.steal_policy {
            VoiceStealPolicy::OldestVoice => {
                candidates.sort_by(|a, b| {
                    a.started_frame
                        .cmp(&b.started_frame)
                        .then_with(|| a.id.cmp(&b.id))
                });
            }
            VoiceStealPolicy::QuietestVoice => {
                candidates.sort_by(|a, b| {
                    a.velocity
                        .cmp(&b.velocity)
                        .then_with(|| a.started_frame.cmp(&b.started_frame))
                        .then_with(|| a.id.cmp(&b.id))
                });
            }
        }
        Some(candidates[0].id)
    }

    pub fn process_frame(
        &mut self,
        frame: SampleFrame,
        triggers: &[TriggerEvent],
        hihat_cc4_update: Option<u8>,
    ) -> Result<EngineStepReport, ChokeSpecError> {
        if self.has_processed_frame && frame < self.last_frame {
            return Err(ChokeSpecError::NonMonotonicFrame {
                current: self.last_frame,
                received: frame,
            });
        }
        if let Some(cc4) = hihat_cc4_update {
            validate_cc_value(cc4)?;
        }

        let delta_samples = if self.has_processed_frame {
            frame.0 - self.last_frame.0
        } else {
            0
        };

        self.retire_finished_voices(frame);

        let arbitration =
            arbitrate_same_frame(frame, triggers, &self.matrix, self.priority_policy)?;
        let mut choked_voices = Vec::new();
        let mut spawned_voices = Vec::new();

        let effective_cc4 = hihat_cc4_update
            .or_else(|| arbitration.accepted.iter().rev().find_map(|e| e.hihat_cc4));

        let hihat_state = if let Some(mapper) = self.hihat_mapper.clone() {
            let previous_openness = self.current_hihat_openness;
            let raw_cc4 = effective_cc4.unwrap_or(self.current_hihat_cc4);
            let target_openness = mapper.cc4_to_openness(raw_cc4)?;
            let next_openness = if effective_cc4.is_some() && !self.has_processed_frame {
                target_openness
            } else {
                mapper.smooth_openness(
                    previous_openness,
                    target_openness,
                    delta_samples,
                    self.sample_rate_hz,
                )?
            };
            self.current_hihat_cc4 = raw_cc4;
            self.current_hihat_openness = next_openness;

            if mapper.should_trigger_pedal_choke(previous_openness, next_openness) {
                let fade_samples = fade_out_ms_to_samples(
                    mapper.config().pedal_choke_fade_ms,
                    self.sample_rate_hz,
                )?;
                let ceiling = mapper.config().choke_openness_ceiling;
                let victim_ids: Vec<VoiceId> = self
                    .voices
                    .values()
                    .filter(|v| {
                        self.hihat_pads.contains(&v.pad)
                            && !matches!(v.status, VoiceStatus::Finished)
                            && v.openness.is_some_and(|o| o > ceiling)
                    })
                    .map(|v| v.id)
                    .collect();
                for vid in victim_ids {
                    if let Some(rec) = self.initiate_voice_choke(
                        vid,
                        frame,
                        fade_samples,
                        FadeOutCurve::EqualPower,
                        ChokeReason::HiHatPedalClose,
                    ) {
                        choked_voices.push(rec);
                    }
                }
            }

            Some(mapper.state_from_openness(raw_cc4, next_openness))
        } else {
            None
        };

        for event in &arbitration.accepted {
            let targets = self.matrix.resolve_choke_targets(event.pad);
            for (victim_pad, spec) in targets {
                let fade_samples = fade_out_ms_to_samples(spec.fade_out_ms, self.sample_rate_hz)?;
                let victim_ids: Vec<VoiceId> = self
                    .voices
                    .values()
                    .filter(|v| v.pad == victim_pad && !matches!(v.status, VoiceStatus::Finished))
                    .map(|v| v.id)
                    .collect();
                for vid in victim_ids {
                    if let Some(rec) =
                        self.initiate_voice_choke(vid, frame, fade_samples, spec.curve, spec.reason)
                    {
                        choked_voices.push(rec);
                    }
                }
            }

            let pad_config = self.matrix.effective_pad_config(event.pad);
            let steal_fade_samples =
                fade_out_ms_to_samples(pad_config.steal_fade_out_ms, self.sample_rate_hz)?;
            while self.active_voice_count(event.pad) >= pad_config.max_polyphony {
                if let Some(victim_id) = self.select_victim_for_polyphony_steal(event.pad) {
                    if let Some(rec) = self.initiate_voice_choke(
                        victim_id,
                        frame,
                        steal_fade_samples,
                        pad_config.fade_curve,
                        ChokeReason::PolyphonySteal,
                    ) {
                        choked_voices.push(rec);
                    }
                } else {
                    break;
                }
            }

            let voice_openness = if self.hihat_pads.contains(&event.pad) {
                Some(self.current_hihat_openness)
            } else {
                None
            };
            let voice_id = VoiceId(self.next_voice_id);
            self.next_voice_id += 1;
            self.voices.insert(
                voice_id,
                ActiveVoice {
                    id: voice_id,
                    pad: event.pad,
                    started_frame: frame,
                    velocity: event.velocity,
                    openness: voice_openness,
                    status: VoiceStatus::Active,
                },
            );
            spawned_voices.push(voice_id);
        }

        self.retire_finished_voices(frame);
        self.last_frame = frame;
        self.has_processed_frame = true;

        Ok(EngineStepReport {
            frame,
            arbitration,
            spawned_voices,
            choked_voices,
            hihat_state,
        })
    }
}

#[cfg(test)]
mod tests;
