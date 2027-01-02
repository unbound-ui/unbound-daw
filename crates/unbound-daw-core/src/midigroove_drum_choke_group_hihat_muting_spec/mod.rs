use core::f64::consts::PI;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_NOTE: u8 = 127;
const MAX_VELOCITY: u8 = 127;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_RELEASE_US: u32 = 500;
const MAX_RELEASE_US: u32 = 500_000;
const DEFAULT_MIN_FADE_SAMPLES: u32 = 16;
const MAX_VOICE_LIMIT: usize = 256;
const GM_CLOSED_HIHAT_NOTE: u8 = 42;
const GM_PEDAL_HIHAT_NOTE: u8 = 44;
const GM_OPEN_HIHAT_NOTE: u8 = 46;
const GM_CRASH_CYMBAL_1_NOTE: u8 = 49;
const GM_SPLASH_CYMBAL_NOTE: u8 = 55;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChokeGroupSpecError {
    InvalidMidiNote { note: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidReleaseMs { release_ms_text: String },
    InvalidReleaseUs { release_us: u32 },
    InvalidMinFadeSamples { min_fade_samples: u32 },
    InvalidVoiceLimit { max_voices: usize },
    InvalidMaxLayers { max_layers: usize },
    InvalidGroupId { group_id: u16 },
    GroupNotFound { group_id: u16 },
    SelfChokeDisallowed { note: u8 },
    NonMonotonicSampleFrame { previous: u64, current: u64 },
}

impl fmt::Display for ChokeGroupSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiNote { note } => {
                write!(f, "无效的 MIDI 音符编号：{}，合法范围为 0..=127", note)
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "无效的触发力度：{}，合法范围为 1..=127", velocity)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "无效的采样率：{} Hz，合法范围为 {}..={} Hz",
                    sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidReleaseMs { release_ms_text } => {
                write!(
                    f,
                    "无效的防爆音截断淡出时长：{} ms，必须为有限数值且位于 0.5..=500.0 ms",
                    release_ms_text
                )
            }
            Self::InvalidReleaseUs { release_us } => {
                write!(
                    f,
                    "无效的防爆音截断淡出微秒值：{} us，合法范围为 {}..={} us",
                    release_us, MIN_RELEASE_US, MAX_RELEASE_US
                )
            }
            Self::InvalidMinFadeSamples { min_fade_samples } => {
                write!(
                    f,
                    "无效的最小淡出采样数：{}，合法范围为 1..=4096",
                    min_fade_samples
                )
            }
            Self::InvalidVoiceLimit { max_voices } => {
                write!(
                    f,
                    "无效的声部上限：{}，合法范围为 1..={}",
                    max_voices, MAX_VOICE_LIMIT
                )
            }
            Self::InvalidMaxLayers { max_layers } => {
                write!(
                    f,
                    "无效的同音高最大叠加层数：{}，合法范围为 1..={}",
                    max_layers, MAX_VOICE_LIMIT
                )
            }
            Self::InvalidGroupId { group_id } => {
                write!(f, "无效的消音组编号：{}，消音组编号必须大于 0", group_id)
            }
            Self::GroupNotFound { group_id } => {
                write!(f, "未找到指定的消音组编号：{}", group_id)
            }
            Self::SelfChokeDisallowed { note } => {
                write!(
                    f,
                    "显式消音规则不允许将音符 {} 指向自身，请改用同音高策略配置自截断",
                    note
                )
            }
            Self::NonMonotonicSampleFrame { previous, current } => {
                write!(
                    f,
                    "事件采样帧未按单调非递减顺序排列：前序采样帧 {} 大于当前采样帧 {}",
                    previous, current
                )
            }
        }
    }
}

impl Error for ChokeGroupSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChokeMemberRole {
    SenderOnly,
    ReceiverOnly,
    Bidirectional,
}

impl ChokeMemberRole {
    pub fn can_send(self) -> bool {
        matches!(self, Self::SenderOnly | Self::Bidirectional)
    }

