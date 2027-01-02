use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIDI_CHANNEL_COUNT: usize = 16;
const MAX_MIDI_DATA: u8 = 127;
const MAX_PITCH_BEND_14BIT: u16 = 16383;
const CENTER_PITCH_BEND_14BIT: u16 = 8192;
const DEFAULT_TIMBRE_NEUTRAL: u8 = 64;
const DEFAULT_VOLUME: u8 = 100;
const DEFAULT_PAN_CENTER: u8 = 64;
const DEFAULT_EXPRESSION: u8 = 127;
const MAX_PITCH_BEND_RANGE_SEMITONES: u8 = 96;
const MAX_AUDIT_EVENTS: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArbiterError {
    InvalidZoneConfiguration(String),
    InvalidChannelNumber {
        channel: u8,
    },
    InvalidNoteNumber {
        note: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidPitchBendValue {
        value: u16,
    },
    InvalidPitchBendRange {
        semitones: u8,
    },
    InvalidCcNumber {
        controller: u8,
    },
    InvalidCcValue {
        value: u8,
    },
    InvalidReleaseTailTicks {
        ticks: u64,
    },
    DuplicateZoneId {
        zone_id: u16,
    },
    ZoneNotFound {
        zone_id: u16,
    },
    MemberChannelConflict {
        channel: u8,
        existing_zone_id: u16,
        requested_zone_id: u16,
    },
    ChannelNotAssigned {
        channel: u8,
    },
    ChannelQuarantined {
        channel: u8,
    },
    VoiceNotFound {
        voice_id: u64,
    },
    VoiceAlreadyReleasing {
        voice_id: u64,
    },
    VoiceAlreadyRetired {
        voice_id: u64,
    },
    PoolExhausted {
        zone_id: u16,
        active_voices: usize,
        max_voices: usize,
    },
    NoStealableVoice {
        zone_id: u16,
    },
    TimestampRegression {
        current_tick: u64,
        requested_tick: u64,
    },
}

impl fmt::Display for ArbiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidZoneConfiguration(reason) => {
                write!(f, "MPE 分区配置无效：{reason}")
            }
            Self::InvalidChannelNumber { channel } => {
                write!(f, "MIDI 通道编号超出范围（允许 0 至 15）：{channel}")
            }
            Self::InvalidNoteNumber { note } => {
                write!(f, "MIDI 音高编号超出范围（允许 0 至 127）：{note}")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "MIDI 力度值超出范围（允许 0 至 127）：{velocity}")
            }
            Self::InvalidPitchBendValue { value } => {
                write!(f, "弯音数值超出 14 位范围（允许 0 至 16383）：{value}")
            }
            Self::InvalidPitchBendRange { semitones } => {
                write!(f, "弯音范围半音数超出允许值（允许 1 至 96）：{semitones}")
            }
            Self::InvalidCcNumber { controller } => {
                write!(f, "MIDI 控制器编号超出范围（允许 0 至 127）：{controller}")
            }
            Self::InvalidCcValue { value } => {
                write!(f, "MIDI 控制器数值超出范围（允许 0 至 127）：{value}")
            }
            Self::InvalidReleaseTailTicks { ticks } => {
                write!(f, "释音尾声延迟回收时长配置无效：{ticks}")
            }
            Self::DuplicateZoneId { zone_id } => {
                write!(f, "MPE 分区标识已存在：{zone_id}")
            }
            Self::ZoneNotFound { zone_id } => {
                write!(f, "未找到指定的 MPE 分区：{zone_id}")
            }
            Self::MemberChannelConflict {
                channel,
                existing_zone_id,
                requested_zone_id,
            } => {
                write!(
                    f,
                    "MIDI 通道 {channel} 已被分区 {existing_zone_id} 占用，无法分配给分区 {requested_zone_id}"
                )
            }
            Self::ChannelNotAssigned { channel } => {
                write!(f, "MIDI 通道 {channel} 尚未纳入任何 MPE 分区")
            }
            Self::ChannelQuarantined { channel } => {
                write!(f, "MIDI 通道 {channel} 当前处于隔离保护状态，禁止操作")
            }
            Self::VoiceNotFound { voice_id } => {
                write!(f, "未找到对应的声部租约记录：{voice_id}")
            }
            Self::VoiceAlreadyReleasing { voice_id } => {
                write!(f, "声部 {voice_id} 已处于释音尾声阶段")
            }
            Self::VoiceAlreadyRetired { voice_id } => {
                write!(f, "声部 {voice_id} 已完成回收退役")
            }
            Self::PoolExhausted {
                zone_id,
                active_voices,
                max_voices,
            } => {
                write!(
                    f,
                    "分区 {zone_id} 成员通道声部池已耗尽（当前 {active_voices}，上限 {max_voices}），且策略禁止抢占"
                )
            }
            Self::NoStealableVoice { zone_id } => {
                write!(f, "分区 {zone_id} 当前无可抢占的候选声部")
            }
            Self::TimestampRegression {
                current_tick,
                requested_tick,
            } => {
                write!(
                    f,
                    "仲裁时钟不可回退：当前 tick={current_tick}，请求 tick={requested_tick}"
                )
            }
        }
    }
}

impl core::error::Error for ArbiterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

impl MpeZoneKind {
    pub fn manager_channel(self) -> u8 {
        match self {
            Self::Lower => 0,
            Self::Upper => 15,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lower => "下区",
            Self::Upper => "上区",
        }
    }

