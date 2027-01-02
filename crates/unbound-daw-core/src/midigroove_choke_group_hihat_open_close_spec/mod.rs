use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChokeGroupId(pub u16);

impl ChokeGroupId {
    pub fn new(id: u16) -> Result<Self, ChokeSpecError> {
        if id == 0 {
            return Err(ChokeSpecError::InvalidGroupId { id });
        }
        Ok(Self(id))
    }

    pub fn value(self) -> u16 {
        self.0
    }
}

pub fn gm_closed_hihat_note() -> u8 {
    42
}

pub fn gm_pedal_hihat_note() -> u8 {
    44
}

pub fn gm_open_hihat_note() -> u8 {
    46
}

pub fn gm_mute_cuica_note() -> u8 {
    78
}

pub fn gm_open_cuica_note() -> u8 {
    79
}

pub fn gm_mute_triangle_note() -> u8 {
    80
}

pub fn gm_open_triangle_note() -> u8 {
    81
}

pub fn gm_short_guiro_note() -> u8 {
    73
}

pub fn gm_long_guiro_note() -> u8 {
    74
}

pub fn gm_short_whistle_note() -> u8 {
    71
}

pub fn gm_long_whistle_note() -> u8 {
    72
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HiHatArticulation {
    Closed,
    Pedal,
    HalfOpen,
    Open,
    Splash,
    TipClosed,
    EdgeOpen,
}

impl HiHatArticulation {
    pub fn is_choker(self) -> bool {
        matches!(self, Self::Closed | Self::Pedal | Self::TipClosed)
    }

    pub fn is_open_ringing(self) -> bool {
        matches!(
            self,
            Self::Open | Self::HalfOpen | Self::Splash | Self::EdgeOpen
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Closed => "闭踩镲",
            Self::Pedal => "踏板踩镲",
            Self::HalfOpen => "半开踩镲",
            Self::Open => "开踩镲",
            Self::Splash => "踩镲飞溅",
            Self::TipClosed => "棒尖闭踩镲",
            Self::EdgeOpen => "边沿开踩镲",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChokeDirection {
    Mutual,
    MasterChokesTarget,
    SelfOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChokeCurve {
    HardCut,
    LinearFade,
    ExponentialFade,
    RaisedCosineFade,
}

impl ChokeCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HardCut => "硬截断",
            Self::LinearFade => "线性淡出",
            Self::ExponentialFade => "指数淡出",
            Self::RaisedCosineFade => "升余弦淡出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SameTickPriority {
    ChokerWins,
    HigherVelocityWins,
    LowerNoteWins,
    LaterSequenceWins,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelScope {
    PerChannel,
    Global,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChokeFadeSpec {
    pub curve: ChokeCurve,
    pub fade_ticks: u64,
    pub min_survive_ticks: u64,
    pub min_gap_ticks: u64,
}

impl ChokeFadeSpec {
    pub fn hard_cut() -> Self {
        Self {
            curve: ChokeCurve::HardCut,
            fade_ticks: 0,
            min_survive_ticks: 1,
            min_gap_ticks: 0,
        }
    }

    pub fn linear(fade_ticks: u64, min_survive_ticks: u64) -> Self {
        Self {
            curve: ChokeCurve::LinearFade,
            fade_ticks,
            min_survive_ticks,
            min_gap_ticks: 0,
        }
    }

    pub fn exponential(fade_ticks: u64, min_survive_ticks: u64, min_gap_ticks: u64) -> Self {
        Self {
            curve: ChokeCurve::ExponentialFade,
            fade_ticks,
            min_survive_ticks,
            min_gap_ticks,
        }
    }

    pub fn raised_cosine(fade_ticks: u64, min_survive_ticks: u64, min_gap_ticks: u64) -> Self {
        Self {
            curve: ChokeCurve::RaisedCosineFade,
            fade_ticks,
            min_survive_ticks,
            min_gap_ticks,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChokeGroupRule {
    pub group_id: ChokeGroupId,
    pub name: String,
    pub direction: ChokeDirection,
    pub members: BTreeSet<u8>,
    pub masters: BTreeSet<u8>,
    pub targets: BTreeSet<u8>,
    pub fade: ChokeFadeSpec,
    pub same_tick_priority: SameTickPriority,
    pub retrigger_self: bool,
    pub respect_pedal_cc4: bool,
    pub velocity_threshold: u8,
    pub enabled: bool,
}

impl ChokeGroupRule {
    pub fn chokes(&self, choker_note: u8, target_note: u8) -> bool {
        if !self.enabled {
            return false;
        }
        if choker_note == target_note {
            return self.retrigger_self && self.contains_note(choker_note);
        }
        match self.direction {
            ChokeDirection::Mutual => {
                self.members.contains(&choker_note) && self.members.contains(&target_note)
            }
            ChokeDirection::MasterChokesTarget => {
                self.masters.contains(&choker_note) && self.targets.contains(&target_note)
            }
            ChokeDirection::SelfOnly => false,
        }
    }

    pub fn contains_note(&self, note: u8) -> bool {
        match self.direction {
            ChokeDirection::Mutual | ChokeDirection::SelfOnly => self.members.contains(&note),
            ChokeDirection::MasterChokesTarget => {
                self.masters.contains(&note) || self.targets.contains(&note)
            }
        }
    }

    pub fn is_same_tick_pair(&self, note_a: u8, note_b: u8) -> bool {
        self.chokes(note_a, note_b) || self.chokes(note_b, note_a)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HiHatPedalPolicy {
    pub cc_number: u8,
    pub closed_threshold: u8,
    pub half_open_threshold: u8,
    pub chick_trigger_delta: u8,
    pub auto_choke_on_close: bool,
    pub pedal_fade_ticks: u64,
}

impl HiHatPedalPolicy {
    pub fn standard() -> Self {
        Self {
            cc_number: 4,
            closed_threshold: 96,
            half_open_threshold: 40,
            chick_trigger_delta: 32,
            auto_choke_on_close: true,
            pedal_fade_ticks: 24,
        }
    }

    pub fn tight_electronic() -> Self {
        Self {
            cc_number: 4,
            closed_threshold: 88,
            half_open_threshold: 32,
            chick_trigger_delta: 28,
            auto_choke_on_close: true,
            pedal_fade_ticks: 6,
        }
    }

    pub fn acoustic_room() -> Self {
        Self {
            cc_number: 4,
            closed_threshold: 100,
            half_open_threshold: 44,
            chick_trigger_delta: 24,
            auto_choke_on_close: true,
            pedal_fade_ticks: 48,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChokeGroupConfig {
    pub ppq: u32,
    pub channel_scope: ChannelScope,
    pub rules: BTreeMap<ChokeGroupId, ChokeGroupRule>,
    pub pedal_policy: HiHatPedalPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PercussionNoteEvent {
    pub event_id: u64,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub articulation: Option<HiHatArticulation>,
    pub bypass_choke: bool,
}

impl PercussionNoteEvent {
    pub fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PedalControlEvent {
    pub event_id: u64,
    pub channel: u8,
    pub cc_number: u8,
    pub value: u8,
    pub tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChokeReason {
    GroupChoke {
        group_id: ChokeGroupId,
        choker_event_id: u64,
        choker_note: u8,
    },
    SelfRetrigger {
        group_id: ChokeGroupId,
        choker_event_id: u64,
    },
    PedalClose {
        cc_event_id: u64,
        cc_value: u8,
    },
    SameTickSuppressed {
        group_id: ChokeGroupId,
        choker_event_id: u64,
        choker_note: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedNoteEvent {
    pub event_id: u64,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub original_end_tick: u64,
    pub effective_end_tick: u64,
    pub fade_start_tick: u64,
    pub fade_end_tick: u64,
    pub fade_curve: ChokeCurve,
    pub suppressed: bool,
    pub choked: bool,
    pub articulation: Option<HiHatArticulation>,
    pub choke_reason: Option<ChokeReason>,
}

impl ResolvedNoteEvent {
    pub fn trimmed_ticks(&self) -> u64 {
        self.original_end_tick
            .saturating_sub(self.effective_end_tick)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChokeAuditEntry {
    pub target_event_id: u64,
    pub target_note: u8,
    pub choke_tick: u64,
    pub original_end_tick: u64,
    pub new_end_tick: u64,
    pub trimmed_ticks: u64,
    pub curve: ChokeCurve,
    pub reason: ChokeReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChokeResolutionSummary {
    pub total_notes: usize,
    pub choked_notes: usize,
    pub suppressed_notes: usize,
    pub pedal_chokes: usize,
    pub self_retriggers: usize,
    pub total_trimmed_ticks: u64,
    pub max_single_trim_ticks: u64,
    pub per_group_choke_counts: BTreeMap<ChokeGroupId, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChokeResolutionPlan {
    pub notes: Vec<ResolvedNoteEvent>,
    pub audit: Vec<ChokeAuditEntry>,
    pub summary: ChokeResolutionSummary,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChokeSpecError {
    InvalidGroupId {
        id: u16,
    },
    EmptyGroupName {
        group_id: ChokeGroupId,
    },
    InvalidPpq {
        ppq: u32,
    },
    RuleKeyMismatch {
        key: ChokeGroupId,
        rule_id: ChokeGroupId,
    },
    EmptyRuleNotes {
        group_id: ChokeGroupId,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidMidiValue {
        field: &'static str,
        value: u8,
    },
    ZeroVelocityNote {
        event_id: u64,
    },
    ZeroDurationNote {
        event_id: u64,
    },
    DuplicateEventId {
        event_id: u64,
    },
    InvalidFadeSpec {
        group_id: ChokeGroupId,
    },
    InvalidPedalThresholds {
        half_open_threshold: u8,
        closed_threshold: u8,
    },
    ZeroDivisionProgress,
}

impl ChokeSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidGroupId { id } => {
                format!("互斥组编号无效：{}，必须大于 0", id)
            }
            Self::EmptyGroupName { group_id } => {
                format!("互斥组 {} 的名称不能为空", group_id.value())
            }
            Self::InvalidPpq { ppq } => {
                format!("每四分音符刻度数无效：{}，必须介于 24 与 9600 之间", ppq)
            }
            Self::RuleKeyMismatch { key, rule_id } => {
                format!(
                    "互斥组映射键 {} 与规则内部编号 {} 不一致",
                    key.value(),
                    rule_id.value()
                )
            }
            Self::EmptyRuleNotes { group_id } => {
                format!("互斥组 {} 未配置任何有效打击乐音符", group_id.value())
            }
            Self::InvalidMidiNote { note } => {
                format!("MIDI 音符编号越界：{}，有效范围为 0..=127", note)
            }
            Self::InvalidMidiChannel { channel } => {
                format!("MIDI 通道编号越界：{}，有效范围为 0..=15", channel)
            }
            Self::InvalidMidiValue { field, value } => {
                format!(
                    "MIDI 字段 {} 数值越界：{}，有效范围为 0..=127",
                    field, value
                )
            }
            Self::ZeroVelocityNote { event_id } => {
                format!("音符事件 {} 的力度不能为 0", event_id)
            }
            Self::ZeroDurationNote { event_id } => {
                format!("音符事件 {} 的时值不能为 0", event_id)
            }
            Self::DuplicateEventId { event_id } => {
                format!("检测到重复的事件编号：{}", event_id)
            }
            Self::InvalidFadeSpec { group_id } => {
                format!(
                    "互斥组 {} 的淡出参数无效：硬截断模式下 fade_ticks 必须为 0",
                    group_id.value()
                )
            }
            Self::InvalidPedalThresholds {
                half_open_threshold,
                closed_threshold,
            } => {
                format!(
                    "踩镲踏板阈值无效：半开阈值 {} 必须严格小于闭合阈值 {}",
                    half_open_threshold, closed_threshold
                )
            }
            Self::ZeroDivisionProgress => String::from("淡出进度分母不能为 0"),
        }
    }
}

impl fmt::Display for ChokeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ChokeSpecError {}

fn make_note_set(notes: &[u8]) -> BTreeSet<u8> {
    let mut set = BTreeSet::new();
    for note in notes {
        set.insert(*note);
    }
    set
}

fn hihat_rule(
    group_id: ChokeGroupId,
    name: &str,
    fade: ChokeFadeSpec,
    same_tick_priority: SameTickPriority,
) -> ChokeGroupRule {
    ChokeGroupRule {
        group_id,
        name: String::from(name),
        direction: ChokeDirection::MasterChokesTarget,
        members: BTreeSet::new(),
        masters: make_note_set(&[gm_closed_hihat_note(), gm_pedal_hihat_note()]),
        targets: make_note_set(&[
            gm_open_hihat_note(),
            gm_closed_hihat_note(),
            gm_pedal_hihat_note(),
        ]),
        fade,
        same_tick_priority,
        retrigger_self: true,
        respect_pedal_cc4: true,
        velocity_threshold: 1,
        enabled: true,
    }
}

fn mutual_rule(
    group_id: ChokeGroupId,
    name: &str,
    notes: &[u8],
    fade: ChokeFadeSpec,
) -> ChokeGroupRule {
    ChokeGroupRule {
        group_id,
        name: String::from(name),
        direction: ChokeDirection::Mutual,
        members: make_note_set(notes),
        masters: BTreeSet::new(),
        targets: BTreeSet::new(),
        fade,
        same_tick_priority: SameTickPriority::HigherVelocityWins,
        retrigger_self: true,
        respect_pedal_cc4: false,
        velocity_threshold: 1,
        enabled: true,
    }
}

pub fn gm_standard_drum_kit_config() -> ChokeGroupConfig {
    let mut rules = BTreeMap::new();
    let g1 = ChokeGroupId(1);
    let g2 = ChokeGroupId(2);
    let g3 = ChokeGroupId(3);
    let g4 = ChokeGroupId(4);
    let g5 = ChokeGroupId(5);
    rules.insert(
        g1,
        hihat_rule(
            g1,
            "踩镲开闭互斥组",
            ChokeFadeSpec::exponential(24, 1, 2),
            SameTickPriority::ChokerWins,
        ),
    );
    rules.insert(
        g2,
        mutual_rule(
            g2,
            "三角铁闷击开放互斥组",
            &[gm_mute_triangle_note(), gm_open_triangle_note()],
            ChokeFadeSpec::linear(16, 1),
        ),
    );
    rules.insert(
        g3,
        mutual_rule(
            g3,
            "库伊卡鼓闷音开放互斥组",
            &[gm_mute_cuica_note(), gm_open_cuica_note()],
            ChokeFadeSpec::linear(12, 1),
        ),
    );
    rules.insert(
        g4,
        mutual_rule(
            g4,
            "短长哨音互斥组",
            &[gm_short_whistle_note(), gm_long_whistle_note()],
            ChokeFadeSpec::hard_cut(),
        ),
    );
    rules.insert(
        g5,
        mutual_rule(
            g5,
            "短长刮壶互斥组",
            &[gm_short_guiro_note(), gm_long_guiro_note()],
            ChokeFadeSpec::linear(10, 1),
        ),
    );
    ChokeGroupConfig {
        ppq: 960,
        channel_scope: ChannelScope::PerChannel,
        rules,
        pedal_policy: HiHatPedalPolicy::standard(),
    }
}

pub fn tight_electronic_hihat_config() -> ChokeGroupConfig {
    let mut rules = BTreeMap::new();
    let g1 = ChokeGroupId(1);
    rules.insert(
        g1,
        hihat_rule(
            g1,
            "电子紧致踩镲互斥组",
            ChokeFadeSpec::hard_cut(),
            SameTickPriority::ChokerWins,
        ),
    );
    ChokeGroupConfig {
        ppq: 960,
        channel_scope: ChannelScope::PerChannel,
        rules,
        pedal_policy: HiHatPedalPolicy::tight_electronic(),
    }
}

pub fn acoustic_room_hihat_config() -> ChokeGroupConfig {
    let mut rules = BTreeMap::new();
    let g1 = ChokeGroupId(1);
    rules.insert(
        g1,
        hihat_rule(
            g1,
            "原声房间踩镲互斥组",
            ChokeFadeSpec::raised_cosine(48, 4, 0),
            SameTickPriority::ChokerWins,
        ),
    );
    ChokeGroupConfig {
        ppq: 960,
        channel_scope: ChannelScope::PerChannel,
        rules,
        pedal_policy: HiHatPedalPolicy::acoustic_room(),
    }
}

pub fn minimal_hihat_only_config() -> ChokeGroupConfig {
    let mut rules = BTreeMap::new();
    let g1 = ChokeGroupId(1);
    rules.insert(
        g1,
        hihat_rule(
            g1,
            "基础踩镲互斥组",
            ChokeFadeSpec::linear(16, 1),
            SameTickPriority::ChokerWins,
        ),
    );
    ChokeGroupConfig {
        ppq: 960,
        channel_scope: ChannelScope::Global,
        rules,
        pedal_policy: HiHatPedalPolicy::standard(),
    }
}

pub fn validate_config(config: &ChokeGroupConfig) -> Result<(), ChokeSpecError> {
    if config.ppq < 24 || config.ppq > 9600 {
        return Err(ChokeSpecError::InvalidPpq { ppq: config.ppq });
    }
    if config.pedal_policy.cc_number > 127 {
        return Err(ChokeSpecError::InvalidMidiValue {
            field: "pedal_policy.cc_number",
            value: config.pedal_policy.cc_number,
        });
    }
    if config.pedal_policy.closed_threshold > 127 {
        return Err(ChokeSpecError::InvalidMidiValue {
            field: "pedal_policy.closed_threshold",
            value: config.pedal_policy.closed_threshold,
        });
    }
    if config.pedal_policy.half_open_threshold > 127 {
        return Err(ChokeSpecError::InvalidMidiValue {
            field: "pedal_policy.half_open_threshold",
            value: config.pedal_policy.half_open_threshold,
        });
    }
    if config.pedal_policy.chick_trigger_delta > 127 {
        return Err(ChokeSpecError::InvalidMidiValue {
            field: "pedal_policy.chick_trigger_delta",
            value: config.pedal_policy.chick_trigger_delta,
        });
    }
    if config.pedal_policy.half_open_threshold >= config.pedal_policy.closed_threshold {
        return Err(ChokeSpecError::InvalidPedalThresholds {
            half_open_threshold: config.pedal_policy.half_open_threshold,
            closed_threshold: config.pedal_policy.closed_threshold,
        });
    }
    for (key, rule) in &config.rules {
        if key.value() == 0 {
            return Err(ChokeSpecError::InvalidGroupId { id: 0 });
        }
        if *key != rule.group_id {
            return Err(ChokeSpecError::RuleKeyMismatch {
                key: *key,
                rule_id: rule.group_id,
            });
        }
        if rule.name.trim().is_empty() {
            return Err(ChokeSpecError::EmptyGroupName { group_id: *key });
        }
        if rule.velocity_threshold > 127 {
            return Err(ChokeSpecError::InvalidMidiValue {
                field: "rule.velocity_threshold",
                value: rule.velocity_threshold,
            });
        }
        if rule.fade.curve == ChokeCurve::HardCut && rule.fade.fade_ticks != 0 {
            return Err(ChokeSpecError::InvalidFadeSpec { group_id: *key });
        }
        match rule.direction {
            ChokeDirection::Mutual | ChokeDirection::SelfOnly => {
                if rule.members.is_empty() {
                    return Err(ChokeSpecError::EmptyRuleNotes { group_id: *key });
                }
                for note in &rule.members {
                    if *note > 127 {
                        return Err(ChokeSpecError::InvalidMidiNote { note: *note });
                    }
                }
            }
            ChokeDirection::MasterChokesTarget => {
                if rule.masters.is_empty() || rule.targets.is_empty() {
                    return Err(ChokeSpecError::EmptyRuleNotes { group_id: *key });
                }
                for note in &rule.masters {
                    if *note > 127 {
                        return Err(ChokeSpecError::InvalidMidiNote { note: *note });
                    }
                }
                for note in &rule.targets {
                    if *note > 127 {
                        return Err(ChokeSpecError::InvalidMidiNote { note: *note });
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn validate_note_events(notes: &[PercussionNoteEvent]) -> Result<(), ChokeSpecError> {
    let mut seen = BTreeSet::new();
    for event in notes {
        if !seen.insert(event.event_id) {
            return Err(ChokeSpecError::DuplicateEventId {
                event_id: event.event_id,
            });
        }
        if event.channel > 15 {
            return Err(ChokeSpecError::InvalidMidiChannel {
                channel: event.channel,
            });
        }
        if event.note > 127 {
            return Err(ChokeSpecError::InvalidMidiNote { note: event.note });
        }
        if event.velocity == 0 {
            return Err(ChokeSpecError::ZeroVelocityNote {
                event_id: event.event_id,
            });
        }
        if event.velocity > 127 {
            return Err(ChokeSpecError::InvalidMidiValue {
                field: "note.velocity",
                value: event.velocity,
            });
        }
        if event.duration_ticks == 0 {
            return Err(ChokeSpecError::ZeroDurationNote {
                event_id: event.event_id,
            });
        }
    }
    Ok(())
}

pub fn validate_pedal_events(events: &[PedalControlEvent]) -> Result<(), ChokeSpecError> {
    let mut seen = BTreeSet::new();
    for event in events {
        if !seen.insert(event.event_id) {
            return Err(ChokeSpecError::DuplicateEventId {
                event_id: event.event_id,
            });
        }
        if event.channel > 15 {
            return Err(ChokeSpecError::InvalidMidiChannel {
                channel: event.channel,
            });
        }
        if event.cc_number > 127 {
            return Err(ChokeSpecError::InvalidMidiValue {
                field: "pedal.cc_number",
                value: event.cc_number,
            });
        }
        if event.value > 127 {
            return Err(ChokeSpecError::InvalidMidiValue {
                field: "pedal.value",
                value: event.value,
            });
        }
    }
    Ok(())
}

pub fn classify_hihat_pedal(policy: &HiHatPedalPolicy, cc_value: u8) -> HiHatArticulation {
    if cc_value >= policy.closed_threshold {
        HiHatArticulation::Closed
    } else if cc_value >= policy.half_open_threshold {
        HiHatArticulation::HalfOpen
    } else {
        HiHatArticulation::Open
    }
}

pub fn evaluate_fade_gain(
    curve: ChokeCurve,
    progress_num: u64,
    progress_den: u64,
) -> Result<f64, ChokeSpecError> {
    if progress_den == 0 {
        return Err(ChokeSpecError::ZeroDivisionProgress);
    }
    let ratio = if progress_num >= progress_den {
        1.0
    } else {
        progress_num as f64 / progress_den as f64
    };
    let gain = match curve {
        ChokeCurve::HardCut => {
            if ratio >= 1.0 {
                0.0
            } else {
                1.0
            }
        }
        ChokeCurve::LinearFade => 1.0 - ratio,
        ChokeCurve::ExponentialFade => (1.0 - ratio).powi(3),
        ChokeCurve::RaisedCosineFade => 0.5 * (1.0 + (PI * ratio).cos()),
    };
    Ok(gain.clamp(0.0, 1.0))
}

fn channels_match(scope: ChannelScope, ch_a: u8, ch_b: u8) -> bool {
    match scope {
        ChannelScope::PerChannel => ch_a == ch_b,
        ChannelScope::Global => true,
    }
}

fn is_open_hihat_candidate(note: &PercussionNoteEvent) -> bool {
    if let Some(art) = note.articulation {
        art.is_open_ringing()
    } else {
        note.note == gm_open_hihat_note()
    }
}

fn find_matching_rule<'a>(
    config: &'a ChokeGroupConfig,
    choker: &PercussionNoteEvent,
    target: &PercussionNoteEvent,
) -> Option<&'a ChokeGroupRule> {
    if !channels_match(config.channel_scope, choker.channel, target.channel) {
        return None;
    }
    for rule in config.rules.values() {
        if !rule.enabled {
            continue;
        }
        if choker.velocity < rule.velocity_threshold {
            continue;
        }
        if rule.chokes(choker.note, target.note) {
            return Some(rule);
        }
    }
    None
}

fn choose_same_tick_loser(
    rule: &ChokeGroupRule,
    first_idx: usize,
    first: &PercussionNoteEvent,
    second_idx: usize,
    second: &PercussionNoteEvent,
) -> Option<(usize, usize)> {
    let first_chokes_second =
        rule.chokes(first.note, second.note) && first.velocity >= rule.velocity_threshold;
    let second_chokes_first =
        rule.chokes(second.note, first.note) && second.velocity >= rule.velocity_threshold;
    if !first_chokes_second && !second_chokes_first {
        return None;
    }
    if first_chokes_second && !second_chokes_first {
        return Some((first_idx, second_idx));
    }
    if second_chokes_first && !first_chokes_second {
        return Some((second_idx, first_idx));
    }
    match rule.same_tick_priority {
        SameTickPriority::ChokerWins => Some((second_idx, first_idx)),
        SameTickPriority::HigherVelocityWins => {
            if first.velocity > second.velocity {
                Some((first_idx, second_idx))
            } else {
                Some((second_idx, first_idx))
            }
        }
        SameTickPriority::LowerNoteWins => {
            if first.note < second.note {
                Some((first_idx, second_idx))
            } else if second.note < first.note {
                Some((second_idx, first_idx))
            } else {
                Some((second_idx, first_idx))
            }
        }
        SameTickPriority::LaterSequenceWins => Some((second_idx, first_idx)),
    }
}

fn apply_truncation(
    target: &mut ResolvedNoteEvent,
    choke_tick: u64,
    fade: ChokeFadeSpec,
    reason: ChokeReason,
    audit: &mut Vec<ChokeAuditEntry>,
) -> bool {
    if target.suppressed || choke_tick >= target.effective_end_tick {
        return false;
    }
    let gap_end = choke_tick.saturating_sub(fade.min_gap_ticks);
    let min_end = target.start_tick.saturating_add(fade.min_survive_ticks);
    let candidate_end = gap_end.max(min_end).min(target.effective_end_tick);
    if candidate_end >= target.effective_end_tick {
        return false;
    }
    let fade_len = match fade.curve {
        ChokeCurve::HardCut => 0,
        _ => fade.fade_ticks,
    };
    let fade_start = candidate_end
        .saturating_sub(fade_len)
        .max(target.start_tick);
    let trimmed = target.original_end_tick.saturating_sub(candidate_end);
    target.effective_end_tick = candidate_end;
    target.fade_start_tick = fade_start;
    target.fade_end_tick = candidate_end;
    target.fade_curve = fade.curve;
    target.choked = true;
    target.choke_reason = Some(reason);
    audit.push(ChokeAuditEntry {
        target_event_id: target.event_id,
        target_note: target.note,
        choke_tick,
        original_end_tick: target.original_end_tick,
        new_end_tick: candidate_end,
        trimmed_ticks: trimmed,
        curve: fade.curve,
        reason,
    });
    true
}

fn compute_plan_fingerprint(notes: &[ResolvedNoteEvent], audit: &[ChokeAuditEntry]) -> u64 {
    let mut hash: u64 = 14695981039346656037;
    let prime: u64 = 1099511628211;
    let mix = |h: &mut u64, value: u64| {
        for byte in value.to_le_bytes() {
            *h ^= u64::from(byte);
            *h = h.wrapping_mul(prime);
        }
    };
    mix(&mut hash, notes.len() as u64);
    for n in notes {
        mix(&mut hash, n.event_id);
        mix(&mut hash, u64::from(n.channel));
        mix(&mut hash, u64::from(n.note));
        mix(&mut hash, u64::from(n.velocity));
        mix(&mut hash, n.start_tick);
        mix(&mut hash, n.effective_end_tick);
        mix(&mut hash, n.fade_start_tick);
        mix(&mut hash, u64::from(n.suppressed));
        mix(&mut hash, u64::from(n.choked));
    }
    mix(&mut hash, audit.len() as u64);
    for a in audit {
        mix(&mut hash, a.target_event_id);
        mix(&mut hash, a.choke_tick);
        mix(&mut hash, a.new_end_tick);
        mix(&mut hash, a.trimmed_ticks);
    }
    hash
}

pub fn resolve_choke_plan(
    config: &ChokeGroupConfig,
    notes: &[PercussionNoteEvent],
    pedal_events: &[PedalControlEvent],
) -> Result<ChokeResolutionPlan, ChokeSpecError> {
    validate_config(config)?;
    validate_note_events(notes)?;
    validate_pedal_events(pedal_events)?;

    let mut ordered_notes: Vec<PercussionNoteEvent> = notes.to_vec();
    ordered_notes.sort_by_key(|n| (n.start_tick, n.channel, n.note, n.event_id));

    let mut resolved: Vec<ResolvedNoteEvent> = ordered_notes
        .iter()
        .map(|n| ResolvedNoteEvent {
            event_id: n.event_id,
            channel: n.channel,
            note: n.note,
            velocity: n.velocity,
            start_tick: n.start_tick,
            original_end_tick: n.end_tick(),
            effective_end_tick: n.end_tick(),
            fade_start_tick: n.end_tick(),
            fade_end_tick: n.end_tick(),
            fade_curve: ChokeCurve::HardCut,
            suppressed: false,
            choked: false,
            articulation: n.articulation,
            choke_reason: None,
        })
        .collect();

    let mut audit: Vec<ChokeAuditEntry> = Vec::new();
    let mut per_group_choke_counts: BTreeMap<ChokeGroupId, usize> = BTreeMap::new();
    let mut self_retriggers: usize = 0;

    let mut start = 0;
    while start < ordered_notes.len() {
        let tick = ordered_notes[start].start_tick;
        let mut end = start;
        while end < ordered_notes.len() && ordered_notes[end].start_tick == tick {
            end += 1;
        }
        for i in start..end {
            for j in (i + 1)..end {
                if ordered_notes[i].bypass_choke || ordered_notes[j].bypass_choke {
                    continue;
                }
                if resolved[i].suppressed || resolved[j].suppressed {
                    continue;
                }
                if !channels_match(
                    config.channel_scope,
                    ordered_notes[i].channel,
                    ordered_notes[j].channel,
                ) {
                    continue;
                }
                for rule in config.rules.values() {
                    if !rule.enabled
                        || !rule.is_same_tick_pair(ordered_notes[i].note, ordered_notes[j].note)
                    {
                        continue;
                    }
                    if let Some((winner_idx, loser_idx)) =
                        choose_same_tick_loser(rule, i, &ordered_notes[i], j, &ordered_notes[j])
                    {
                        let reason = ChokeReason::SameTickSuppressed {
                            group_id: rule.group_id,
                            choker_event_id: ordered_notes[winner_idx].event_id,
                            choker_note: ordered_notes[winner_idx].note,
                        };
                        let orig_end = resolved[loser_idx].original_end_tick;
                        resolved[loser_idx].suppressed = true;
                        resolved[loser_idx].choked = true;
                        resolved[loser_idx].effective_end_tick = tick;
                        resolved[loser_idx].fade_start_tick = tick;
                        resolved[loser_idx].fade_end_tick = tick;
                        resolved[loser_idx].choke_reason = Some(reason);
                        audit.push(ChokeAuditEntry {
                            target_event_id: resolved[loser_idx].event_id,
                            target_note: resolved[loser_idx].note,
                            choke_tick: tick,
                            original_end_tick: orig_end,
                            new_end_tick: tick,
                            trimmed_ticks: orig_end.saturating_sub(tick),
                            curve: rule.fade.curve,
                            reason,
                        });
                        *per_group_choke_counts.entry(rule.group_id).or_insert(0) += 1;
                        break;
                    }
                }
            }
        }
        start = end;
    }

    for choker_idx in 0..ordered_notes.len() {
        let choker = &ordered_notes[choker_idx];
        if choker.bypass_choke || resolved[choker_idx].suppressed {
            continue;
        }
        for target_idx in 0..choker_idx {
            let target = &ordered_notes[target_idx];
            if target.bypass_choke || resolved[target_idx].suppressed {
                continue;
            }
            if target.start_tick >= choker.start_tick {
                continue;
            }
            if resolved[target_idx].effective_end_tick <= choker.start_tick {
                continue;
            }
            if let Some(rule) = find_matching_rule(config, choker, target) {
                let is_self = choker.note == target.note;
                let reason = if is_self {
                    ChokeReason::SelfRetrigger {
                        group_id: rule.group_id,
                        choker_event_id: choker.event_id,
                    }
                } else {
                    ChokeReason::GroupChoke {
                        group_id: rule.group_id,
                        choker_event_id: choker.event_id,
                        choker_note: choker.note,
                    }
                };
                if apply_truncation(
                    &mut resolved[target_idx],
                    choker.start_tick,
                    rule.fade,
                    reason,
                    &mut audit,
                ) {
                    *per_group_choke_counts.entry(rule.group_id).or_insert(0) += 1;
                    if is_self {
                        self_retriggers += 1;
                    }
                }
            }
        }
    }

    let mut pedal_chokes: usize = 0;
    if config.pedal_policy.auto_choke_on_close {
        let mut ordered_pedal: Vec<PedalControlEvent> = pedal_events
            .iter()
            .copied()
            .filter(|e| e.cc_number == config.pedal_policy.cc_number)
            .collect();
        ordered_pedal.sort_by_key(|e| (e.tick, e.channel, e.event_id));
        let mut last_value_by_channel: BTreeMap<u8, u8> = BTreeMap::new();
        let pedal_fade = ChokeFadeSpec {
            curve: ChokeCurve::ExponentialFade,
            fade_ticks: config.pedal_policy.pedal_fade_ticks,
            min_survive_ticks: 1,
            min_gap_ticks: 0,
        };
        for cc in ordered_pedal {
            let prev_opt = last_value_by_channel.insert(cc.channel, cc.value);
            let crossed_closed = cc.value >= config.pedal_policy.closed_threshold
                && prev_opt
                    .map(|p| p < config.pedal_policy.closed_threshold)
                    .unwrap_or(true);
            let fast_chick = prev_opt
                .map(|p| {
                    cc.value > p
                        && cc.value.saturating_sub(p) >= config.pedal_policy.chick_trigger_delta
                        && cc.value >= config.pedal_policy.half_open_threshold
                })
                .unwrap_or(false);
            if !crossed_closed && !fast_chick {
                continue;
            }
            for target_idx in 0..ordered_notes.len() {
                let target = &ordered_notes[target_idx];
                if target.bypass_choke || resolved[target_idx].suppressed {
                    continue;
                }
                if !channels_match(config.channel_scope, cc.channel, target.channel) {
                    continue;
                }
                if !is_open_hihat_candidate(target) {
                    continue;
                }
                if target.start_tick >= cc.tick
                    || resolved[target_idx].effective_end_tick <= cc.tick
                {
                    continue;
                }
                let reason = ChokeReason::PedalClose {
                    cc_event_id: cc.event_id,
                    cc_value: cc.value,
                };
                if apply_truncation(
                    &mut resolved[target_idx],
                    cc.tick,
                    pedal_fade,
                    reason,
                    &mut audit,
                ) {
                    pedal_chokes += 1;
                }
            }
        }
    }

    let mut choked_notes: usize = 0;
    let mut suppressed_notes: usize = 0;
    let mut total_trimmed_ticks: u64 = 0;
    let mut max_single_trim_ticks: u64 = 0;
    for n in &resolved {
        if n.choked {
            choked_notes += 1;
        }
        if n.suppressed {
            suppressed_notes += 1;
        }
        let trimmed = n.trimmed_ticks();
        total_trimmed_ticks = total_trimmed_ticks.saturating_add(trimmed);
        if trimmed > max_single_trim_ticks {
            max_single_trim_ticks = trimmed;
        }
    }

    let fingerprint = compute_plan_fingerprint(&resolved, &audit);
    let summary = ChokeResolutionSummary {
        total_notes: resolved.len(),
        choked_notes,
        suppressed_notes,
        pedal_chokes,
        self_retriggers,
        total_trimmed_ticks,
        max_single_trim_ticks,
        per_group_choke_counts,
    };

    Ok(ChokeResolutionPlan {
        notes: resolved,
        audit,
        summary,
        fingerprint,
    })
}

pub fn verify_plan_fingerprint(plan: &ChokeResolutionPlan) -> bool {
    compute_plan_fingerprint(&plan.notes, &plan.audit) == plan.fingerprint
}

pub fn audit_plan(plan: &ChokeResolutionPlan) -> Vec<String> {
    let mut warnings = Vec::new();
    if !verify_plan_fingerprint(plan) {
        warnings.push(String::from("计划指纹校验失败：结果可能已被篡改"));
    }
    for n in &plan.notes {
        if n.effective_end_tick > n.original_end_tick {
            warnings.push(format!(
                "音符事件 {} 截断后结束刻度大于原始结束刻度",
                n.event_id
            ));
        }
        if n.effective_end_tick < n.start_tick {
            warnings.push(format!("音符事件 {} 结束刻度早于起始刻度", n.event_id));
        }
        if n.fade_start_tick > n.fade_end_tick {
            warnings.push(format!("音符事件 {} 淡出区间起止倒置", n.event_id));
        }
        if n.suppressed && n.effective_end_tick != n.start_tick {
            warnings.push(format!("被抑制的音符事件 {} 时长未归零", n.event_id));
        }
    }
    warnings
}

#[cfg(test)]
mod tests;