    pub fn can_receive(self) -> bool {
        matches!(self, Self::ReceiverOnly | Self::Bidirectional)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChokeDirection {
    Unidirectional,
    Bidirectional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SamePitchPolicy {
    AllowOverlap,
    ChokeSelf,
    MaxPolyphonyPerPitch { max_layers: usize },
}

impl SamePitchPolicy {
    pub fn validate(self) -> Result<(), ChokeGroupSpecError> {
        match self {
            Self::AllowOverlap | Self::ChokeSelf => Ok(()),
            Self::MaxPolyphonyPerPitch { max_layers } => {
                if max_layers == 0 || max_layers > MAX_VOICE_LIMIT {
                    return Err(ChokeGroupSpecError::InvalidMaxLayers { max_layers });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChokeReleaseCurve {
    Linear,
    EqualPowerCosine,
    ExponentialFast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChokeReleaseParams {
    pub release_us: u32,
    pub curve: ChokeReleaseCurve,
    pub min_fade_samples: u32,
}

impl ChokeReleaseParams {
    pub fn from_ms(release_ms: f64, curve: ChokeReleaseCurve) -> Result<Self, ChokeGroupSpecError> {
        if !release_ms.is_finite() || !(0.5..=500.0).contains(&release_ms) {
            return Err(ChokeGroupSpecError::InvalidReleaseMs {
                release_ms_text: format!("{:.3}", release_ms),
            });
        }
        let release_us = (release_ms * 1000.0).round() as u32;
        Self::from_us(release_us, curve, DEFAULT_MIN_FADE_SAMPLES)
    }

    pub fn from_us(
        release_us: u32,
        curve: ChokeReleaseCurve,
        min_fade_samples: u32,
    ) -> Result<Self, ChokeGroupSpecError> {
        if !(MIN_RELEASE_US..=MAX_RELEASE_US).contains(&release_us) {
            return Err(ChokeGroupSpecError::InvalidReleaseUs { release_us });
        }
        if min_fade_samples == 0 || min_fade_samples > 4096 {
            return Err(ChokeGroupSpecError::InvalidMinFadeSamples { min_fade_samples });
        }
        Ok(Self {
            release_us,
            curve,
            min_fade_samples,
        })
    }

    pub fn release_ms(self) -> f64 {
        f64::from(self.release_us) / 1000.0
    }

    pub fn release_samples(self, sample_rate_hz: u32) -> Result<u32, ChokeGroupSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        let numerator = u128::from(self.release_us) * u128::from(sample_rate_hz);
        let rounded = (numerator + 500_000) / 1_000_000;
        let computed = saturate_u128_to_u32(rounded);
        Ok(computed.max(self.min_fade_samples))
    }

    pub fn gain_at_sample(self, elapsed_samples: u32, total_fade_samples: u32) -> f64 {
        if total_fade_samples == 0 || elapsed_samples >= total_fade_samples {
            return 0.0;
        }
        if elapsed_samples == 0 {
            return 1.0;
        }
        let t = (f64::from(elapsed_samples) / f64::from(total_fade_samples)).clamp(0.0, 1.0);
        let raw = match self.curve {
            ChokeReleaseCurve::Linear => 1.0 - t,
            ChokeReleaseCurve::EqualPowerCosine => 0.5 * (1.0 + (PI * t).cos()),
            ChokeReleaseCurve::ExponentialFast => {
                let one_minus_t = 1.0 - t;
                one_minus_t * one_minus_t
            }
        };
        raw.clamp(0.0, 1.0)
    }
}

fn saturate_u128_to_u32(value: u128) -> u32 {
    match u32::try_from(value) {
        Ok(v) => v,
        Err(_) => u32::MAX,
    }
}

fn saturate_u64_to_u32(value: u64) -> u32 {
    match u32::try_from(value) {
        Ok(v) => v,
        Err(_) => u32::MAX,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChokeGroupMember {
    pub midi_note: u8,
    pub role: ChokeMemberRole,
    pub priority: u8,
    pub same_pitch_policy: SamePitchPolicy,
    pub release_override: Option<ChokeReleaseParams>,
}

impl ChokeGroupMember {
    pub fn new(
        midi_note: u8,
        role: ChokeMemberRole,
        priority: u8,
        same_pitch_policy: SamePitchPolicy,
        release_override: Option<ChokeReleaseParams>,
    ) -> Result<Self, ChokeGroupSpecError> {
        validate_midi_note(midi_note)?;
        same_pitch_policy.validate()?;
        Ok(Self {
            midi_note,
            role,
            priority,
            same_pitch_policy,
            release_override,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChokeGroupConfig {
    pub group_id: u16,
    pub name: String,
    pub default_release: ChokeReleaseParams,
    pub members: BTreeMap<u8, ChokeGroupMember>,
}

impl ChokeGroupConfig {
    pub fn new(
        group_id: u16,
        name: impl Into<String>,
        default_release: ChokeReleaseParams,
    ) -> Result<Self, ChokeGroupSpecError> {
        if group_id == 0 {
            return Err(ChokeGroupSpecError::InvalidGroupId { group_id });
        }
        Ok(Self {
            group_id,
            name: name.into(),
            default_release,
            members: BTreeMap::new(),
        })
    }

    pub fn insert_member(&mut self, member: ChokeGroupMember) -> Result<(), ChokeGroupSpecError> {
        validate_midi_note(member.midi_note)?;
        member.same_pitch_policy.validate()?;
        self.members.insert(member.midi_note, member);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChokeMatrixRule {
    pub sender_note: u8,
    pub receiver_note: u8,
    pub direction: ChokeDirection,
    pub release: ChokeReleaseParams,
}

impl ChokeMatrixRule {
    pub fn new(
        sender_note: u8,
        receiver_note: u8,
        direction: ChokeDirection,
        release: ChokeReleaseParams,
    ) -> Result<Self, ChokeGroupSpecError> {
        validate_midi_note(sender_note)?;
        validate_midi_note(receiver_note)?;
        if sender_note == receiver_note {
            return Err(ChokeGroupSpecError::SelfChokeDisallowed { note: sender_note });
        }
        Ok(Self {
            sender_note,
            receiver_note,
            direction,
            release,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumChokeMatrix {
    pub groups: BTreeMap<u16, ChokeGroupConfig>,
    pub explicit_rules: BTreeMap<(u8, u8), ChokeReleaseParams>,
    pub same_pitch_policies: BTreeMap<u8, SamePitchPolicy>,
    pub note_priorities: BTreeMap<u8, u8>,
    pub default_release: ChokeReleaseParams,
}

impl DrumChokeMatrix {
    pub fn new(default_release: ChokeReleaseParams) -> Self {
        Self {
            groups: BTreeMap::new(),
            explicit_rules: BTreeMap::new(),
            same_pitch_policies: BTreeMap::new(),
            note_priorities: BTreeMap::new(),
            default_release,
        }
    }

    pub fn standard_gm_hihat_and_cymbal_preset() -> Self {
        let default_release = ChokeReleaseParams {
            release_us: 10_000,
            curve: ChokeReleaseCurve::EqualPowerCosine,
            min_fade_samples: DEFAULT_MIN_FADE_SAMPLES,
        };
        let closed_release = ChokeReleaseParams {
            release_us: 6_000,
            curve: ChokeReleaseCurve::EqualPowerCosine,
            min_fade_samples: DEFAULT_MIN_FADE_SAMPLES,
        };
        let pedal_release = ChokeReleaseParams {
            release_us: 8_000,
            curve: ChokeReleaseCurve::EqualPowerCosine,
            min_fade_samples: DEFAULT_MIN_FADE_SAMPLES,
        };
        let cymbal_release = ChokeReleaseParams {
            release_us: 18_000,
            curve: ChokeReleaseCurve::ExponentialFast,
            min_fade_samples: DEFAULT_MIN_FADE_SAMPLES,
        };

        let mut matrix = Self::new(default_release);

        let mut hihat_members = BTreeMap::new();
        hihat_members.insert(
            GM_CLOSED_HIHAT_NOTE,
            ChokeGroupMember {
                midi_note: GM_CLOSED_HIHAT_NOTE,
                role: ChokeMemberRole::SenderOnly,
                priority: 90,
                same_pitch_policy: SamePitchPolicy::AllowOverlap,
                release_override: Some(closed_release),
            },
        );
        hihat_members.insert(
            GM_PEDAL_HIHAT_NOTE,
            ChokeGroupMember {
                midi_note: GM_PEDAL_HIHAT_NOTE,
                role: ChokeMemberRole::Bidirectional,
                priority: 80,
                same_pitch_policy: SamePitchPolicy::AllowOverlap,
                release_override: Some(pedal_release),
            },
        );
        hihat_members.insert(
            GM_OPEN_HIHAT_NOTE,
            ChokeGroupMember {
                midi_note: GM_OPEN_HIHAT_NOTE,
                role: ChokeMemberRole::ReceiverOnly,
                priority: 50,
                same_pitch_policy: SamePitchPolicy::AllowOverlap,
                release_override: None,
            },
        );

        matrix.groups.insert(
            1,
            ChokeGroupConfig {
                group_id: 1,
                name: String::from("踩镲互斥消音组"),
                default_release,
                members: hihat_members,
            },
        );

        let mut cymbal_members = BTreeMap::new();
        cymbal_members.insert(
            GM_CRASH_CYMBAL_1_NOTE,
            ChokeGroupMember {
                midi_note: GM_CRASH_CYMBAL_1_NOTE,
                role: ChokeMemberRole::Bidirectional,
                priority: 65,
                same_pitch_policy: SamePitchPolicy::MaxPolyphonyPerPitch { max_layers: 2 },
                release_override: Some(cymbal_release),
            },
        );
        cymbal_members.insert(
            GM_SPLASH_CYMBAL_NOTE,
            ChokeGroupMember {
                midi_note: GM_SPLASH_CYMBAL_NOTE,
                role: ChokeMemberRole::Bidirectional,
                priority: 60,
                same_pitch_policy: SamePitchPolicy::AllowOverlap,
                release_override: Some(cymbal_release),
            },
        );

        matrix.groups.insert(
            2,
            ChokeGroupConfig {
                group_id: 2,
                name: String::from("吊镲双向消音组"),
                default_release: cymbal_release,
                members: cymbal_members,
            },
        );

        matrix
    }

    pub fn upsert_group(&mut self, group: ChokeGroupConfig) -> Result<(), ChokeGroupSpecError> {
        if group.group_id == 0 {
            return Err(ChokeGroupSpecError::InvalidGroupId {
                group_id: group.group_id,
            });
        }
        for (&note, member) in &group.members {
            validate_midi_note(note)?;
            validate_midi_note(member.midi_note)?;
            member.same_pitch_policy.validate()?;
        }
        self.groups.insert(group.group_id, group);
        Ok(())
    }

    pub fn remove_group(&mut self, group_id: u16) -> Result<ChokeGroupConfig, ChokeGroupSpecError> {
        match self.groups.remove(&group_id) {
            Some(group) => Ok(group),
            None => Err(ChokeGroupSpecError::GroupNotFound { group_id }),
        }
    }

    pub fn add_matrix_rule(&mut self, rule: ChokeMatrixRule) -> Result<(), ChokeGroupSpecError> {
        validate_midi_note(rule.sender_note)?;
        validate_midi_note(rule.receiver_note)?;
        if rule.sender_note == rule.receiver_note {
            return Err(ChokeGroupSpecError::SelfChokeDisallowed {
                note: rule.sender_note,
            });
        }
        self.explicit_rules
            .insert((rule.sender_note, rule.receiver_note), rule.release);
        if rule.direction == ChokeDirection::Bidirectional {
            self.explicit_rules
                .insert((rule.receiver_note, rule.sender_note), rule.release);
        }
        Ok(())
    }

    pub fn set_same_pitch_policy(
        &mut self,
        midi_note: u8,
        policy: SamePitchPolicy,
    ) -> Result<(), ChokeGroupSpecError> {
        validate_midi_note(midi_note)?;
        policy.validate()?;
        self.same_pitch_policies.insert(midi_note, policy);
        Ok(())
    }

    pub fn set_note_priority(
        &mut self,
        midi_note: u8,
        priority: u8,
    ) -> Result<(), ChokeGroupSpecError> {
        validate_midi_note(midi_note)?;
        self.note_priorities.insert(midi_note, priority);
        Ok(())
    }

    pub fn effective_priority(&self, midi_note: u8) -> u8 {
        if let Some(&explicit) = self.note_priorities.get(&midi_note) {
            return explicit;
        }
        let mut best: Option<u8> = None;
        for group in self.groups.values() {
            if let Some(member) = group.members.get(&midi_note) {
                best = Some(match best {
                    Some(prev) => prev.max(member.priority),
                    None => member.priority,
                });
            }
        }
        match best {
            Some(value) => value,
            None => 50,
        }
    }

    pub fn effective_same_pitch_policy(&self, midi_note: u8) -> SamePitchPolicy {
        if let Some(&explicit) = self.same_pitch_policies.get(&midi_note) {
            return explicit;
        }
        for group in self.groups.values() {
            if let Some(member) = group.members.get(&midi_note) {
                return member.same_pitch_policy;
            }
        }
        SamePitchPolicy::AllowOverlap
    }

    pub fn effective_same_pitch_release(&self, midi_note: u8) -> ChokeReleaseParams {
        for group in self.groups.values() {
            if let Some(member) = group.members.get(&midi_note) {
                return match member.release_override {
                    Some(params) => params,
                    None => group.default_release,
                };
            }
        }
        self.default_release
    }

    pub fn resolve_choke_targets(&self, sender_note: u8) -> BTreeMap<u8, ChokeReleaseParams> {
        let mut targets: BTreeMap<u8, ChokeReleaseParams> = BTreeMap::new();

        for group in self.groups.values() {
            let Some(sender) = group.members.get(&sender_note) else {
                continue;
            };
            if !sender.role.can_send() {
                continue;
            }
            let release = match sender.release_override {
                Some(params) => params,
                None => group.default_release,
            };
            for (&receiver_note, receiver) in &group.members {
                if receiver_note == sender_note || !receiver.role.can_receive() {
                    continue;
                }
                match targets.get(&receiver_note).copied() {
                    Some(existing) if existing.release_us <= release.release_us => {}
                    _ => {
                        targets.insert(receiver_note, release);
                    }
                }
            }
        }

        for (&(rule_sender, rule_receiver), &release) in &self.explicit_rules {
            if rule_sender == sender_note && rule_receiver != sender_note {
                targets.insert(rule_receiver, release);
            }
        }

        targets
    }

    pub fn can_choke(&self, sender_note: u8, receiver_note: u8) -> Option<ChokeReleaseParams> {
        if sender_note == receiver_note {
            return match self.effective_same_pitch_policy(sender_note) {
                SamePitchPolicy::AllowOverlap => None,
                SamePitchPolicy::ChokeSelf | SamePitchPolicy::MaxPolyphonyPerPitch { .. } => {
                    Some(self.effective_same_pitch_release(sender_note))
                }
            };
        }
        self.resolve_choke_targets(sender_note)
            .get(&receiver_note)
            .copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumTriggerEvent {
    pub event_id: u64,
    pub sample_frame: u64,
    pub midi_note: u8,
    pub velocity: u8,
    pub priority_override: Option<u8>,
}

impl DrumTriggerEvent {
    pub fn new(
        event_id: u64,
        sample_frame: u64,
        midi_note: u8,
        velocity: u8,
    ) -> Result<Self, ChokeGroupSpecError> {
        validate_midi_note(midi_note)?;
        validate_velocity(velocity)?;
        Ok(Self {
            event_id,
            sample_frame,
            midi_note,
            velocity,
            priority_override: None,
        })
    }

    pub fn with_priority_override(mut self, priority: u8) -> Self {
        self.priority_override = Some(priority);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VoiceLifecycleState {
    Playing,
    Choking {
        started_frame: u64,
        fade_samples: u32,
        curve: ChokeReleaseCurve,
        start_gain: f64,
        choked_by_event_id: u64,
    },
    Finished {
        ended_frame: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveDrumVoice {
    pub voice_id: u64,
    pub source_event_id: u64,
    pub midi_note: u8,
    pub velocity: u8,
    pub priority: u8,
    pub triggered_frame: u64,
    pub state: VoiceLifecycleState,
}

impl ActiveDrumVoice {
    pub fn gain_at_frame(&self, sample_frame: u64) -> f64 {
        match self.state {
            VoiceLifecycleState::Playing => 1.0,
            VoiceLifecycleState::Finished { .. } => 0.0,
            VoiceLifecycleState::Choking {
                started_frame,
                fade_samples,
                curve,
                start_gain,
                ..
            } => {
                if sample_frame <= started_frame {
                    return start_gain.clamp(0.0, 1.0);
                }
                let elapsed_u64 = sample_frame.saturating_sub(started_frame);
                let elapsed = saturate_u64_to_u32(elapsed_u64);
                let params = ChokeReleaseParams {
                    release_us: MIN_RELEASE_US,
                    curve,
                    min_fade_samples: 1,
                };
                (start_gain * params.gain_at_sample(elapsed, fade_samples)).clamp(0.0, 1.0)
            }
        }
    }

    pub fn is_choke_complete(&self, sample_frame: u64) -> bool {
        match self.state {
            VoiceLifecycleState::Playing => false,
            VoiceLifecycleState::Finished { .. } => true,
            VoiceLifecycleState::Choking {
                started_frame,
                fade_samples,
                ..
            } => sample_frame >= started_frame.saturating_add(u64::from(fade_samples)),
        }
    }

    fn remaining_fade_samples(&self, sample_frame: u64) -> Option<u32> {
        match self.state {
            VoiceLifecycleState::Choking {
                started_frame,
                fade_samples,
                ..
            } => {
                let end_frame = started_frame.saturating_add(u64::from(fade_samples));
                let rem = end_frame.saturating_sub(sample_frame);
                Some(saturate_u64_to_u32(rem))
            }
            VoiceLifecycleState::Playing | VoiceLifecycleState::Finished { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChokeTransitionReason {
    ChokeMatrixCrossPitch,
    SamePitchSelfChoke,
    SamePitchLayerOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChokeTransitionRecord {
    pub victim_voice_id: u64,
    pub victim_note: u8,
    pub sender_event_id: u64,
    pub sender_note: u8,
    pub sample_frame: u64,
    pub fade_samples: u32,
    pub curve: ChokeReleaseCurve,
    pub start_gain: f64,
    pub reason: ChokeTransitionReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceReclamationReason {
    FadeCompleted,
    VoiceLimitChokingVictim,
    VoiceLimitPrioritySteal,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceReclamationRecord {
    pub voice_id: u64,
    pub midi_note: u8,
    pub priority: u8,
    pub sample_frame: u64,
    pub gain_at_reclamation: f64,
    pub reason: VoiceReclamationReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerOutcome {
    Started {
        voice_id: u64,
    },
    SuppressedBySimultaneousChoke {
        winner_event_id: u64,
        winner_note: u8,
    },
    SuppressedBySimultaneousSamePitch {
        winner_event_id: u64,
    },
    RejectedByVoiceLimit {
        min_active_priority: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerDecision {
    pub event_id: u64,
    pub sample_frame: u64,
    pub midi_note: u8,
    pub effective_priority: u8,
    pub outcome: TriggerOutcome,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchProcessResult {
    pub decisions: Vec<TriggerDecision>,
    pub choke_transitions: Vec<ChokeTransitionRecord>,
    pub reclamations: Vec<VoiceReclamationRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChokeEngineConfig {
    pub sample_rate_hz: u32,
    pub max_voices: usize,
}

impl ChokeEngineConfig {
    pub fn new(sample_rate_hz: u32, max_voices: usize) -> Result<Self, ChokeGroupSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        if max_voices == 0 || max_voices > MAX_VOICE_LIMIT {
            return Err(ChokeGroupSpecError::InvalidVoiceLimit { max_voices });
        }
        Ok(Self {
            sample_rate_hz,
            max_voices,
        })
    }
}

#[derive(Debug, Clone)]
pub struct DrumChokeEngine {
    config: ChokeEngineConfig,
    matrix: DrumChokeMatrix,
    active_voices: BTreeMap<u64, ActiveDrumVoice>,
    next_voice_id: u64,
    last_processed_frame: Option<u64>,
}

impl DrumChokeEngine {
    pub fn new(
        config: ChokeEngineConfig,
        matrix: DrumChokeMatrix,
    ) -> Result<Self, ChokeGroupSpecError> {
        validate_sample_rate(config.sample_rate_hz)?;
        if config.max_voices == 0 || config.max_voices > MAX_VOICE_LIMIT {
            return Err(ChokeGroupSpecError::InvalidVoiceLimit {
                max_voices: config.max_voices,
            });
        }
        Ok(Self {
            config,
            matrix,
            active_voices: BTreeMap::new(),
            next_voice_id: 1,
            last_processed_frame: None,
        })
    }

    pub fn config(&self) -> ChokeEngineConfig {
        self.config
    }

    pub fn matrix(&self) -> &DrumChokeMatrix {
        &self.matrix
    }

    pub fn matrix_mut(&mut self) -> &mut DrumChokeMatrix {
        &mut self.matrix
    }

    pub fn active_voices(&self) -> &BTreeMap<u64, ActiveDrumVoice> {
        &self.active_voices
    }

    pub fn active_voice_count(&self) -> usize {
        self.active_voices.len()
    }

    pub fn advance_to_frame(
        &mut self,
        sample_frame: u64,
    ) -> Result<Vec<VoiceReclamationRecord>, ChokeGroupSpecError> {
        if let Some(previous) = self.last_processed_frame {
            if sample_frame < previous {
                return Err(ChokeGroupSpecError::NonMonotonicSampleFrame {
                    previous,
                    current: sample_frame,
                });
            }
        }
        self.last_processed_frame = Some(sample_frame);
        Ok(self.reclaim_completed_fades(sample_frame))
    }

    pub fn sample_voice_gains(&self, sample_frame: u64) -> BTreeMap<u64, f64> {
        let mut gains = BTreeMap::new();
        for (&voice_id, voice) in &self.active_voices {
            gains.insert(voice_id, voice.gain_at_frame(sample_frame));
        }
        gains
    }

    pub fn process_batch(
        &mut self,
        events: &[DrumTriggerEvent],
    ) -> Result<BatchProcessResult, ChokeGroupSpecError> {
        let mut previous_frame = self.last_processed_frame;
        for event in events {
            validate_midi_note(event.midi_note)?;
            validate_velocity(event.velocity)?;
            if let Some(prev) = previous_frame {
                if event.sample_frame < prev {
                    return Err(ChokeGroupSpecError::NonMonotonicSampleFrame {
                        previous: prev,
                        current: event.sample_frame,
                    });
                }
            }
            previous_frame = Some(event.sample_frame);
        }

        let mut decisions = Vec::with_capacity(events.len());
        let mut choke_transitions = Vec::new();
        let mut reclamations = Vec::new();

        let mut cursor = 0;
        while cursor < events.len() {
            let current_frame = events[cursor].sample_frame;
            let mut end = cursor + 1;
            while end < events.len() && events[end].sample_frame == current_frame {
                end += 1;
            }

            let finished = self.reclaim_completed_fades(current_frame);
            reclamations.extend(finished);

            self.process_simultaneous_slice(
                current_frame,
                &events[cursor..end],
                &mut decisions,
                &mut choke_transitions,
                &mut reclamations,
            )?;

            self.last_processed_frame = Some(current_frame);
            cursor = end;
        }

        Ok(BatchProcessResult {
            decisions,
            choke_transitions,
            reclamations,
        })
    }

    fn process_simultaneous_slice(
        &mut self,
        sample_frame: u64,
        slice: &[DrumTriggerEvent],
        decisions: &mut Vec<TriggerDecision>,
        choke_transitions: &mut Vec<ChokeTransitionRecord>,
        reclamations: &mut Vec<VoiceReclamationRecord>,
    ) -> Result<(), ChokeGroupSpecError> {
        let mut ranked: Vec<(DrumTriggerEvent, u8)> = slice
            .iter()
            .copied()
            .map(|event| {
                let eff_prio = match event.priority_override {
                    Some(p) => p,
                    None => self.matrix.effective_priority(event.midi_note),
                };
                (event, eff_prio)
            })
            .collect();

        ranked.sort_by(|(ev_a, prio_a), (ev_b, prio_b)| {
            prio_b
                .cmp(prio_a)
                .then_with(|| ev_b.velocity.cmp(&ev_a.velocity))
                .then_with(|| ev_a.midi_note.cmp(&ev_b.midi_note))
                .then_with(|| ev_a.event_id.cmp(&ev_b.event_id))
        });

        let mut accepted_in_frame: Vec<(u64, u8)> = Vec::new();
        let mut accepted_same_pitch_counts: BTreeMap<u8, usize> = BTreeMap::new();

        for (event, effective_priority) in ranked {
            let mut suppressed_by_cross: Option<(u64, u8)> = None;
            for &(winner_event_id, winner_note) in &accepted_in_frame {
                if winner_note != event.midi_note
                    && self
                        .matrix
                        .can_choke(winner_note, event.midi_note)
                        .is_some()
                {
                    suppressed_by_cross = Some((winner_event_id, winner_note));
                    break;
                }
            }
            if let Some((winner_event_id, winner_note)) = suppressed_by_cross {
                decisions.push(TriggerDecision {
                    event_id: event.event_id,
                    sample_frame,
                    midi_note: event.midi_note,
                    effective_priority,
                    outcome: TriggerOutcome::SuppressedBySimultaneousChoke {
                        winner_event_id,
                        winner_note,
                    },
                });
                continue;
            }

            let same_pitch_policy = self.matrix.effective_same_pitch_policy(event.midi_note);
            let current_same_pitch_in_frame = match accepted_same_pitch_counts.get(&event.midi_note)
            {
                Some(&c) => c,
                None => 0,
            };
            let simultaneous_same_pitch_blocked = match same_pitch_policy {
                SamePitchPolicy::AllowOverlap => false,
                SamePitchPolicy::ChokeSelf => current_same_pitch_in_frame >= 1,
                SamePitchPolicy::MaxPolyphonyPerPitch { max_layers } => {
                    current_same_pitch_in_frame >= max_layers
                }
            };
            if simultaneous_same_pitch_blocked {
                let mut winner_id = event.event_id;
                for &(accepted_id, accepted_note) in &accepted_in_frame {
                    if accepted_note == event.midi_note {
                        winner_id = accepted_id;
                        break;
                    }
                }
                decisions.push(TriggerDecision {
                    event_id: event.event_id,
                    sample_frame,
                    midi_note: event.midi_note,
                    effective_priority,
                    outcome: TriggerOutcome::SuppressedBySimultaneousSamePitch {
                        winner_event_id: winner_id,
                    },
                });
                continue;
            }

            self.apply_chokes_for_trigger(
                event,
                sample_frame,
                &accepted_in_frame,
                choke_transitions,
            )?;

            if self.active_voices.len() >= self.config.max_voices {
                match self.try_reclaim_one_voice(sample_frame, effective_priority, event.velocity) {
                    Some(record) => reclamations.push(record),
                    None => {
                        let min_active_priority = self.min_playing_priority();
                        decisions.push(TriggerDecision {
                            event_id: event.event_id,
                            sample_frame,
                            midi_note: event.midi_note,
                            effective_priority,
                            outcome: TriggerOutcome::RejectedByVoiceLimit {
                                min_active_priority,
                            },
                        });
                        continue;
                    }
                }
            }

            let voice_id = self.next_voice_id;
            self.next_voice_id = self.next_voice_id.saturating_add(1);
            self.active_voices.insert(
                voice_id,
                ActiveDrumVoice {
                    voice_id,
                    source_event_id: event.event_id,
                    midi_note: event.midi_note,
                    velocity: event.velocity,
                    priority: effective_priority,
                    triggered_frame: sample_frame,
                    state: VoiceLifecycleState::Playing,
                },
            );
            accepted_in_frame.push((event.event_id, event.midi_note));
            accepted_same_pitch_counts.insert(event.midi_note, current_same_pitch_in_frame + 1);

            decisions.push(TriggerDecision {
                event_id: event.event_id,
                sample_frame,
                midi_note: event.midi_note,
                effective_priority,
                outcome: TriggerOutcome::Started { voice_id },
            });
        }

        Ok(())
    }

    fn apply_chokes_for_trigger(
        &mut self,
        event: DrumTriggerEvent,
        sample_frame: u64,
        accepted_in_frame: &[(u64, u8)],
        choke_transitions: &mut Vec<ChokeTransitionRecord>,
    ) -> Result<(), ChokeGroupSpecError> {
        let same_frame_event_ids: BTreeSet<u64> =
            accepted_in_frame.iter().map(|&(id, _)| id).collect();

        let cross_targets = self.matrix.resolve_choke_targets(event.midi_note);
        let cross_victims: Vec<(u64, ChokeReleaseParams)> = self
            .active_voices
            .iter()
            .filter_map(|(&voice_id, voice)| {
                if same_frame_event_ids.contains(&voice.source_event_id) {
                    return None;
                }
                cross_targets
                    .get(&voice.midi_note)
                    .copied()
                    .map(|release| (voice_id, release))
            })
            .collect();

        for (victim_id, release) in cross_victims {
            self.initiate_voice_choke(
                victim_id,
                event,
                sample_frame,
                release,
                ChokeTransitionReason::ChokeMatrixCrossPitch,
                choke_transitions,
            )?;
        }

        let same_pitch_policy = self.matrix.effective_same_pitch_policy(event.midi_note);
        match same_pitch_policy {
            SamePitchPolicy::AllowOverlap => {}
            SamePitchPolicy::ChokeSelf => {
                let release = self.matrix.effective_same_pitch_release(event.midi_note);
                let victims: Vec<u64> = self
                    .active_voices
                    .iter()
                    .filter_map(|(&voice_id, voice)| {
                        if voice.midi_note == event.midi_note
                            && !same_frame_event_ids.contains(&voice.source_event_id)
                        {
                            Some(voice_id)
                        } else {
                            None
                        }
                    })
                    .collect();
                for victim_id in victims {
                    self.initiate_voice_choke(
                        victim_id,
                        event,
                        sample_frame,
                        release,
                        ChokeTransitionReason::SamePitchSelfChoke,
                        choke_transitions,
                    )?;
                }
            }
            SamePitchPolicy::MaxPolyphonyPerPitch { max_layers } => {
                let release = self.matrix.effective_same_pitch_release(event.midi_note);
                let mut playing_same_pitch: Vec<(u64, u64)> = self
                    .active_voices
                    .iter()
                    .filter_map(|(&voice_id, voice)| {
                        if voice.midi_note == event.midi_note
                            && matches!(voice.state, VoiceLifecycleState::Playing)
                        {
                            Some((voice.triggered_frame, voice_id))
                        } else {
                            None
                        }
                    })
                    .collect();
                playing_same_pitch.sort();
                let allowed_existing = max_layers.saturating_sub(1);
                if playing_same_pitch.len() > allowed_existing {
                    let overflow_count = playing_same_pitch.len() - allowed_existing;
                    for &(_, victim_id) in playing_same_pitch.iter().take(overflow_count) {
                        self.initiate_voice_choke(
                            victim_id,
                            event,
                            sample_frame,
                            release,
                            ChokeTransitionReason::SamePitchLayerOverflow,
                            choke_transitions,
                        )?;
                    }
                }
            }
        }

        Ok(())
    }

    fn initiate_voice_choke(
        &mut self,
        victim_voice_id: u64,
        sender_event: DrumTriggerEvent,
        sample_frame: u64,
        release: ChokeReleaseParams,
        reason: ChokeTransitionReason,
        choke_transitions: &mut Vec<ChokeTransitionRecord>,
    ) -> Result<(), ChokeGroupSpecError> {
        let new_fade_samples = release.release_samples(self.config.sample_rate_hz)?;
        let Some(voice) = self.active_voices.get_mut(&victim_voice_id) else {
            return Ok(());
        };
        if matches!(voice.state, VoiceLifecycleState::Finished { .. }) {
            return Ok(());
        }
        let current_gain = voice.gain_at_frame(sample_frame);
        let effective_fade_samples = match voice.remaining_fade_samples(sample_frame) {
            Some(remaining) if remaining <= new_fade_samples => remaining.max(1),
            _ => new_fade_samples,
        };
        voice.state = VoiceLifecycleState::Choking {
            started_frame: sample_frame,
            fade_samples: effective_fade_samples,
            curve: release.curve,
            start_gain: current_gain,
            choked_by_event_id: sender_event.event_id,
        };
        choke_transitions.push(ChokeTransitionRecord {
            victim_voice_id,
            victim_note: voice.midi_note,
            sender_event_id: sender_event.event_id,
            sender_note: sender_event.midi_note,
            sample_frame,
            fade_samples: effective_fade_samples,
            curve: release.curve,
            start_gain: current_gain,
            reason,
        });
        Ok(())
    }

    fn reclaim_completed_fades(&mut self, sample_frame: u64) -> Vec<VoiceReclamationRecord> {
        let completed_ids: Vec<u64> = self
            .active_voices
            .iter()
            .filter_map(|(&voice_id, voice)| {
                if voice.is_choke_complete(sample_frame) {
                    Some(voice_id)
                } else {
                    None
                }
            })
            .collect();

        let mut records = Vec::with_capacity(completed_ids.len());
        for voice_id in completed_ids {
            if let Some(mut voice) = self.active_voices.remove(&voice_id) {
                voice.state = VoiceLifecycleState::Finished {
                    ended_frame: sample_frame,
                };
                records.push(VoiceReclamationRecord {
                    voice_id: voice.voice_id,
                    midi_note: voice.midi_note,
                    priority: voice.priority,
                    sample_frame,
                    gain_at_reclamation: 0.0,
                    reason: VoiceReclamationReason::FadeCompleted,
                });
            }
        }
        records
    }

    fn try_reclaim_one_voice(
        &mut self,
        sample_frame: u64,
        incoming_priority: u8,
        incoming_velocity: u8,
    ) -> Option<VoiceReclamationRecord> {
        let mut best_choking: Option<(u64, f64, u64)> = None;
        for (&voice_id, voice) in &self.active_voices {
            if matches!(voice.state, VoiceLifecycleState::Choking { .. }) {
                let gain = voice.gain_at_frame(sample_frame);
                let replace = match best_choking {
                    None => true,
                    Some((best_id, best_gain, best_frame)) => match gain.total_cmp(&best_gain) {
                        core::cmp::Ordering::Less => true,
                        core::cmp::Ordering::Greater => false,
                        core::cmp::Ordering::Equal => {
                            (voice.triggered_frame, voice_id) < (best_frame, best_id)
                        }
                    },
                };
                if replace {
                    best_choking = Some((voice_id, gain, voice.triggered_frame));
                }
            }
        }

        if let Some((victim_id, gain, _)) = best_choking {
            if let Some(voice) = self.active_voices.remove(&victim_id) {
                return Some(VoiceReclamationRecord {
                    voice_id: voice.voice_id,
                    midi_note: voice.midi_note,
                    priority: voice.priority,
                    sample_frame,
                    gain_at_reclamation: gain,
                    reason: VoiceReclamationReason::VoiceLimitChokingVictim,
                });
            }
        }

        let mut best_playing: Option<(u64, u8, u8, u64)> = None;
        for (&voice_id, voice) in &self.active_voices {
            if matches!(voice.state, VoiceLifecycleState::Playing) {
                let replace = match best_playing {
                    None => true,
                    Some((best_id, best_prio, best_vel, best_frame)) => {
                        (
                            voice.priority,
                            voice.velocity,
                            voice.triggered_frame,
                            voice_id,
                        ) < (best_prio, best_vel, best_frame, best_id)
                    }
                };
                if replace {
                    best_playing = Some((
                        voice_id,
                        voice.priority,
                        voice.velocity,
                        voice.triggered_frame,
                    ));
                }
            }
        }

        if let Some((victim_id, victim_prio, victim_vel, _)) = best_playing {
            let can_steal = incoming_priority > victim_prio
                || (incoming_priority == victim_prio && incoming_velocity >= victim_vel);
            if can_steal {
                if let Some(voice) = self.active_voices.remove(&victim_id) {
                    return Some(VoiceReclamationRecord {
                        voice_id: voice.voice_id,
                        midi_note: voice.midi_note,
                        priority: voice.priority,
                        sample_frame,
                        gain_at_reclamation: 1.0,
                        reason: VoiceReclamationReason::VoiceLimitPrioritySteal,
                    });
                }
            }
        }

        None
    }

    fn min_playing_priority(&self) -> u8 {
        let mut lowest: Option<u8> = None;
        for voice in self.active_voices.values() {
            if matches!(voice.state, VoiceLifecycleState::Playing) {
                lowest = Some(match lowest {
                    Some(prev) => prev.min(voice.priority),
                    None => voice.priority,
                });
            }
        }
        match lowest {
            Some(v) => v,
            None => 0,
        }
    }
}

fn validate_midi_note(note: u8) -> Result<(), ChokeGroupSpecError> {
    if note > MAX_MIDI_NOTE {
        return Err(ChokeGroupSpecError::InvalidMidiNote { note });
    }
    Ok(())
}

fn validate_velocity(velocity: u8) -> Result<(), ChokeGroupSpecError> {
    if velocity == 0 || velocity > MAX_VELOCITY {
        return Err(ChokeGroupSpecError::InvalidVelocity { velocity });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), ChokeGroupSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(ChokeGroupSpecError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
