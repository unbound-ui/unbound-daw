use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_GROUP_ID: u8 = 1;
const MAX_GROUP_ID: u8 = 64;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_VELOCITY: u8 = 127;
const MIN_PRIORITY_RANK: u8 = 1;
const MAX_PRIORITY_RANK: u8 = 100;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_RAMP_MS: u32 = 1;
const MAX_RAMP_MS: u32 = 250;
const MAX_PERMILLE: u16 = 1_000;
const DEFAULT_PPQ: u64 = 960;
const DEFAULT_BPM_MILLI: u64 = 120_000;
const MAX_MEMBERS_PER_GROUP: usize = 32;
const MAX_VOICES_PER_GROUP: usize = 16;

const GM_HIHAT_GROUP_ID: u8 = 1;
const GM_CLOSED_HIHAT_NOTE: u8 = 42;
const GM_PEDAL_HIHAT_NOTE: u8 = 44;
const GM_OPEN_HIHAT_NOTE: u8 = 46;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChokeGroupError {
    InvalidGroupId {
        group_id: u8,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidPpq {
        ppq: u64,
    },
    InvalidBpmMilli {
        bpm_milli: u64,
    },
    InvalidRampDurationMs {
        duration_ms: u32,
        min_ms: u32,
        max_ms: u32,
    },
    InvalidPriorityRank {
        rank: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidGainPermille {
        gain_permille: u16,
    },
    InvalidVoiceLimit {
        max_voices: usize,
    },
    RuleConflict {
        note: u8,
        existing_group: u8,
        requested_group: u8,
    },
    MissingPolicy {
        group_id: u8,
    },
    GroupCapacityExceeded {
        group_id: u8,
        max_members: usize,
    },
    InvalidTickOrder {
        previous_tick: u64,
        current_tick: u64,
    },
    SampleOverflow,
}

impl fmt::Display for ChokeGroupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGroupId { group_id } => {
                write!(
                    f,
                    "互斥截音组编号非法：{group_id}，允许范围为 {MIN_GROUP_ID}..={MAX_GROUP_ID}"
                )
            }
            Self::InvalidMidiNote { note } => {
                write!(
                    f,
                    "打击乐 MIDI 音高非法：{note}，允许范围为 0..={MAX_MIDI_NOTE}"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率非法：{sample_rate_hz} Hz，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}"
                )
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "PPQ 时间基准非法：{ppq}，必须大于 0")
            }
            Self::InvalidBpmMilli { bpm_milli } => {
                write!(
                    f,
                    "速度参数非法：{bpm_milli} 毫拍/分，允许范围为 20000..=400000"
                )
            }
            Self::InvalidRampDurationMs {
                duration_ms,
                min_ms,
                max_ms,
            } => {
                write!(
                    f,
                    "释放斜坡时长非法：{duration_ms} 毫秒，允许范围为 {min_ms}..={max_ms}"
                )
            }
            Self::InvalidPriorityRank { rank } => {
                write!(
                    f,
                    "截音优先级非法：{rank}，允许范围为 {MIN_PRIORITY_RANK}..={MAX_PRIORITY_RANK}"
                )
            }
            Self::InvalidChannel { channel } => {
                write!(
                    f,
                    "MIDI 通道非法：{channel}，允许范围为 0..={MAX_MIDI_CHANNEL}"
                )
            }
            Self::InvalidVelocity { velocity } => {
                write!(
                    f,
                    "打击乐力度非法：{velocity}，允许范围为 1..={MAX_MIDI_VELOCITY}"
                )
            }
            Self::InvalidGainPermille { gain_permille } => {
                write!(
                    f,
                    "增益千分比非法：{gain_permille}，允许范围为 0..={MAX_PERMILLE}"
                )
            }
            Self::InvalidVoiceLimit { max_voices } => {
                write!(
                    f,
                    "单组并发复音上限非法：{max_voices}，允许范围为 1..={MAX_VOICES_PER_GROUP}"
                )
            }
            Self::RuleConflict {
                note,
                existing_group,
                requested_group,
            } => {
                write!(
                    f,
                    "音高 {note} 已归属互斥组 {existing_group}，无法重复绑定至互斥组 {requested_group}"
                )
            }
            Self::MissingPolicy { group_id } => {
                write!(f, "互斥组 {group_id} 尚未注册组策略")
            }
            Self::GroupCapacityExceeded {
                group_id,
                max_members,
            } => {
                write!(f, "互斥组 {group_id} 成员数已达上限：{max_members}")
            }
            Self::InvalidTickOrder {
                previous_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "事件时间戳非单调递增：前一事件 {previous_tick} tick，当前事件 {current_tick} tick"
                )
            }
            Self::SampleOverflow => write!(f, "采样点换算发生整数溢出"),
        }
    }
}