    pub fn member_channels(self, count: u8) -> Result<Vec<u8>, ArbiterError> {
        if count == 0 || count > 15 {
            return Err(ArbiterError::InvalidZoneConfiguration(format!(
                "{}成员通道数必须在 1 至 15 之间，实际为 {count}",
                self.label_zh()
            )));
        }
        let mut channels = Vec::with_capacity(usize::from(count));
        match self {
            Self::Lower => {
                for offset in 1..=count {
                    channels.push(offset);
                }
            }
            Self::Upper => {
                for offset in 1..=count {
                    let ch = 15u8.saturating_sub(offset);
                    channels.push(ch);
                }
            }
        }
        Ok(channels)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SamePitchReusePolicy {
    Disabled,
    RetriggerActiveOnly,
    RetriggerActiveOrReleasing,
}

impl SamePitchReusePolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disabled => "禁用同音高复用",
            Self::RetriggerActiveOnly => "仅复用在响同音高声部",
            Self::RetriggerActiveOrReleasing => "优先复用在响或尾声同音高声部",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStealPolicy {
    RejectWhenFull,
    OldestActiveFirst,
    QuietVelocityFirst,
    OldestReleasingThenQuiet,
    WeightedScore {
        age_weight_bps: u32,
        velocity_weight_bps: u32,
        releasing_bonus_bps: u32,
    },
}

impl VoiceStealPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RejectWhenFull => "满载拒绝抢占",
            Self::OldestActiveFirst => "最早起音优先抢占",
            Self::QuietVelocityFirst => "最轻力度优先抢占",
            Self::OldestReleasingThenQuiet => "释音尾声优先其后最轻力度",
            Self::WeightedScore { .. } => "权重综合评分抢占",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneConfig {
    pub zone_id: u16,
    pub kind: MpeZoneKind,
    pub member_channel_count: u8,
    pub master_pitch_bend_range_semitones: u8,
    pub member_pitch_bend_range_semitones: u8,
    pub max_voices_per_channel: usize,
    pub release_tail_ticks: u64,
    pub steal_policy: VoiceStealPolicy,
    pub same_pitch_reuse: SamePitchReusePolicy,
    pub neutral_timbre_cc74: u8,
}

impl MpeZoneConfig {
    pub fn lower_default(zone_id: u16, member_channel_count: u8) -> Self {
        Self {
            zone_id,
            kind: MpeZoneKind::Lower,
            member_channel_count,
            master_pitch_bend_range_semitones: 2,
            member_pitch_bend_range_semitones: 48,
            max_voices_per_channel: 1,
            release_tail_ticks: 240,
            steal_policy: VoiceStealPolicy::OldestReleasingThenQuiet,
            same_pitch_reuse: SamePitchReusePolicy::RetriggerActiveOrReleasing,
            neutral_timbre_cc74: DEFAULT_TIMBRE_NEUTRAL,
        }
    }

    pub fn upper_default(zone_id: u16, member_channel_count: u8) -> Self {
        Self {
            zone_id,
            kind: MpeZoneKind::Upper,
            member_channel_count,
            master_pitch_bend_range_semitones: 2,
            member_pitch_bend_range_semitones: 48,
            max_voices_per_channel: 1,
            release_tail_ticks: 240,
            steal_policy: VoiceStealPolicy::OldestReleasingThenQuiet,
            same_pitch_reuse: SamePitchReusePolicy::RetriggerActiveOrReleasing,
            neutral_timbre_cc74: DEFAULT_TIMBRE_NEUTRAL,
        }
    }

    pub fn validate(&self) -> Result<Vec<u8>, ArbiterError> {
        let members = self.kind.member_channels(self.member_channel_count)?;
        if self.master_pitch_bend_range_semitones == 0
            || self.master_pitch_bend_range_semitones > MAX_PITCH_BEND_RANGE_SEMITONES
        {
            return Err(ArbiterError::InvalidPitchBendRange {
                semitones: self.master_pitch_bend_range_semitones,
            });
        }
        if self.member_pitch_bend_range_semitones == 0
            || self.member_pitch_bend_range_semitones > MAX_PITCH_BEND_RANGE_SEMITONES
        {
            return Err(ArbiterError::InvalidPitchBendRange {
                semitones: self.member_pitch_bend_range_semitones,
            });
        }
        if self.max_voices_per_channel == 0 {
            return Err(ArbiterError::InvalidZoneConfiguration(
                "单通道最大声部数必须大于等于 1".to_string(),
            ));
        }
        if self.neutral_timbre_cc74 > MAX_MIDI_DATA {
            return Err(ArbiterError::InvalidCcValue {
                value: self.neutral_timbre_cc74,
            });
        }
        Ok(members)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeExpressionState {
    pub pitch_bend_14bit: u16,
    pub channel_pressure: u8,
    pub timbre_cc74: u8,
    pub sustain_cc64: u8,
    pub sostenuto_cc66: u8,
    pub expression_cc11: u8,
    pub volume_cc7: u8,
    pub pan_cc10: u8,
    pub custom_cc: BTreeMap<u8, u8>,
}

impl MpeExpressionState {
    pub fn neutral(neutral_timbre_cc74: u8) -> Self {
        Self {
            pitch_bend_14bit: CENTER_PITCH_BEND_14BIT,
            channel_pressure: 0,
            timbre_cc74: neutral_timbre_cc74,
            sustain_cc64: 0,
            sostenuto_cc66: 0,
            expression_cc11: DEFAULT_EXPRESSION,
            volume_cc7: DEFAULT_VOLUME,
            pan_cc10: DEFAULT_PAN_CENTER,
            custom_cc: BTreeMap::new(),
        }
    }

    pub fn is_neutral(&self, neutral_timbre_cc74: u8) -> bool {
        self.pitch_bend_14bit == CENTER_PITCH_BEND_14BIT
            && self.channel_pressure == 0
            && self.timbre_cc74 == neutral_timbre_cc74
            && self.sustain_cc64 == 0
            && self.sostenuto_cc66 == 0
            && self.expression_cc11 == DEFAULT_EXPRESSION
            && self.volume_cc7 == DEFAULT_VOLUME
            && self.pan_cc10 == DEFAULT_PAN_CENTER
            && self.custom_cc.is_empty()
    }

    pub fn reset_to_neutral(&mut self, neutral_timbre_cc74: u8) {
        self.pitch_bend_14bit = CENTER_PITCH_BEND_14BIT;
        self.channel_pressure = 0;
        self.timbre_cc74 = neutral_timbre_cc74;
        self.sustain_cc64 = 0;
        self.sostenuto_cc66 = 0;
        self.expression_cc11 = DEFAULT_EXPRESSION;
        self.volume_cc7 = DEFAULT_VOLUME;
        self.pan_cc10 = DEFAULT_PAN_CENTER;
        self.custom_cc.clear();
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelResetCommand {
    AllSoundOff {
        channel: u8,
    },
    AllNotesOff {
        channel: u8,
    },
    ResetAllControllers {
        channel: u8,
    },
    PitchBendCenter {
        channel: u8,
        value: u16,
    },
    ChannelPressureZero {
        channel: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelResetPlan {
    pub channel: u8,
    pub hard_cut_sound: bool,
    pub commands: Vec<ChannelResetCommand>,
}

impl ChannelResetPlan {
    pub fn build(
        channel: u8,
        neutral_timbre_cc74: u8,
        expression: &MpeExpressionState,
        hard_cut_sound: bool,
    ) -> Self {
        let mut commands = Vec::new();
        if hard_cut_sound {
            commands.push(ChannelResetCommand::AllSoundOff { channel });
        } else {
            commands.push(ChannelResetCommand::AllNotesOff { channel });
        }
        commands.push(ChannelResetCommand::ResetAllControllers { channel });
        if expression.pitch_bend_14bit != CENTER_PITCH_BEND_14BIT {
            commands.push(ChannelResetCommand::PitchBendCenter {
                channel,
                value: CENTER_PITCH_BEND_14BIT,
            });
        }
        if expression.channel_pressure != 0 {
            commands.push(ChannelResetCommand::ChannelPressureZero { channel });
        }
        if expression.timbre_cc74 != neutral_timbre_cc74 {
            commands.push(ChannelResetCommand::ControlChange {
                channel,
                controller: 74,
                value: neutral_timbre_cc74,
            });
        }
        if expression.sustain_cc64 != 0 {
            commands.push(ChannelResetCommand::ControlChange {
                channel,
                controller: 64,
                value: 0,
            });
        }
        if expression.sostenuto_cc66 != 0 {
            commands.push(ChannelResetCommand::ControlChange {
                channel,
                controller: 66,
                value: 0,
            });
        }
        if expression.expression_cc11 != DEFAULT_EXPRESSION {
            commands.push(ChannelResetCommand::ControlChange {
                channel,
                controller: 11,
                value: DEFAULT_EXPRESSION,
            });
        }
        if expression.volume_cc7 != DEFAULT_VOLUME {
            commands.push(ChannelResetCommand::ControlChange {
                channel,
                controller: 7,
                value: DEFAULT_VOLUME,
            });
        }
        if expression.pan_cc10 != DEFAULT_PAN_CENTER {
            commands.push(ChannelResetCommand::ControlChange {
                channel,
                controller: 10,
                value: DEFAULT_PAN_CENTER,
            });
        }
        for controller in expression.custom_cc.keys() {
            commands.push(ChannelResetCommand::ControlChange {
                channel,
                controller: *controller,
                value: 0,
            });
        }
        Self {
            channel,
            hard_cut_sound,
            commands,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaseState {
    Idle,
    Active,
    ReleasingTail,
    Quarantined,
}

impl LeaseState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Active => "占用中",
            Self::ReleasingTail => "尾声回收中",
            Self::Quarantined => "隔离保护",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceState {
    Active,
    SustainedByPedal,
    ReleasingTail,
    Stolen,
    Retired,
}

impl VoiceState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "发声中",
            Self::SustainedByPedal => "延音踏板保持中",
            Self::ReleasingTail => "释音尾声",
            Self::Stolen => "被抢占",
            Self::Retired => "已回收",
        }
    }

    pub fn is_live(self) -> bool {
        matches!(
            self,
            Self::Active | Self::SustainedByPedal | Self::ReleasingTail
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceRecord {
    pub voice_id: u64,
    pub zone_id: u16,
    pub channel: u8,
    pub lease_epoch: u64,
    pub note: u8,
    pub velocity: u8,
    pub started_tick: u64,
    pub release_started_tick: Option<u64>,
    pub tail_expires_at_tick: Option<u64>,
    pub state: VoiceState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelSlot {
    pub channel: u8,
    pub zone_id: u16,
    pub state: LeaseState,
    pub lease_epoch: u64,
    pub active_voice_ids: BTreeSet<u64>,
    pub last_assigned_tick: u64,
    pub last_released_tick: u64,
    pub tail_expires_at_tick: Option<u64>,
    pub expression: MpeExpressionState,
    pub quarantine_reason: Option<String>,
    pub total_leases_granted: u64,
    pub total_steals_suffered: u64,
    pub total_reclaims_completed: u64,
    pub total_resets_executed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AllocationOutcome {
    FreshChannel {
        voice_id: u64,
        channel: u8,
        lease_epoch: u64,
        reset_plan: ChannelResetPlan,
    },
    ReclaimedTailChannel {
        voice_id: u64,
        channel: u8,
        lease_epoch: u64,
        reset_plan: ChannelResetPlan,
    },
    ReusedSamePitch {
        voice_id: u64,
        previous_voice_id: u64,
        channel: u8,
        lease_epoch: u64,
        previous_state: VoiceState,
        reset_plan: ChannelResetPlan,
    },
    SharedChannel {
        voice_id: u64,
        channel: u8,
        lease_epoch: u64,
        channel_voice_count: usize,
    },
    StolenVoice {
        voice_id: u64,
        stolen_voice_id: u64,
        stolen_note: u8,
        stolen_velocity: u8,
        channel: u8,
        lease_epoch: u64,
        policy: VoiceStealPolicy,
        reset_plan: ChannelResetPlan,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteOffOutcome {
    EnteredReleaseTail {
        voice_id: u64,
        channel: u8,
        note: u8,
        tail_expires_at_tick: u64,
    },
    HeldBySustainPedal {
        voice_id: u64,
        channel: u8,
        note: u8,
    },
    ImmediatelyReclaimed {
        voice_id: u64,
        channel: u8,
        note: u8,
        reset_plan: ChannelResetPlan,
    },
    IgnoredNoMatchingVoice {
        zone_id: u16,
        note: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReclaimReport {
    pub tick: u64,
    pub retired_voice_ids: Vec<u64>,
    pub reclaimed_channels: Vec<u8>,
    pub reset_plans: Vec<ChannelResetPlan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArbiterEvent {
    ZoneRegistered {
        zone_id: u16,
        kind: MpeZoneKind,
        member_channels: Vec<u8>,
    },
    ZoneRemoved {
        zone_id: u16,
    },
    LeaseGranted {
        tick: u64,
        zone_id: u16,
        channel: u8,
        voice_id: u64,
        note: u8,
        velocity: u8,
    },
    SamePitchReused {
        tick: u64,
        zone_id: u16,
        channel: u8,
        previous_voice_id: u64,
        new_voice_id: u64,
        note: u8,
    },
    VoiceStolen {
        tick: u64,
        zone_id: u16,
        channel: u8,
        stolen_voice_id: u64,
        new_voice_id: u64,
        stolen_note: u8,
        stolen_velocity: u8,
    },
    ReleaseTailStarted {
        tick: u64,
        zone_id: u16,
        channel: u8,
        voice_id: u64,
        expires_at_tick: u64,
    },
    ChannelReclaimed {
        tick: u64,
        zone_id: u16,
        channel: u8,
        reset_commands: usize,
    },
    ChannelQuarantined {
        tick: u64,
        channel: u8,
        reason: String,
    },
    ChannelCleared {
        tick: u64,
        channel: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ArbiterMetrics {
    pub total_note_on: u64,
    pub total_note_off: u64,
    pub total_fresh_allocations: u64,
    pub total_tail_reclaims_on_alloc: u64,
    pub total_same_pitch_reuses: u64,
    pub total_shared_allocations: u64,
    pub total_voice_steals: u64,
    pub total_pool_exhausted: u64,
    pub total_delayed_reclaims: u64,
    pub total_channel_resets: u64,
    pub total_sustain_holds: u64,
    pub total_pedal_releases: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub zone_count: usize,
    pub channel_count: usize,
    pub live_voice_count: usize,
    pub retired_voice_count: usize,
    pub idle_channel_count: usize,
    pub active_channel_count: usize,
    pub releasing_channel_count: usize,
    pub quarantined_channel_count: usize,
    pub findings: Vec<String>,
}

impl AuditReport {
    pub fn is_healthy(&self) -> bool {
        self.findings.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct MpeZoneChannelLeaseArbiter {
    current_tick: u64,
    next_voice_id: u64,
    zones: BTreeMap<u16, MpeZoneConfig>,
    zone_members: BTreeMap<u16, Vec<u8>>,
    channel_slots: BTreeMap<u8, ChannelSlot>,
    voices: BTreeMap<u64, VoiceRecord>,
    pitch_index: BTreeMap<(u16, u8), BTreeSet<u64>>,
    events: Vec<ArbiterEvent>,
    metrics: ArbiterMetrics,
}

impl Default for MpeZoneChannelLeaseArbiter {
    fn default() -> Self {
        Self::new()
    }
}

impl MpeZoneChannelLeaseArbiter {
    pub fn new() -> Self {
        Self {
            current_tick: 0,
            next_voice_id: 1,
            zones: BTreeMap::new(),
            zone_members: BTreeMap::new(),
            channel_slots: BTreeMap::new(),
            voices: BTreeMap::new(),
            pitch_index: BTreeMap::new(),
            events: Vec::new(),
            metrics: ArbiterMetrics::default(),
        }
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn metrics(&self) -> &ArbiterMetrics {
        &self.metrics
    }

    pub fn events(&self) -> &[ArbiterEvent] {
        &self.events
    }

    pub fn channel_slot(&self, channel: u8) -> Option<&ChannelSlot> {
        self.channel_slots.get(&channel)
    }

    pub fn voice(&self, voice_id: u64) -> Option<&VoiceRecord> {
        self.voices.get(&voice_id)
    }

    pub fn zone_config(&self, zone_id: u16) -> Option<&MpeZoneConfig> {
        self.zones.get(&zone_id)
    }

    pub fn zone_member_channels(&self, zone_id: u16) -> Option<&[u8]> {
        match self.zone_members.get(&zone_id) {
            Some(channels) => Some(channels.as_slice()),
            None => None,
        }
    }

    pub fn register_zone(&mut self, config: MpeZoneConfig) -> Result<Vec<u8>, ArbiterError> {
        if self.zones.contains_key(&config.zone_id) {
            return Err(ArbiterError::DuplicateZoneId {
                zone_id: config.zone_id,
            });
        }
        let members = config.validate()?;
        let manager = config.kind.manager_channel();
        for existing_zone in self.zones.values() {
            if existing_zone.kind == config.kind {
                return Err(ArbiterError::InvalidZoneConfiguration(format!(
                    "已存在同类型{}（分区标识 {}），禁止重复挂载主控制通道 {manager}",
                    config.kind.label_zh(),
                    existing_zone.zone_id
                )));
            }
        }
        for ch in &members {
            if let Some(existing_slot) = self.channel_slots.get(ch) {
                return Err(ArbiterError::MemberChannelConflict {
                    channel: *ch,
                    existing_zone_id: existing_slot.zone_id,
                    requested_zone_id: config.zone_id,
                });
            }
        }
        for ch in &members {
            self.channel_slots.insert(
                *ch,
                ChannelSlot {
                    channel: *ch,
                    zone_id: config.zone_id,
                    state: LeaseState::Idle,
                    lease_epoch: 0,
                    active_voice_ids: BTreeSet::new(),
                    last_assigned_tick: 0,
                    last_released_tick: 0,
                    tail_expires_at_tick: None,
                    expression: MpeExpressionState::neutral(config.neutral_timbre_cc74),
                    quarantine_reason: None,
                    total_leases_granted: 0,
                    total_steals_suffered: 0,
                    total_reclaims_completed: 0,
                    total_resets_executed: 0,
                },
            );
        }
        let zone_id = config.zone_id;
        let kind = config.kind;
        self.zones.insert(zone_id, config);
        self.zone_members.insert(zone_id, members.clone());
        self.push_event(ArbiterEvent::ZoneRegistered {
            zone_id,
            kind,
            member_channels: members.clone(),
        });
        Ok(members)
    }

    pub fn remove_zone(&mut self, zone_id: u16) -> Result<Vec<ChannelResetPlan>, ArbiterError> {
        let config = match self.zones.remove(&zone_id) {
            Some(cfg) => cfg,
            None => return Err(ArbiterError::ZoneNotFound { zone_id }),
        };
        let members = match self.zone_members.remove(&zone_id) {
            Some(list) => list,
            None => Vec::new(),
        };
        let mut reset_plans = Vec::new();
        for ch in members {
            if let Some(slot) = self.channel_slots.remove(&ch) {
                let plan =
                    ChannelResetPlan::build(ch, config.neutral_timbre_cc74, &slot.expression, true);
                for voice_id in slot.active_voice_ids {
                    let removed = if let Some(voice) = self.voices.get_mut(&voice_id) {
                        let zid = voice.zone_id;
                        let note = voice.note;
                        voice.state = VoiceState::Retired;
                        voice.tail_expires_at_tick = None;
                        Some((zid, note))
                    } else {
                        None
                    };
                    if let Some((zid, note)) = removed {
                        self.remove_pitch_index(zid, note, voice_id);
                    }
                }
                self.metrics.total_channel_resets =
                    self.metrics.total_channel_resets.saturating_add(1);
                reset_plans.push(plan);
            }
        }
        self.push_event(ArbiterEvent::ZoneRemoved { zone_id });
        Ok(reset_plans)
    }

    pub fn note_on(
        &mut self,
        zone_id: u16,
        note: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<AllocationOutcome, ArbiterError> {
        self.ensure_tick(tick)?;
        if note > MAX_MIDI_DATA {
            return Err(ArbiterError::InvalidNoteNumber { note });
        }
        if velocity > MAX_MIDI_DATA {
            return Err(ArbiterError::InvalidVelocity { velocity });
        }
        let config = match self.zones.get(&zone_id) {
            Some(cfg) => cfg.clone(),
            None => return Err(ArbiterError::ZoneNotFound { zone_id }),
        };
        self.metrics.total_note_on = self.metrics.total_note_on.saturating_add(1);

        let members = match self.zone_members.get(&zone_id) {
            Some(list) => list.clone(),
            None => return Err(ArbiterError::ZoneNotFound { zone_id }),
        };

        if let Some(reused_voice_id) =
            self.find_same_pitch_reuse_candidate(zone_id, note, config.same_pitch_reuse)
        {
            return self.execute_same_pitch_reuse(&config, reused_voice_id, note, velocity, tick);
        }

        if let Some(channel) = self.pick_idle_channel(&members) {
            return self.allocate_on_clean_channel(&config, channel, note, velocity, tick, false);
        }

        if let Some(channel) = self.pick_shared_channel(&members, config.max_voices_per_channel) {
            return self.allocate_shared_channel(&config, channel, note, velocity, tick);
        }

        if let Some(channel) = self.pick_oldest_releasing_channel(&members) {
            return self.allocate_on_clean_channel(&config, channel, note, velocity, tick, true);
        }

        match config.steal_policy {
            VoiceStealPolicy::RejectWhenFull => {
                self.metrics.total_pool_exhausted =
                    self.metrics.total_pool_exhausted.saturating_add(1);
                let active_voices = self.count_live_voices_in_zone(zone_id);
                let max_voices = members.len().saturating_mul(config.max_voices_per_channel);
                Err(ArbiterError::PoolExhausted {
                    zone_id,
                    active_voices,
                    max_voices,
                })
            }
            policy => {
                let victim_id = match self.select_steal_victim(zone_id, &members, policy, tick) {
                    Some(id) => id,
                    None => return Err(ArbiterError::NoStealableVoice { zone_id }),
                };
                self.execute_voice_steal(&config, victim_id, note, velocity, tick, policy)
            }
        }
    }

    pub fn note_off(
        &mut self,
        zone_id: u16,
        note: u8,
        tick: u64,
    ) -> Result<NoteOffOutcome, ArbiterError> {
        self.ensure_tick(tick)?;
        if note > MAX_MIDI_DATA {
            return Err(ArbiterError::InvalidNoteNumber { note });
        }
        let config = match self.zones.get(&zone_id) {
            Some(cfg) => cfg.clone(),
            None => return Err(ArbiterError::ZoneNotFound { zone_id }),
        };
        self.metrics.total_note_off = self.metrics.total_note_off.saturating_add(1);

        let target_voice_id = self.find_oldest_active_voice_for_pitch(zone_id, note);
        let voice_id = match target_voice_id {
            Some(id) => id,
            None => {
                return Ok(NoteOffOutcome::IgnoredNoMatchingVoice { zone_id, note });
            }
        };
        self.release_voice_internal(&config, voice_id, tick, false)
    }

    pub fn note_off_voice(
        &mut self,
        voice_id: u64,
        tick: u64,
    ) -> Result<NoteOffOutcome, ArbiterError> {
        self.ensure_tick(tick)?;
        let (zone_id, state) = match self.voices.get(&voice_id) {
            Some(v) => (v.zone_id, v.state),
            None => return Err(ArbiterError::VoiceNotFound { voice_id }),
        };
        match state {
            VoiceState::ReleasingTail => {
                return Err(ArbiterError::VoiceAlreadyReleasing { voice_id });
            }
            VoiceState::Retired | VoiceState::Stolen => {
                return Err(ArbiterError::VoiceAlreadyRetired { voice_id });
            }
            VoiceState::Active | VoiceState::SustainedByPedal => {}
        }
        let config = match self.zones.get(&zone_id) {
            Some(cfg) => cfg.clone(),
            None => return Err(ArbiterError::ZoneNotFound { zone_id }),
        };
        self.metrics.total_note_off = self.metrics.total_note_off.saturating_add(1);
        self.release_voice_internal(&config, voice_id, tick, false)
    }

    pub fn set_pitch_bend(
        &mut self,
        channel: u8,
        value: u16,
        tick: u64,
    ) -> Result<(), ArbiterError> {
        self.ensure_tick(tick)?;
        if channel as usize >= MIDI_CHANNEL_COUNT {
            return Err(ArbiterError::InvalidChannelNumber { channel });
        }
        if value > MAX_PITCH_BEND_14BIT {
            return Err(ArbiterError::InvalidPitchBendValue { value });
        }
        let slot = match self.channel_slots.get_mut(&channel) {
            Some(s) => s,
            None => return Err(ArbiterError::ChannelNotAssigned { channel }),
        };
        if slot.state == LeaseState::Quarantined {
            return Err(ArbiterError::ChannelQuarantined { channel });
        }
        slot.expression.pitch_bend_14bit = value;
        Ok(())
    }

    pub fn set_channel_pressure(
        &mut self,
        channel: u8,
        pressure: u8,
        tick: u64,
    ) -> Result<(), ArbiterError> {
        self.ensure_tick(tick)?;
        if channel as usize >= MIDI_CHANNEL_COUNT {
            return Err(ArbiterError::InvalidChannelNumber { channel });
        }
        if pressure > MAX_MIDI_DATA {
            return Err(ArbiterError::InvalidVelocity { velocity: pressure });
        }
        let slot = match self.channel_slots.get_mut(&channel) {
            Some(s) => s,
            None => return Err(ArbiterError::ChannelNotAssigned { channel }),
        };
        if slot.state == LeaseState::Quarantined {
            return Err(ArbiterError::ChannelQuarantined { channel });
        }
        slot.expression.channel_pressure = pressure;
        Ok(())
    }

    pub fn set_cc(
        &mut self,
        channel: u8,
        controller: u8,
        value: u8,
        tick: u64,
    ) -> Result<Vec<NoteOffOutcome>, ArbiterError> {
        self.ensure_tick(tick)?;
        if channel as usize >= MIDI_CHANNEL_COUNT {
            return Err(ArbiterError::InvalidChannelNumber { channel });
        }
        if controller > MAX_MIDI_DATA {
            return Err(ArbiterError::InvalidCcNumber { controller });
        }
        if value > MAX_MIDI_DATA {
            return Err(ArbiterError::InvalidCcValue { value });
        }
        let (zone_id, prev_sustain, voice_ids) = match self.channel_slots.get_mut(&channel) {
            Some(slot) => {
                if slot.state == LeaseState::Quarantined {
                    return Err(ArbiterError::ChannelQuarantined { channel });
                }
                let prev = slot.expression.sustain_cc64;
                match controller {
                    7 => slot.expression.volume_cc7 = value,
                    10 => slot.expression.pan_cc10 = value,
                    11 => slot.expression.expression_cc11 = value,
                    64 => slot.expression.sustain_cc64 = value,
                    66 => slot.expression.sostenuto_cc66 = value,
                    74 => slot.expression.timbre_cc74 = value,
                    other => {
                        slot.expression.custom_cc.insert(other, value);
                    }
                }
                let ids: Vec<u64> = slot.active_voice_ids.iter().copied().collect();
                (slot.zone_id, prev, ids)
            }
            None => return Err(ArbiterError::ChannelNotAssigned { channel }),
        };

        let mut outcomes = Vec::new();
        if controller == 64 && prev_sustain >= 64 && value < 64 {
            let config = match self.zones.get(&zone_id) {
                Some(cfg) => cfg.clone(),
                None => return Err(ArbiterError::ZoneNotFound { zone_id }),
            };
            for vid in voice_ids {
                let is_sustained = match self.voices.get(&vid) {
                    Some(v) => v.state == VoiceState::SustainedByPedal,
                    None => false,
                };
                if is_sustained {
                    self.metrics.total_pedal_releases =
                        self.metrics.total_pedal_releases.saturating_add(1);
                    let outcome = self.release_voice_internal(&config, vid, tick, true)?;
                    outcomes.push(outcome);
                }
            }
        }
        Ok(outcomes)
    }

    pub fn advance_tick(&mut self, tick: u64) -> Result<ReclaimReport, ArbiterError> {
        self.ensure_tick(tick)?;
        let mut expired_voice_ids = Vec::new();
        for voice in self.voices.values() {
            if voice.state == VoiceState::ReleasingTail
                && let Some(expires_at) = voice.tail_expires_at_tick
                && tick >= expires_at
            {
                expired_voice_ids.push(voice.voice_id);
            }
        }

        let mut affected_channels = BTreeSet::new();
        for voice_id in &expired_voice_ids {
            if let Some(voice) = self.voices.get_mut(voice_id) {
                let ch = voice.channel;
                let zid = voice.zone_id;
                let note = voice.note;
                voice.state = VoiceState::Retired;
                voice.tail_expires_at_tick = None;
                self.remove_pitch_index(zid, note, *voice_id);
                if let Some(slot) = self.channel_slots.get_mut(&ch) {
                    slot.active_voice_ids.remove(voice_id);
                    affected_channels.insert(ch);
                }
            }
        }

        let mut reclaimed_channels = Vec::new();
        let mut reset_plans = Vec::new();
        for ch in affected_channels {
            let (zone_id, should_reclaim) = match self.channel_slots.get(&ch) {
                Some(slot) => (
                    slot.zone_id,
                    slot.state != LeaseState::Quarantined && slot.active_voice_ids.is_empty(),
                ),
                None => continue,
            };
            if !should_reclaim {
                continue;
            }
            let neutral_timbre = match self.zones.get(&zone_id) {
                Some(cfg) => cfg.neutral_timbre_cc74,
                None => DEFAULT_TIMBRE_NEUTRAL,
            };
            let plan = match self.channel_slots.get_mut(&ch) {
                Some(slot) => {
                    let plan = ChannelResetPlan::build(ch, neutral_timbre, &slot.expression, false);
                    slot.expression.reset_to_neutral(neutral_timbre);
                    slot.state = LeaseState::Idle;
                    slot.tail_expires_at_tick = None;
                    slot.last_released_tick = tick;
                    slot.total_reclaims_completed = slot.total_reclaims_completed.saturating_add(1);
                    slot.total_resets_executed = slot.total_resets_executed.saturating_add(1);
                    plan
                }
                None => continue,
            };
            let cmd_count = plan.commands.len();
            self.metrics.total_delayed_reclaims =
                self.metrics.total_delayed_reclaims.saturating_add(1);
            self.metrics.total_channel_resets = self.metrics.total_channel_resets.saturating_add(1);
            reclaimed_channels.push(ch);
            reset_plans.push(plan);
            self.push_event(ArbiterEvent::ChannelReclaimed {
                tick,
                zone_id,
                channel: ch,
                reset_commands: cmd_count,
            });
        }

        Ok(ReclaimReport {
            tick,
            retired_voice_ids: expired_voice_ids,
            reclaimed_channels,
            reset_plans,
        })
    }

    pub fn force_reclaim_channel(
        &mut self,
        channel: u8,
        tick: u64,
    ) -> Result<ChannelResetPlan, ArbiterError> {
        self.ensure_tick(tick)?;
        if channel as usize >= MIDI_CHANNEL_COUNT {
            return Err(ArbiterError::InvalidChannelNumber { channel });
        }
        let (zone_id, voice_ids) = match self.channel_slots.get(&channel) {
            Some(slot) => (
                slot.zone_id,
                slot.active_voice_ids.iter().copied().collect::<Vec<_>>(),
            ),
            None => return Err(ArbiterError::ChannelNotAssigned { channel }),
        };
        let neutral_timbre = match self.zones.get(&zone_id) {
            Some(cfg) => cfg.neutral_timbre_cc74,
            None => DEFAULT_TIMBRE_NEUTRAL,
        };
        for voice_id in voice_ids {
            if let Some(voice) = self.voices.get_mut(&voice_id) {
                let zid = voice.zone_id;
                let note = voice.note;
                voice.state = VoiceState::Retired;
                voice.tail_expires_at_tick = None;
                self.remove_pitch_index(zid, note, voice_id);
            }
        }
        let plan = match self.channel_slots.get_mut(&channel) {
            Some(slot) => {
                let plan = ChannelResetPlan::build(channel, neutral_timbre, &slot.expression, true);
                slot.active_voice_ids.clear();
                slot.expression.reset_to_neutral(neutral_timbre);
                slot.tail_expires_at_tick = None;
                slot.last_released_tick = tick;
                slot.total_reclaims_completed = slot.total_reclaims_completed.saturating_add(1);
                slot.total_resets_executed = slot.total_resets_executed.saturating_add(1);
                if slot.state != LeaseState::Quarantined {
                    slot.state = LeaseState::Idle;
                }
                plan
            }
            None => return Err(ArbiterError::ChannelNotAssigned { channel }),
        };
        let cmd_count = plan.commands.len();
        self.metrics.total_channel_resets = self.metrics.total_channel_resets.saturating_add(1);
        self.push_event(ArbiterEvent::ChannelReclaimed {
            tick,
            zone_id,
            channel,
            reset_commands: cmd_count,
        });
        Ok(plan)
    }

    pub fn all_sound_off(
        &mut self,
        zone_id: u16,
        tick: u64,
    ) -> Result<Vec<ChannelResetPlan>, ArbiterError> {
        self.ensure_tick(tick)?;
        let members = match self.zone_members.get(&zone_id) {
            Some(list) => list.clone(),
            None => return Err(ArbiterError::ZoneNotFound { zone_id }),
        };
        let mut plans = Vec::new();
        for ch in members {
            plans.push(self.force_reclaim_channel(ch, tick)?);
        }
        Ok(plans)
    }

    pub fn quarantine_channel(
        &mut self,
        channel: u8,
        reason: &str,
        tick: u64,
    ) -> Result<ChannelResetPlan, ArbiterError> {
        let plan = self.force_reclaim_channel(channel, tick)?;
        if let Some(slot) = self.channel_slots.get_mut(&channel) {
            slot.state = LeaseState::Quarantined;
            slot.quarantine_reason = Some(reason.to_string());
        }
        self.push_event(ArbiterEvent::ChannelQuarantined {
            tick,
            channel,
            reason: reason.to_string(),
        });
        Ok(plan)
    }

    pub fn clear_quarantine(&mut self, channel: u8, tick: u64) -> Result<(), ArbiterError> {
        self.ensure_tick(tick)?;
        if channel as usize >= MIDI_CHANNEL_COUNT {
            return Err(ArbiterError::InvalidChannelNumber { channel });
        }
        let slot = match self.channel_slots.get_mut(&channel) {
            Some(s) => s,
            None => return Err(ArbiterError::ChannelNotAssigned { channel }),
        };
        slot.state = LeaseState::Idle;
        slot.quarantine_reason = None;
        self.push_event(ArbiterEvent::ChannelCleared { tick, channel });
        Ok(())
    }

    pub fn audit_invariants(&self) -> AuditReport {
        let mut findings = Vec::new();
        let mut seen_channels = BTreeSet::new();
        for (zone_id, members) in &self.zone_members {
            let cfg = match self.zones.get(zone_id) {
                Some(c) => c,
                None => {
                    findings.push(format!("分区成员表存在孤立分区标识：{zone_id}"));
                    continue;
                }
            };
            let manager = cfg.kind.manager_channel();
            for ch in members {
                if *ch == manager {
                    findings.push(format!(
                        "分区 {zone_id} 的主控制通道 {manager} 错误地进入成员通道池"
                    ));
                }
                if !seen_channels.insert(*ch) {
                    findings.push(format!("通道 {ch} 被多个分区重复持有"));
                }
            }
        }

        let mut idle_count = 0usize;
        let mut active_count = 0usize;
        let mut releasing_count = 0usize;
        let mut quarantined_count = 0usize;
        for slot in self.channel_slots.values() {
            match slot.state {
                LeaseState::Idle => idle_count = idle_count.saturating_add(1),
                LeaseState::Active => active_count = active_count.saturating_add(1),
                LeaseState::ReleasingTail => releasing_count = releasing_count.saturating_add(1),
                LeaseState::Quarantined => quarantined_count = quarantined_count.saturating_add(1),
            }
            if slot.state == LeaseState::Idle && !slot.active_voice_ids.is_empty() {
                findings.push(format!(
                    "空闲通道 {} 仍残留 {} 个未回收声部",
                    slot.channel,
                    slot.active_voice_ids.len()
                ));
            }
            if let Some(cfg) = self.zones.get(&slot.zone_id) {
                if slot.state == LeaseState::Idle
                    && !slot.expression.is_neutral(cfg.neutral_timbre_cc74)
                {
                    findings.push(format!("空闲通道 {} 表达状态未完全归零重置", slot.channel));
                }
            }
            for vid in &slot.active_voice_ids {
                match self.voices.get(vid) {
                    Some(voice) => {
                        if !voice.state.is_live() {
                            findings
                                .push(format!("通道 {} 索引指向已退役声部 {vid}", slot.channel));
                        }
                    }
                    None => {
                        findings.push(format!("通道 {} 索引指向不存在声部 {vid}", slot.channel));
                    }
                }
            }
        }

        let mut live_voices = 0usize;
        let mut retired_voices = 0usize;
        for voice in self.voices.values() {
            if voice.state.is_live() {
                live_voices = live_voices.saturating_add(1);
                match self.channel_slots.get(&voice.channel) {
                    Some(slot) => {
                        if !slot.active_voice_ids.contains(&voice.voice_id) {
                            findings.push(format!(
                                "活跃声部 {} 缺失于通道 {} 的租约集合",
                                voice.voice_id, voice.channel
                            ));
                        }
                    }
                    None => {
                        findings.push(format!(
                            "活跃声部 {} 指向未分配通道 {}",
                            voice.voice_id, voice.channel
                        ));
                    }
                }
            } else {
                retired_voices = retired_voices.saturating_add(1);
            }
        }

        AuditReport {
            zone_count: self.zones.len(),
            channel_count: self.channel_slots.len(),
            live_voice_count: live_voices,
            retired_voice_count: retired_voices,
            idle_channel_count: idle_count,
            active_channel_count: active_count,
            releasing_channel_count: releasing_count,
            quarantined_channel_count: quarantined_count,
            findings,
        }
    }

    pub fn render_status_report(&self) -> String {
        let audit = self.audit_invariants();
        let health = if audit.is_healthy() {
            "正常"
        } else {
            "存在异常"
        };
        format!(
            "MIDI MPE 通道租约仲裁器状态：tick={}，分区数={}，成员通道数={}，在响声部={}，已回收声部={}，空闲通道={}，尾声回收中={}，隔离通道={}，总抢占={}，健康状态={health}",
            self.current_tick,
            audit.zone_count,
            audit.channel_count,
            audit.live_voice_count,
            audit.retired_voice_count,
            audit.idle_channel_count,
            audit.releasing_channel_count,
            audit.quarantined_channel_count,
            self.metrics.total_voice_steals,
        )
    }

    fn ensure_tick(&mut self, tick: u64) -> Result<(), ArbiterError> {
        if tick < self.current_tick {
            return Err(ArbiterError::TimestampRegression {
                current_tick: self.current_tick,
                requested_tick: tick,
            });
        }
        self.current_tick = tick;
        Ok(())
    }

    fn push_event(&mut self, event: ArbiterEvent) {
        if self.events.len() >= MAX_AUDIT_EVENTS {
            self.events.remove(0);
        }
        self.events.push(event);
    }

    fn insert_pitch_index(&mut self, zone_id: u16, note: u8, voice_id: u64) {
        self.pitch_index
            .entry((zone_id, note))
            .or_default()
            .insert(voice_id);
    }

    fn remove_pitch_index(&mut self, zone_id: u16, note: u8, voice_id: u64) {
        let key = (zone_id, note);
        let remove_entry = match self.pitch_index.get_mut(&key) {
            Some(set) => {
                set.remove(&voice_id);
                set.is_empty()
            }
            None => false,
        };
        if remove_entry {
            self.pitch_index.remove(&key);
        }
    }

    fn alloc_voice_id(&mut self) -> u64 {
        let id = self.next_voice_id;
        self.next_voice_id = self.next_voice_id.saturating_add(1);
        id
    }

    fn count_live_voices_in_zone(&self, zone_id: u16) -> usize {
        let mut count = 0usize;
        for voice in self.voices.values() {
            if voice.zone_id == zone_id && voice.state.is_live() {
                count = count.saturating_add(1);
            }
        }
        count
    }

    fn find_same_pitch_reuse_candidate(
        &self,
        zone_id: u16,
        note: u8,
        policy: SamePitchReusePolicy,
    ) -> Option<u64> {
        if policy == SamePitchReusePolicy::Disabled {
            return None;
        }
        let ids = self.pitch_index.get(&(zone_id, note))?;
        let mut best_active: Option<(u64, u64)> = None;
        let mut best_releasing: Option<(u64, u64)> = None;
        for vid in ids {
            let voice = match self.voices.get(vid) {
                Some(v) => v,
                None => continue,
            };
            let ch_quarantined = match self.channel_slots.get(&voice.channel) {
                Some(slot) => slot.state == LeaseState::Quarantined,
                None => true,
            };
            if ch_quarantined {
                continue;
            }
            match voice.state {
                VoiceState::Active | VoiceState::SustainedByPedal => {
                    let cand = (voice.started_tick, voice.voice_id);
                    best_active = match best_active {
                        Some(prev) if prev <= cand => Some(prev),
                        _ => Some(cand),
                    };
                }
                VoiceState::ReleasingTail
                    if policy == SamePitchReusePolicy::RetriggerActiveOrReleasing =>
                {
                    let rel_tick = match voice.release_started_tick {
                        Some(t) => t,
                        None => voice.started_tick,
                    };
                    let cand = (rel_tick, voice.voice_id);
                    best_releasing = match best_releasing {
                        Some(prev) if prev <= cand => Some(prev),
                        _ => Some(cand),
                    };
                }
                _ => {}
            }
        }
        if let Some((_, vid)) = best_active {
            return Some(vid);
        }
        if let Some((_, vid)) = best_releasing {
            return Some(vid);
        }
        None
    }

    fn find_oldest_active_voice_for_pitch(&self, zone_id: u16, note: u8) -> Option<u64> {
        let ids = self.pitch_index.get(&(zone_id, note))?;
        let mut best: Option<(u64, u64)> = None;
        for vid in ids {
            if let Some(voice) = self.voices.get(vid)
                && voice.state == VoiceState::Active
            {
                let cand = (voice.started_tick, voice.voice_id);
                best = match best {
                    Some(prev) if prev <= cand => Some(prev),
                    _ => Some(cand),
                };
            }
        }
        best.map(|(_, vid)| vid)
    }

    fn pick_idle_channel(&self, members: &[u8]) -> Option<u8> {
        let mut best: Option<(u64, u8)> = None;
        for ch in members {
            if let Some(slot) = self.channel_slots.get(ch)
                && slot.state == LeaseState::Idle
            {
                let cand = (slot.last_released_tick, *ch);
                best = match best {
                    Some(prev) if prev <= cand => Some(prev),
                    _ => Some(cand),
                };
            }
        }
        best.map(|(_, ch)| ch)
    }

    fn pick_shared_channel(&self, members: &[u8], max_voices_per_channel: usize) -> Option<u8> {
        if max_voices_per_channel <= 1 {
            return None;
        }
        let mut best: Option<(usize, u64, u8)> = None;
        for ch in members {
            if let Some(slot) = self.channel_slots.get(ch)
                && slot.state != LeaseState::Quarantined
                && slot.active_voice_ids.len() < max_voices_per_channel
            {
                let cand = (slot.active_voice_ids.len(), slot.last_assigned_tick, *ch);
                best = match best {
                    Some(prev) if prev <= cand => Some(prev),
                    _ => Some(cand),
                };
            }
        }
        best.map(|(_, _, ch)| ch)
    }

    fn pick_oldest_releasing_channel(&self, members: &[u8]) -> Option<u8> {
        let mut best: Option<(u64, u8)> = None;
        for ch in members {
            if let Some(slot) = self.channel_slots.get(ch)
                && slot.state == LeaseState::ReleasingTail
            {
                let key_tick = match slot.tail_expires_at_tick {
                    Some(t) => t,
                    None => slot.last_released_tick,
                };
                let cand = (key_tick, *ch);
                best = match best {
                    Some(prev) if prev <= cand => Some(prev),
                    _ => Some(cand),
                };
            }
        }
        best.map(|(_, ch)| ch)
    }

    fn select_steal_victim(
        &self,
        zone_id: u16,
        members: &[u8],
        policy: VoiceStealPolicy,
        current_tick: u64,
    ) -> Option<u64> {
        let member_set: BTreeSet<u8> = members.iter().copied().collect();
        let mut best_key: Option<(u64, u64, u64)> = None;
        let mut best_voice: Option<u64> = None;
        for voice in self.voices.values() {
            if voice.zone_id != zone_id
                || !voice.state.is_live()
                || !member_set.contains(&voice.channel)
            {
                continue;
            }
            if let Some(slot) = self.channel_slots.get(&voice.channel)
                && slot.state == LeaseState::Quarantined
            {
                continue;
            }
            let key = match policy {
                VoiceStealPolicy::OldestActiveFirst => (0, voice.started_tick, voice.voice_id),
                VoiceStealPolicy::QuietVelocityFirst => (
                    u64::from(voice.velocity),
                    voice.started_tick,
                    voice.voice_id,
                ),
                VoiceStealPolicy::OldestReleasingThenQuiet => {
                    if voice.state == VoiceState::ReleasingTail {
                        let rel = match voice.release_started_tick {
                            Some(t) => t,
                            None => voice.started_tick,
                        };
                        (0, rel, voice.voice_id)
                    } else {
                        (
                            1u64.saturating_add(u64::from(voice.velocity)),
                            voice.started_tick,
                            voice.voice_id,
                        )
                    }
                }
                VoiceStealPolicy::WeightedScore {
                    age_weight_bps,
                    velocity_weight_bps,
                    releasing_bonus_bps,
                } => {
                    let age = current_tick.saturating_sub(voice.started_tick).min(100_000);
                    let quietness = u64::from(MAX_MIDI_DATA.saturating_sub(voice.velocity));
                    let rel_bonus = if voice.state == VoiceState::ReleasingTail {
                        u64::from(releasing_bonus_bps)
                    } else {
                        0
                    };
                    let steal_priority = age
                        .saturating_mul(u64::from(age_weight_bps))
                        .saturating_add(
                            quietness
                                .saturating_mul(100)
                                .saturating_mul(u64::from(velocity_weight_bps)),
                        )
                        .saturating_add(rel_bonus.saturating_mul(10_000));
                    (
                        u64::MAX.saturating_sub(steal_priority),
                        voice.started_tick,
                        voice.voice_id,
                    )
                }
                VoiceStealPolicy::RejectWhenFull => continue,
            };
            let is_better = match best_key {
                None => true,
                Some(prev) => key < prev,
            };
            if is_better {
                best_key = Some(key);
                best_voice = Some(voice.voice_id);
            }
        }
        best_voice
    }

    fn allocate_on_clean_channel(
        &mut self,
        config: &MpeZoneConfig,
        channel: u8,
        note: u8,
        velocity: u8,
        tick: u64,
        was_releasing_tail: bool,
    ) -> Result<AllocationOutcome, ArbiterError> {
        let existing_ids: Vec<u64> = match self.channel_slots.get(&channel) {
            Some(slot) => slot.active_voice_ids.iter().copied().collect(),
            None => return Err(ArbiterError::ChannelNotAssigned { channel }),
        };
        for vid in existing_ids {
            if let Some(voice) = self.voices.get_mut(&vid) {
                let zid = voice.zone_id;
                let vnote = voice.note;
                voice.state = VoiceState::Retired;
                voice.tail_expires_at_tick = None;
                self.remove_pitch_index(zid, vnote, vid);
            }
        }

        let voice_id = self.alloc_voice_id();
        let (lease_epoch, reset_plan) = match self.channel_slots.get_mut(&channel) {
            Some(slot) => {
                let plan = ChannelResetPlan::build(
                    channel,
                    config.neutral_timbre_cc74,
                    &slot.expression,
                    was_releasing_tail,
                );
                slot.active_voice_ids.clear();
                slot.expression.reset_to_neutral(config.neutral_timbre_cc74);
                slot.lease_epoch = slot.lease_epoch.saturating_add(1);
                slot.state = LeaseState::Active;
                slot.last_assigned_tick = tick;
                slot.tail_expires_at_tick = None;
                slot.active_voice_ids.insert(voice_id);
                slot.total_leases_granted = slot.total_leases_granted.saturating_add(1);
                slot.total_resets_executed = slot.total_resets_executed.saturating_add(1);
                (slot.lease_epoch, plan)
            }
            None => return Err(ArbiterError::ChannelNotAssigned { channel }),
        };

        self.voices.insert(
            voice_id,
            VoiceRecord {
                voice_id,
                zone_id: config.zone_id,
                channel,
                lease_epoch,
                note,
                velocity,
                started_tick: tick,
                release_started_tick: None,
                tail_expires_at_tick: None,
                state: VoiceState::Active,
            },
        );
        self.insert_pitch_index(config.zone_id, note, voice_id);
        self.metrics.total_channel_resets = self.metrics.total_channel_resets.saturating_add(1);
        self.push_event(ArbiterEvent::LeaseGranted {
            tick,
            zone_id: config.zone_id,
            channel,
            voice_id,
            note,
            velocity,
        });

        if was_releasing_tail {
            self.metrics.total_tail_reclaims_on_alloc =
                self.metrics.total_tail_reclaims_on_alloc.saturating_add(1);
            Ok(AllocationOutcome::ReclaimedTailChannel {
                voice_id,
                channel,
                lease_epoch,
                reset_plan,
            })
        } else {
            self.metrics.total_fresh_allocations =
                self.metrics.total_fresh_allocations.saturating_add(1);
            Ok(AllocationOutcome::FreshChannel {
                voice_id,
                channel,
                lease_epoch,
                reset_plan,
            })
        }
    }

    fn allocate_shared_channel(
        &mut self,
        config: &MpeZoneConfig,
        channel: u8,
        note: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<AllocationOutcome, ArbiterError> {
        let voice_id = self.alloc_voice_id();
        let (lease_epoch, channel_voice_count) = match self.channel_slots.get_mut(&channel) {
            Some(slot) => {
                slot.lease_epoch = slot.lease_epoch.saturating_add(1);
                slot.state = LeaseState::Active;
                slot.last_assigned_tick = tick;
                slot.tail_expires_at_tick = None;
                slot.active_voice_ids.insert(voice_id);
                slot.total_leases_granted = slot.total_leases_granted.saturating_add(1);
                (slot.lease_epoch, slot.active_voice_ids.len())
            }
            None => return Err(ArbiterError::ChannelNotAssigned { channel }),
        };
        self.voices.insert(
            voice_id,
            VoiceRecord {
                voice_id,
                zone_id: config.zone_id,
                channel,
                lease_epoch,
                note,
                velocity,
                started_tick: tick,
                release_started_tick: None,
                tail_expires_at_tick: None,
                state: VoiceState::Active,
            },
        );
        self.insert_pitch_index(config.zone_id, note, voice_id);
        self.metrics.total_shared_allocations =
            self.metrics.total_shared_allocations.saturating_add(1);
        self.push_event(ArbiterEvent::LeaseGranted {
            tick,
            zone_id: config.zone_id,
            channel,
            voice_id,
            note,
            velocity,
        });
        Ok(AllocationOutcome::SharedChannel {
            voice_id,
            channel,
            lease_epoch,
            channel_voice_count,
        })
    }

    fn execute_same_pitch_reuse(
        &mut self,
        config: &MpeZoneConfig,
        previous_voice_id: u64,
        note: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<AllocationOutcome, ArbiterError> {
        let (channel, previous_state) = match self.voices.get_mut(&previous_voice_id) {
            Some(prev) => {
                let prev_state = prev.state;
                let ch = prev.channel;
                prev.state = VoiceState::Retired;
                prev.tail_expires_at_tick = None;
                (ch, prev_state)
            }
            None => {
                return Err(ArbiterError::VoiceNotFound {
                    voice_id: previous_voice_id,
                });
            }
        };
        self.remove_pitch_index(config.zone_id, note, previous_voice_id);

        let voice_id = self.alloc_voice_id();
        let (lease_epoch, reset_plan) = match self.channel_slots.get_mut(&channel) {
            Some(slot) => {
                slot.active_voice_ids.remove(&previous_voice_id);
                let plan = ChannelResetPlan::build(
                    channel,
                    config.neutral_timbre_cc74,
                    &slot.expression,
                    false,
                );
                slot.expression.reset_to_neutral(config.neutral_timbre_cc74);
                slot.lease_epoch = slot.lease_epoch.saturating_add(1);
                slot.state = LeaseState::Active;
                slot.last_assigned_tick = tick;
                slot.tail_expires_at_tick = None;
                slot.active_voice_ids.insert(voice_id);
                slot.total_leases_granted = slot.total_leases_granted.saturating_add(1);
                slot.total_resets_executed = slot.total_resets_executed.saturating_add(1);
                (slot.lease_epoch, plan)
            }
            None => return Err(ArbiterError::ChannelNotAssigned { channel }),
        };

        self.voices.insert(
            voice_id,
            VoiceRecord {
                voice_id,
                zone_id: config.zone_id,
                channel,
                lease_epoch,
                note,
                velocity,
                started_tick: tick,
                release_started_tick: None,
                tail_expires_at_tick: None,
                state: VoiceState::Active,
            },
        );
        self.insert_pitch_index(config.zone_id, note, voice_id);
        self.metrics.total_same_pitch_reuses =
            self.metrics.total_same_pitch_reuses.saturating_add(1);
        self.metrics.total_channel_resets = self.metrics.total_channel_resets.saturating_add(1);
        self.push_event(ArbiterEvent::SamePitchReused {
            tick,
            zone_id: config.zone_id,
            channel,
            previous_voice_id,
            new_voice_id: voice_id,
            note,
        });
        Ok(AllocationOutcome::ReusedSamePitch {
            voice_id,
            previous_voice_id,
            channel,
            lease_epoch,
            previous_state,
            reset_plan,
        })
    }

    fn execute_voice_steal(
        &mut self,
        config: &MpeZoneConfig,
        stolen_voice_id: u64,
        note: u8,
        velocity: u8,
        tick: u64,
        policy: VoiceStealPolicy,
    ) -> Result<AllocationOutcome, ArbiterError> {
        let (channel, stolen_note, stolen_velocity) = match self.voices.get_mut(&stolen_voice_id) {
            Some(victim) => {
                let ch = victim.channel;
                let s_note = victim.note;
                let s_vel = victim.velocity;
                victim.state = VoiceState::Stolen;
                victim.tail_expires_at_tick = None;
                (ch, s_note, s_vel)
            }
            None => {
                return Err(ArbiterError::VoiceNotFound {
                    voice_id: stolen_voice_id,
                });
            }
        };
        self.remove_pitch_index(config.zone_id, stolen_note, stolen_voice_id);

        let voice_id = self.alloc_voice_id();
        let (lease_epoch, reset_plan) = match self.channel_slots.get_mut(&channel) {
            Some(slot) => {
                slot.active_voice_ids.remove(&stolen_voice_id);
                let plan = ChannelResetPlan::build(
                    channel,
                    config.neutral_timbre_cc74,
                    &slot.expression,
                    true,
                );
                slot.expression.reset_to_neutral(config.neutral_timbre_cc74);
                slot.lease_epoch = slot.lease_epoch.saturating_add(1);
                slot.state = LeaseState::Active;
                slot.last_assigned_tick = tick;
                slot.tail_expires_at_tick = None;
                slot.active_voice_ids.insert(voice_id);
                slot.total_leases_granted = slot.total_leases_granted.saturating_add(1);
                slot.total_steals_suffered = slot.total_steals_suffered.saturating_add(1);
                slot.total_resets_executed = slot.total_resets_executed.saturating_add(1);
                (slot.lease_epoch, plan)
            }
            None => return Err(ArbiterError::ChannelNotAssigned { channel }),
        };

        self.voices.insert(
            voice_id,
            VoiceRecord {
                voice_id,
                zone_id: config.zone_id,
                channel,
                lease_epoch,
                note,
                velocity,
                started_tick: tick,
                release_started_tick: None,
                tail_expires_at_tick: None,
                state: VoiceState::Active,
            },
        );
        self.insert_pitch_index(config.zone_id, note, voice_id);
        self.metrics.total_voice_steals = self.metrics.total_voice_steals.saturating_add(1);
        self.metrics.total_channel_resets = self.metrics.total_channel_resets.saturating_add(1);
        self.push_event(ArbiterEvent::VoiceStolen {
            tick,
            zone_id: config.zone_id,
            channel,
            stolen_voice_id,
            new_voice_id: voice_id,
            stolen_note,
            stolen_velocity,
        });
        Ok(AllocationOutcome::StolenVoice {
            voice_id,
            stolen_voice_id,
            stolen_note,
            stolen_velocity,
            channel,
            lease_epoch,
            policy,
            reset_plan,
        })
    }

    fn release_voice_internal(
        &mut self,
        config: &MpeZoneConfig,
        voice_id: u64,
        tick: u64,
        bypass_sustain_pedal: bool,
    ) -> Result<NoteOffOutcome, ArbiterError> {
        let (channel, note) = match self.voices.get(&voice_id) {
            Some(v) => (v.channel, v.note),
            None => return Err(ArbiterError::VoiceNotFound { voice_id }),
        };
        let sustain_held = match self.channel_slots.get(&channel) {
            Some(slot) => slot.expression.sustain_cc64 >= 64,
            None => return Err(ArbiterError::ChannelNotAssigned { channel }),
        };

        if sustain_held && !bypass_sustain_pedal {
            if let Some(voice) = self.voices.get_mut(&voice_id) {
                voice.state = VoiceState::SustainedByPedal;
            }
            self.metrics.total_sustain_holds = self.metrics.total_sustain_holds.saturating_add(1);
            return Ok(NoteOffOutcome::HeldBySustainPedal {
                voice_id,
                channel,
                note,
            });
        }

        if config.release_tail_ticks == 0 {
            if let Some(voice) = self.voices.get_mut(&voice_id) {
                voice.state = VoiceState::Retired;
                voice.release_started_tick = Some(tick);
                voice.tail_expires_at_tick = None;
            }
            self.remove_pitch_index(config.zone_id, note, voice_id);
            let plan = match self.channel_slots.get_mut(&channel) {
                Some(slot) => {
                    slot.active_voice_ids.remove(&voice_id);
                    if slot.active_voice_ids.is_empty() && slot.state != LeaseState::Quarantined {
                        let plan = ChannelResetPlan::build(
                            channel,
                            config.neutral_timbre_cc74,
                            &slot.expression,
                            false,
                        );
                        slot.expression.reset_to_neutral(config.neutral_timbre_cc74);
                        slot.state = LeaseState::Idle;
                        slot.tail_expires_at_tick = None;
                        slot.last_released_tick = tick;
                        slot.total_reclaims_completed =
                            slot.total_reclaims_completed.saturating_add(1);
                        slot.total_resets_executed = slot.total_resets_executed.saturating_add(1);
                        plan
                    } else {
                        ChannelResetPlan {
                            channel,
                            hard_cut_sound: false,
                            commands: Vec::new(),
                        }
                    }
                }
                None => return Err(ArbiterError::ChannelNotAssigned { channel }),
            };
            self.metrics.total_channel_resets = self.metrics.total_channel_resets.saturating_add(1);
            return Ok(NoteOffOutcome::ImmediatelyReclaimed {
                voice_id,
                channel,
                note,
                reset_plan: plan,
            });
        }

        let expires_at = tick.saturating_add(config.release_tail_ticks);
        if let Some(voice) = self.voices.get_mut(&voice_id) {
            voice.state = VoiceState::ReleasingTail;
            voice.release_started_tick = Some(tick);
            voice.tail_expires_at_tick = Some(expires_at);
        }
        if let Some(slot) = self.channel_slots.get_mut(&channel) {
            slot.last_released_tick = tick;
            let all_releasing = slot
                .active_voice_ids
                .iter()
                .all(|id| match self.voices.get(id) {
                    Some(v) => v.state == VoiceState::ReleasingTail,
                    None => true,
                });
            if all_releasing && slot.state != LeaseState::Quarantined {
                slot.state = LeaseState::ReleasingTail;
                slot.tail_expires_at_tick = Some(expires_at);
            }
        }
        self.push_event(ArbiterEvent::ReleaseTailStarted {
            tick,
            zone_id: config.zone_id,
            channel,
            voice_id,
            expires_at_tick: expires_at,
        });
        Ok(NoteOffOutcome::EnteredReleaseTail {
            voice_id,
            channel,
            note,
            tail_expires_at_tick: expires_at,
        })
    }
}

#[cfg(test)]
mod tests;