impl Error for ChokeGroupError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HiHatRole {
    Closed,
    Pedal,
    HalfOpen,
    Open,
    Other,
}

impl HiHatRole {
    pub fn is_hihat(self) -> bool {
        !matches!(self, Self::Other)
    }

    pub fn default_rank(self) -> u8 {
        match self {
            Self::Closed => 90,
            Self::Pedal => 85,
            Self::HalfOpen => 65,
            Self::Open => 50,
            Self::Other => 40,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Closed => "闭踩镲",
            Self::Pedal => "踩踏踩镲",
            Self::HalfOpen => "半开踩镲",
            Self::Open => "开踩镲",
            Self::Other => "其他打击乐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RampCurveShape {
    Linear,
    Exponential,
    CosineHalf,
    FastDrop,
}

impl RampCurveShape {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性衰减",
            Self::Exponential => "指数衰减",
            Self::CosineHalf => "半余弦平滑衰减",
            Self::FastDrop => "快速下探衰减",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChokePriorityMode {
    NewestWins,
    ClosedHiHatFirst,
    HigherRankFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChokeReason {
    GroupMutexCut,
    HiHatClosedOverridesOpen,
    HiHatPedalOverridesOpen,
    HigherPriorityOverrides,
    SelfRetriggerCut,
    VoiceCapEviction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChokeRule {
    pub group_id: u8,
    pub midi_note: u8,
    pub role: HiHatRole,
    pub priority_rank: u8,
    pub release_ramp_ms: u32,
    pub ramp_curve: RampCurveShape,
    pub cut_self: bool,
    pub allow_retrigger_fade: bool,
}

impl ChokeRule {
    pub fn validate(&self, policy: &ChokeGroupPolicy) -> Result<(), ChokeGroupError> {
        validate_group_id(self.group_id)?;
        validate_midi_note(self.midi_note)?;
        if self.priority_rank < MIN_PRIORITY_RANK || self.priority_rank > MAX_PRIORITY_RANK {
            return Err(ChokeGroupError::InvalidPriorityRank {
                rank: self.priority_rank,
            });
        }
        if self.release_ramp_ms < policy.min_ramp_ms || self.release_ramp_ms > policy.max_ramp_ms {
            return Err(ChokeGroupError::InvalidRampDurationMs {
                duration_ms: self.release_ramp_ms,
                min_ms: policy.min_ramp_ms,
                max_ms: policy.max_ramp_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChokeGroupPolicy {
    pub group_id: u8,
    pub priority_mode: ChokePriorityMode,
    pub min_ramp_ms: u32,
    pub max_ramp_ms: u32,
    pub default_ramp_ms: u32,
    pub default_curve: RampCurveShape,
    pub anti_click_floor_permille: u16,
    pub max_active_voices: usize,
    pub same_tick_closed_before_open: bool,
}

impl ChokeGroupPolicy {
    pub fn new(group_id: u8) -> Result<Self, ChokeGroupError> {
        validate_group_id(group_id)?;
        Ok(Self {
            group_id,
            priority_mode: ChokePriorityMode::ClosedHiHatFirst,
            min_ramp_ms: MIN_RAMP_MS,
            max_ramp_ms: MAX_RAMP_MS,
            default_ramp_ms: 8,
            default_curve: RampCurveShape::CosineHalf,
            anti_click_floor_permille: 5,
            max_active_voices: 4,
            same_tick_closed_before_open: true,
        })
    }

    pub fn validate(&self) -> Result<(), ChokeGroupError> {
        validate_group_id(self.group_id)?;
        if self.min_ramp_ms < MIN_RAMP_MS
            || self.max_ramp_ms > MAX_RAMP_MS
            || self.min_ramp_ms > self.max_ramp_ms
        {
            return Err(ChokeGroupError::InvalidRampDurationMs {
                duration_ms: self.default_ramp_ms,
                min_ms: MIN_RAMP_MS,
                max_ms: MAX_RAMP_MS,
            });
        }
        if self.default_ramp_ms < self.min_ramp_ms || self.default_ramp_ms > self.max_ramp_ms {
            return Err(ChokeGroupError::InvalidRampDurationMs {
                duration_ms: self.default_ramp_ms,
                min_ms: self.min_ramp_ms,
                max_ms: self.max_ramp_ms,
            });
        }
        if self.anti_click_floor_permille > MAX_PERMILLE {
            return Err(ChokeGroupError::InvalidGainPermille {
                gain_permille: self.anti_click_floor_permille,
            });
        }
        if self.max_active_voices == 0 || self.max_active_voices > MAX_VOICES_PER_GROUP {
            return Err(ChokeGroupError::InvalidVoiceLimit {
                max_voices: self.max_active_voices,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumTriggerEvent {
    pub event_id: u64,
    pub tick: u64,
    pub channel: u8,
    pub midi_note: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveDrumVoice {
    pub voice_id: u64,
    pub channel: u8,
    pub group_id: u8,
    pub midi_note: u8,
    pub role: HiHatRole,
    pub priority_rank: u8,
    pub start_tick: u64,
    pub start_sample: u64,
    pub velocity: u8,
    pub is_choking: bool,
    pub choke_start_sample: u64,
    pub choke_duration_samples: u64,
    pub choke_curve: RampCurveShape,
    pub choke_start_gain_permille: u16,
}

impl ActiveDrumVoice {
    pub fn is_finished_at(&self, sample: u64) -> bool {
        if !self.is_choking {
            return false;
        }
        match self
            .choke_start_sample
            .checked_add(self.choke_duration_samples)
        {
            Some(end_sample) => sample >= end_sample,
            None => true,
        }
    }

    pub fn current_gain_permille(&self, sample: u64, floor_permille: u16) -> u16 {
        if !self.is_choking {
            return MAX_PERMILLE;
        }
        let elapsed = sample.saturating_sub(self.choke_start_sample);
        evaluate_ramp_gain_permille(
            self.choke_curve,
            self.choke_start_gain_permille,
            elapsed,
            self.choke_duration_samples,
            floor_permille,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChokeDecision {
    pub victim_voice_id: u64,
    pub victim_note: u8,
    pub attacker_event_id: u64,
    pub attacker_note: u8,
    pub group_id: u8,
    pub trigger_sample: u64,
    pub ramp_samples: u64,
    pub ramp_ms: u32,
    pub curve: RampCurveShape,
    pub reason: ChokeReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RampSamplePoint {
    pub sample_offset: u64,
    pub gain_permille: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChokeEvaluationReport {
    pub accepted_events: usize,
    pub suppressed_events: usize,
    pub choke_decisions: Vec<ChokeDecision>,
    pub active_voices: Vec<ActiveDrumVoice>,
    pub peak_active_per_group: BTreeMap<u8, usize>,
    pub ramp_samples_total: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChokeGroupSpec {
    sample_rate_hz: u32,
    ppq: u64,
    bpm_milli: u64,
    policies: BTreeMap<u8, ChokeGroupPolicy>,
    rules_by_note: BTreeMap<u8, ChokeRule>,
    members_by_group: BTreeMap<u8, BTreeSet<u8>>,
}

impl ChokeGroupSpec {
    pub fn new(sample_rate_hz: u32, ppq: u64, bpm_milli: u64) -> Result<Self, ChokeGroupError> {
        validate_sample_rate(sample_rate_hz)?;
        if ppq == 0 {
            return Err(ChokeGroupError::InvalidPpq { ppq });
        }
        if !(20_000..=400_000).contains(&bpm_milli) {
            return Err(ChokeGroupError::InvalidBpmMilli { bpm_milli });
        }
        Ok(Self {
            sample_rate_hz,
            ppq,
            bpm_milli,
            policies: BTreeMap::new(),
            rules_by_note: BTreeMap::new(),
            members_by_group: BTreeMap::new(),
        })
    }

    pub fn with_gm_hihat_defaults(sample_rate_hz: u32) -> Result<Self, ChokeGroupError> {
        let mut spec = Self::new(sample_rate_hz, DEFAULT_PPQ, DEFAULT_BPM_MILLI)?;
        let policy = ChokeGroupPolicy::new(GM_HIHAT_GROUP_ID)?;
        spec.register_policy(policy)?;
        spec.register_rule(ChokeRule {
            group_id: GM_HIHAT_GROUP_ID,
            midi_note: GM_CLOSED_HIHAT_NOTE,
            role: HiHatRole::Closed,
            priority_rank: HiHatRole::Closed.default_rank(),
            release_ramp_ms: 6,
            ramp_curve: RampCurveShape::CosineHalf,
            cut_self: true,
            allow_retrigger_fade: true,
        })?;
        spec.register_rule(ChokeRule {
            group_id: GM_HIHAT_GROUP_ID,
            midi_note: GM_PEDAL_HIHAT_NOTE,
            role: HiHatRole::Pedal,
            priority_rank: HiHatRole::Pedal.default_rank(),
            release_ramp_ms: 8,
            ramp_curve: RampCurveShape::Exponential,
            cut_self: true,
            allow_retrigger_fade: true,
        })?;
        spec.register_rule(ChokeRule {
            group_id: GM_HIHAT_GROUP_ID,
            midi_note: GM_OPEN_HIHAT_NOTE,
            role: HiHatRole::Open,
            priority_rank: HiHatRole::Open.default_rank(),
            release_ramp_ms: 10,
            ramp_curve: RampCurveShape::CosineHalf,
            cut_self: true,
            allow_retrigger_fade: true,
        })?;
        Ok(spec)
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn ppq(&self) -> u64 {
        self.ppq
    }

    pub fn bpm_milli(&self) -> u64 {
        self.bpm_milli
    }

    pub fn register_policy(&mut self, policy: ChokeGroupPolicy) -> Result<(), ChokeGroupError> {
        policy.validate()?;
        self.policies.insert(policy.group_id, policy);
        self.members_by_group.entry(policy.group_id).or_default();
        Ok(())
    }

    pub fn register_rule(&mut self, rule: ChokeRule) -> Result<(), ChokeGroupError> {
        let policy = self
            .policies
            .get(&rule.group_id)
            .ok_or(ChokeGroupError::MissingPolicy {
                group_id: rule.group_id,
            })?;
        rule.validate(policy)?;
        if let Some(existing) = self.rules_by_note.get(&rule.midi_note)
            && existing.group_id != rule.group_id
        {
            return Err(ChokeGroupError::RuleConflict {
                note: rule.midi_note,
                existing_group: existing.group_id,
                requested_group: rule.group_id,
            });
        }
        let members = self.members_by_group.entry(rule.group_id).or_default();
        if !members.contains(&rule.midi_note) && members.len() >= MAX_MEMBERS_PER_GROUP {
            return Err(ChokeGroupError::GroupCapacityExceeded {
                group_id: rule.group_id,
                max_members: MAX_MEMBERS_PER_GROUP,
            });
        }
        members.insert(rule.midi_note);
        self.rules_by_note.insert(rule.midi_note, rule);
        Ok(())
    }

    pub fn remove_rule(&mut self, midi_note: u8) -> Option<ChokeRule> {
        let removed = self.rules_by_note.remove(&midi_note)?;
        if let Some(members) = self.members_by_group.get_mut(&removed.group_id) {
            members.remove(&midi_note);
        }
        Some(removed)
    }

    pub fn policy(&self, group_id: u8) -> Option<&ChokeGroupPolicy> {
        self.policies.get(&group_id)
    }

    pub fn rule_for_note(&self, midi_note: u8) -> Option<&ChokeRule> {
        self.rules_by_note.get(&midi_note)
    }

    pub fn group_members(&self, group_id: u8) -> Option<&BTreeSet<u8>> {
        self.members_by_group.get(&group_id)
    }

    pub fn evaluate_batch(
        &self,
        events: &[DrumTriggerEvent],
    ) -> Result<ChokeEvaluationReport, ChokeGroupError> {
        validate_event_batch(events)?;

        let mut active_voices: Vec<ActiveDrumVoice> = Vec::new();
        let mut choke_decisions: Vec<ChokeDecision> = Vec::new();
        let mut peak_active_per_group: BTreeMap<u8, usize> = BTreeMap::new();
        let mut accepted_events = 0_usize;
        let mut suppressed_events = 0_usize;
        let mut ramp_samples_total = 0_u64;

        let mut idx = 0_usize;
        while idx < events.len() {
            let current_tick = events[idx].tick;
            let mut end = idx + 1;
            while end < events.len() && events[end].tick == current_tick {
                end += 1;
            }
            let tick_slice = &events[idx..end];
            let winners = self.select_same_tick_winners(tick_slice);
            suppressed_events += tick_slice.len() - winners.len();

            let trigger_sample =
                tick_to_sample(current_tick, self.ppq, self.bpm_milli, self.sample_rate_hz)?;
            prune_finished_voices(&mut active_voices, trigger_sample);

            for event in winners {
                let Some(rule) = self.rules_by_note.get(&event.midi_note).copied() else {
                    accepted_events += 1;
                    active_voices.push(ActiveDrumVoice {
                        voice_id: event.event_id,
                        channel: event.channel,
                        group_id: 0,
                        midi_note: event.midi_note,
                        role: HiHatRole::Other,
                        priority_rank: 0,
                        start_tick: event.tick,
                        start_sample: trigger_sample,
                        velocity: event.velocity,
                        is_choking: false,
                        choke_start_sample: 0,
                        choke_duration_samples: 0,
                        choke_curve: RampCurveShape::Linear,
                        choke_start_gain_permille: MAX_PERMILLE,
                    });
                    continue;
                };

                let policy = match self.policies.get(&rule.group_id) {
                    Some(found) => *found,
                    None => {
                        return Err(ChokeGroupError::MissingPolicy {
                            group_id: rule.group_id,
                        });
                    }
                };

                if !should_accept_against_active(&active_voices, &rule, &policy, trigger_sample) {
                    suppressed_events += 1;
                    continue;
                }

                let ramp_samples = ms_to_samples(self.sample_rate_hz, rule.release_ramp_ms)?;
                for victim in &mut active_voices {
                    if victim.group_id != rule.group_id || victim.channel != event.channel {
                        continue;
                    }
                    if victim.midi_note == event.midi_note && !rule.cut_self {
                        continue;
                    }
                    let reason = determine_choke_reason(victim, &rule);
                    let start_gain = victim
                        .current_gain_permille(trigger_sample, policy.anti_click_floor_permille);
                    victim.is_choking = true;
                    victim.choke_start_sample = trigger_sample;
                    victim.choke_duration_samples = ramp_samples;
                    victim.choke_curve = rule.ramp_curve;
                    victim.choke_start_gain_permille = start_gain;
                    ramp_samples_total = ramp_samples_total.saturating_add(ramp_samples);
                    choke_decisions.push(ChokeDecision {
                        victim_voice_id: victim.voice_id,
                        victim_note: victim.midi_note,
                        attacker_event_id: event.event_id,
                        attacker_note: event.midi_note,
                        group_id: rule.group_id,
                        trigger_sample,
                        ramp_samples,
                        ramp_ms: rule.release_ramp_ms,
                        curve: rule.ramp_curve,
                        reason,
                    });
                }

                let group_count = active_voices
                    .iter()
                    .filter(|v| v.group_id == rule.group_id)
                    .count();
                if group_count >= policy.max_active_voices
                    && let Some(evict_idx) = active_voices
                        .iter()
                        .position(|v| v.group_id == rule.group_id)
                {
                    let evicted = active_voices.remove(evict_idx);
                    choke_decisions.push(ChokeDecision {
                        victim_voice_id: evicted.voice_id,
                        victim_note: evicted.midi_note,
                        attacker_event_id: event.event_id,
                        attacker_note: event.midi_note,
                        group_id: rule.group_id,
                        trigger_sample,
                        ramp_samples,
                        ramp_ms: rule.release_ramp_ms,
                        curve: rule.ramp_curve,
                        reason: ChokeReason::VoiceCapEviction,
                    });
                    ramp_samples_total = ramp_samples_total.saturating_add(ramp_samples);
                }

                accepted_events += 1;
                active_voices.push(ActiveDrumVoice {
                    voice_id: event.event_id,
                    channel: event.channel,
                    group_id: rule.group_id,
                    midi_note: event.midi_note,
                    role: rule.role,
                    priority_rank: rule.priority_rank,
                    start_tick: event.tick,
                    start_sample: trigger_sample,
                    velocity: event.velocity,
                    is_choking: false,
                    choke_start_sample: 0,
                    choke_duration_samples: 0,
                    choke_curve: rule.ramp_curve,
                    choke_start_gain_permille: MAX_PERMILLE,
                });

                let live_count = active_voices
                    .iter()
                    .filter(|v| v.group_id == rule.group_id)
                    .count();
                let entry = peak_active_per_group.entry(rule.group_id).or_insert(0);
                if live_count > *entry {
                    *entry = live_count;
                }
            }

            idx = end;
        }

        Ok(ChokeEvaluationReport {
            accepted_events,
            suppressed_events,
            choke_decisions,
            active_voices,
            peak_active_per_group,
            ramp_samples_total,
        })
    }

    fn select_same_tick_winners(&self, tick_slice: &[DrumTriggerEvent]) -> Vec<DrumTriggerEvent> {
        let mut best_by_key: BTreeMap<(u8, u8), (DrumTriggerEvent, u8, HiHatRole)> =
            BTreeMap::new();
        let mut passthrough: Vec<DrumTriggerEvent> = Vec::new();

        for event in tick_slice.iter().copied() {
            let Some(rule) = self.rules_by_note.get(&event.midi_note) else {
                passthrough.push(event);
                continue;
            };
            let policy = match self.policies.get(&rule.group_id) {
                Some(p) => p,
                None => {
                    passthrough.push(event);
                    continue;
                }
            };
            let key = (event.channel, rule.group_id);
            match best_by_key.get(&key).copied() {
                None => {
                    best_by_key.insert(key, (event, rule.priority_rank, rule.role));
                }
                Some((existing_ev, existing_rank, existing_role)) => {
                    if candidate_beats_existing(
                        event,
                        rule.priority_rank,
                        rule.role,
                        existing_ev,
                        existing_rank,
                        existing_role,
                        policy,
                    ) {
                        best_by_key.insert(key, (event, rule.priority_rank, rule.role));
                    }
                }
            }
        }

        let mut winners: Vec<DrumTriggerEvent> = passthrough;
        for (ev, _, _) in best_by_key.into_values() {
            winners.push(ev);
        }
        winners.sort_by_key(|ev| ev.event_id);
        winners
    }
}

pub fn ms_to_samples(sample_rate_hz: u32, duration_ms: u32) -> Result<u64, ChokeGroupError> {
    validate_sample_rate(sample_rate_hz)?;
    if duration_ms < MIN_RAMP_MS || duration_ms > MAX_RAMP_MS {
        return Err(ChokeGroupError::InvalidRampDurationMs {
            duration_ms,
            min_ms: MIN_RAMP_MS,
            max_ms: MAX_RAMP_MS,
        });
    }
    let numerator = u128::from(sample_rate_hz) * u128::from(duration_ms) + 500_u128;
    let samples = numerator / 1_000_u128;
    u64::try_from(samples.max(1)).map_err(|_| ChokeGroupError::SampleOverflow)
}

pub fn tick_to_sample(
    tick: u64,
    ppq: u64,
    bpm_milli: u64,
    sample_rate_hz: u32,
) -> Result<u64, ChokeGroupError> {
    validate_sample_rate(sample_rate_hz)?;
    if ppq == 0 {
        return Err(ChokeGroupError::InvalidPpq { ppq });
    }
    if !(20_000..=400_000).contains(&bpm_milli) {
        return Err(ChokeGroupError::InvalidBpmMilli { bpm_milli });
    }
    let denom = u128::from(ppq) * u128::from(bpm_milli);
    let numerator = u128::from(tick) * 60_000_u128 * u128::from(sample_rate_hz) + (denom / 2);
    u64::try_from(numerator / denom).map_err(|_| ChokeGroupError::SampleOverflow)
}

pub fn evaluate_ramp_gain_permille(
    curve: RampCurveShape,
    start_gain_permille: u16,
    elapsed_samples: u64,
    total_samples: u64,
    floor_permille: u16,
) -> u16 {
    let clamped_start = start_gain_permille.min(MAX_PERMILLE);
    let clamped_floor = floor_permille.min(clamped_start);
    if total_samples == 0 || elapsed_samples >= total_samples {
        return 0;
    }
    if elapsed_samples == 0 {
        return clamped_start;
    }
    let t = (elapsed_samples as f64 / total_samples as f64).clamp(0.0, 1.0);
    let factor = match curve {
        RampCurveShape::Linear => 1.0 - t,
        RampCurveShape::Exponential => {
            let inv = 1.0 - t;
            inv * inv
        }
        RampCurveShape::CosineHalf => 0.5 * (1.0 + (core::f64::consts::PI * t).cos()),
        RampCurveShape::FastDrop => {
            let inv = 1.0 - t;
            inv * inv * inv
        }
    };
    let raw = (f64::from(clamped_start) * factor).round();
    let gain = raw.clamp(0.0, f64::from(clamped_start)) as u16;
    if gain < clamped_floor {
        clamped_floor
    } else {
        gain
    }
}

pub fn build_ramp_envelope(
    curve: RampCurveShape,
    start_gain_permille: u16,
    total_samples: u64,
    floor_permille: u16,
    point_count: usize,
) -> Result<Vec<RampSamplePoint>, ChokeGroupError> {
    if start_gain_permille > MAX_PERMILLE {
        return Err(ChokeGroupError::InvalidGainPermille {
            gain_permille: start_gain_permille,
        });
    }
    if floor_permille > MAX_PERMILLE {
        return Err(ChokeGroupError::InvalidGainPermille {
            gain_permille: floor_permille,
        });
    }
    let steps = point_count.max(2);
    let mut points = Vec::with_capacity(steps);
    let last_idx = (steps - 1) as u64;
    for i in 0..steps {
        let offset = if total_samples == 0 {
            0
        } else {
            let num = u128::from(total_samples) * u128::from(i as u64);
            (num / u128::from(last_idx)) as u64
        };
        let gain_permille = evaluate_ramp_gain_permille(
            curve,
            start_gain_permille,
            offset,
            total_samples,
            floor_permille,
        );
        points.push(RampSamplePoint {
            sample_offset: offset,
            gain_permille,
        });
    }
    Ok(points)
}

pub fn prune_finished_voices(voices: &mut Vec<ActiveDrumVoice>, current_sample: u64) {
    voices.retain(|voice| !voice.is_finished_at(current_sample));
}

fn validate_group_id(group_id: u8) -> Result<(), ChokeGroupError> {
    if !(MIN_GROUP_ID..=MAX_GROUP_ID).contains(&group_id) {
        return Err(ChokeGroupError::InvalidGroupId { group_id });
    }
    Ok(())
}

fn validate_midi_note(note: u8) -> Result<(), ChokeGroupError> {
    if note > MAX_MIDI_NOTE {
        return Err(ChokeGroupError::InvalidMidiNote { note });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), ChokeGroupError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(ChokeGroupError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_event_batch(events: &[DrumTriggerEvent]) -> Result<(), ChokeGroupError> {
    let mut previous_tick: Option<u64> = None;
    for event in events {
        if let Some(prev) = previous_tick
            && event.tick < prev
        {
            return Err(ChokeGroupError::InvalidTickOrder {
                previous_tick: prev,
                current_tick: event.tick,
            });
        }
        if event.channel > MAX_MIDI_CHANNEL {
            return Err(ChokeGroupError::InvalidChannel {
                channel: event.channel,
            });
        }
        validate_midi_note(event.midi_note)?;
        if event.velocity == 0 || event.velocity > MAX_MIDI_VELOCITY {
            return Err(ChokeGroupError::InvalidVelocity {
                velocity: event.velocity,
            });
        }
        previous_tick = Some(event.tick);
    }
    Ok(())
}

fn role_choke_order(role: HiHatRole) -> u8 {
    match role {
        HiHatRole::Closed => 4,
        HiHatRole::Pedal => 3,
        HiHatRole::HalfOpen => 2,
        HiHatRole::Open => 1,
        HiHatRole::Other => 0,
    }
}

fn candidate_beats_existing(
    candidate: DrumTriggerEvent,
    candidate_rank: u8,
    candidate_role: HiHatRole,
    existing: DrumTriggerEvent,
    existing_rank: u8,
    existing_role: HiHatRole,
    policy: &ChokeGroupPolicy,
) -> bool {
    match policy.priority_mode {
        ChokePriorityMode::NewestWins => candidate.event_id > existing.event_id,
        ChokePriorityMode::ClosedHiHatFirst => {
            if policy.same_tick_closed_before_open {
                let c_role = role_choke_order(candidate_role);
                let e_role = role_choke_order(existing_role);
                if c_role != e_role {
                    return c_role > e_role;
                }
            }
            if candidate_rank != existing_rank {
                return candidate_rank > existing_rank;
            }
            candidate.velocity > existing.velocity
        }
        ChokePriorityMode::HigherRankFirst => {
            if candidate_rank != existing_rank {
                return candidate_rank > existing_rank;
            }
            candidate.velocity > existing.velocity
        }
    }
}

fn should_accept_against_active(
    active_voices: &[ActiveDrumVoice],
    candidate: &ChokeRule,
    policy: &ChokeGroupPolicy,
    trigger_sample: u64,
) -> bool {
    if policy.priority_mode != ChokePriorityMode::HigherRankFirst {
        return true;
    }
    for voice in active_voices {
        if voice.group_id == candidate.group_id
            && !voice.is_choking
            && voice.start_sample == trigger_sample
            && voice.priority_rank > candidate.priority_rank
        {
            return false;
        }
    }
    true
}

fn determine_choke_reason(victim: &ActiveDrumVoice, attacker: &ChokeRule) -> ChokeReason {
    if victim.midi_note == attacker.midi_note {
        return ChokeReason::SelfRetriggerCut;
    }
    if attacker.role == HiHatRole::Closed
        && matches!(victim.role, HiHatRole::Open | HiHatRole::HalfOpen)
    {
        return ChokeReason::HiHatClosedOverridesOpen;
    }
    if attacker.role == HiHatRole::Pedal
        && matches!(victim.role, HiHatRole::Open | HiHatRole::HalfOpen)
    {
        return ChokeReason::HiHatPedalOverridesOpen;
    }
    if attacker.priority_rank > victim.priority_rank {
        return ChokeReason::HigherPriorityOverrides;
    }
    ChokeReason::GroupMutexCut
}

#[cfg(test)]
mod tests;
