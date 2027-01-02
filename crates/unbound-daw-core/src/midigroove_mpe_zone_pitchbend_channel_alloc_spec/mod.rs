use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_MIDI_CHANNEL: u8 = 1;
const MAX_MIDI_CHANNEL: u8 = 16;
const LOWER_MASTER_CHANNEL: u8 = 1;
const UPPER_MASTER_CHANNEL: u8 = 16;
const MAX_SINGLE_ZONE_MEMBERS: u8 = 15;
const MAX_DUAL_ZONE_SHARED_MEMBERS: u8 = 14;
const MAX_MIDI_DATA_BYTE: u8 = 127;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_MAX: u16 = 16383;
const DEFAULT_MASTER_BEND_SEMITONES: u8 = 2;
const DEFAULT_MEMBER_BEND_SEMITONES: u8 = 48;
const ALT_MEMBER_BEND_SEMITONES: u8 = 24;
const MAX_BEND_SEMITONES: u8 = 96;
const MAX_BEND_CENTS: u8 = 99;
const DEFAULT_TIMBRE_CC74: u8 = 64;
const SUSTAIN_PEDAL_THRESHOLD: u8 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn new(one_based: u8) -> Result<Self, MpeSpecError> {
        if !(MIN_MIDI_CHANNEL..=MAX_MIDI_CHANNEL).contains(&one_based) {
            return Err(MpeSpecError::InvalidMidiChannel { channel: one_based });
        }
        Ok(Self(one_based))
    }

    pub fn from_zero_based(zero_based: u8) -> Result<Self, MpeSpecError> {
        if zero_based >= MAX_MIDI_CHANNEL {
            return Err(MpeSpecError::InvalidMidiChannel {
                channel: zero_based.saturating_add(1),
            });
        }
        Ok(Self(zero_based + 1))
    }

    pub fn one_based(self) -> u8 {
        self.0
    }

    pub fn zero_based(self) -> u8 {
        self.0 - 1
    }
}

impl fmt::Display for MidiChannel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "通道 {}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

impl MpeZoneKind {
    pub fn master_channel(self) -> MidiChannel {
        match self {
            Self::Lower => MidiChannel(LOWER_MASTER_CHANNEL),
            Self::Upper => MidiChannel(UPPER_MASTER_CHANNEL),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lower => "下分区",
            Self::Upper => "上分区",
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Lower => Self::Upper,
            Self::Upper => Self::Lower,
        }
    }
}

impl fmt::Display for MpeZoneKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeRpnConfigMessage {
    pub master_channel: MidiChannel,
    pub member_channel_count: u8,
}

impl MpeRpnConfigMessage {
    pub fn new(
        master_channel: MidiChannel,
        member_channel_count: u8,
    ) -> Result<Self, MpeSpecError> {
        let ch = master_channel.one_based();
        if ch != LOWER_MASTER_CHANNEL && ch != UPPER_MASTER_CHANNEL {
            return Err(MpeSpecError::InvalidMasterChannel { channel: ch });
        }
        if member_channel_count > MAX_SINGLE_ZONE_MEMBERS {
            return Err(MpeSpecError::InvalidMemberChannelCount {
                count: member_channel_count,
                max_allowed: MAX_SINGLE_ZONE_MEMBERS,
            });
        }
        Ok(Self {
            master_channel,
            member_channel_count,
        })
    }

    pub fn for_zone(zone: MpeZoneKind, member_channel_count: u8) -> Result<Self, MpeSpecError> {
        Self::new(zone.master_channel(), member_channel_count)
    }

    pub fn from_rpn_bytes(
        master_channel: MidiChannel,
        rpn_msb: u8,
        rpn_lsb: u8,
        data_entry_msb: u8,
    ) -> Result<Self, MpeSpecError> {
        if rpn_msb != 0 || rpn_lsb != 6 {
            return Err(MpeSpecError::UnsupportedRpnParameter {
                msb: rpn_msb,
                lsb: rpn_lsb,
            });
        }
        Self::new(master_channel, data_entry_msb)
    }

    pub fn zone_kind(self) -> MpeZoneKind {
        if self.master_channel.one_based() == LOWER_MASTER_CHANNEL {
            MpeZoneKind::Lower
        } else {
            MpeZoneKind::Upper
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchBendRange {
    semitones: u8,
    cents: u8,
}

impl PitchBendRange {
    pub fn new(semitones: u8, cents: u8) -> Result<Self, MpeSpecError> {
        if semitones > MAX_BEND_SEMITONES || cents > MAX_BEND_CENTS {
            return Err(MpeSpecError::InvalidPitchBendRange { semitones, cents });
        }
        Ok(Self { semitones, cents })
    }

    pub fn semitones_only(semitones: u8) -> Result<Self, MpeSpecError> {
        Self::new(semitones, 0)
    }

    pub fn default_master() -> Self {
        Self {
            semitones: DEFAULT_MASTER_BEND_SEMITONES,
            cents: 0,
        }
    }

    pub fn default_member_48() -> Self {
        Self {
            semitones: DEFAULT_MEMBER_BEND_SEMITONES,
            cents: 0,
        }
    }

    pub fn member_24() -> Self {
        Self {
            semitones: ALT_MEMBER_BEND_SEMITONES,
            cents: 0,
        }
    }

    pub fn semitones(self) -> u8 {
        self.semitones
    }

    pub fn cents(self) -> u8 {
        self.cents
    }

    pub fn total_semitones(self) -> f64 {
        f64::from(self.semitones) + f64::from(self.cents) / 100.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SamePitchRetriggerPolicy {
    ReuseExistingChannel,
    AllocateFreshChannel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStealPolicy {
    OldestNote,
    LowestVelocity,
    LowestPitch,
    HighestPitch,
    RejectWhenFull,
}

impl VoiceStealPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::OldestNote => "最老音符优先窃取",
            Self::LowestVelocity => "最低力度优先窃取",
            Self::LowestPitch => "最低音高优先窃取",
            Self::HighestPitch => "最高音高优先窃取",
            Self::RejectWhenFull => "满通道拒绝分配",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelOccupancyState {
    Idle,
    Active,
    Sustained,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocationReason {
    NeverUsedIdle,
    LruReleasedIdle,
    SamePitchRetrigger,
    StolenSustainedVoice,
    StolenActiveVoice,
}

impl AllocationReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NeverUsedIdle => "全新空闲通道轮转分配",
            Self::LruReleasedIdle => "最久已抬起空闲通道复用",
            Self::SamePitchRetrigger => "同音高重触发复用原通道",
            Self::StolenSustainedVoice => "满通道窃取延音保持声部",
            Self::StolenActiveVoice => "满通道窃取活跃声部",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeSpecError {
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidMasterChannel {
        channel: u8,
    },
    InvalidMemberChannelCount {
        count: u8,
        max_allowed: u8,
    },
    UnsupportedRpnParameter {
        msb: u8,
        lsb: u8,
    },
    ZoneChannelOverlap {
        lower_members: u8,
        upper_members: u8,
        conflicting_channels: Vec<u8>,
    },
    ZoneDisabled {
        zone: MpeZoneKind,
    },
    InvalidMidiDataByte {
        field_zh: &'static str,
        value: u8,
    },
    InvalidPitchBendValue {
        raw: u16,
    },
    InvalidPitchBendRange {
        semitones: u8,
        cents: u8,
    },
    ChannelNotAssignedToMember {
        channel: MidiChannel,
    },
    ChannelZoneMismatch {
        channel: MidiChannel,
        expected: MpeZoneKind,
        actual: MpeZoneKind,
    },
    NoAvailableMemberChannel {
        zone: MpeZoneKind,
        active_voices: usize,
        sustained_voices: usize,
    },
    ActiveNoteNotFound {
        zone: MpeZoneKind,
        note: u8,
    },
}

impl fmt::Display for MpeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiChannel { channel } => {
                write!(f, "无效的 MIDI 通道号 {}，有效范围为 1 至 16", channel)
            }
            Self::InvalidMasterChannel { channel } => {
                write!(
                    f,
                    "无效的 MPE 分区主通道 {}，仅允许通道 1（下分区）或通道 16（上分区）",
                    channel
                )
            }
            Self::InvalidMemberChannelCount { count, max_allowed } => {
                write!(
                    f,
                    "无效的 MPE 成员通道数量 {}，允许范围为 0 至 {}",
                    count, max_allowed
                )
            }
            Self::UnsupportedRpnParameter { msb, lsb } => {
                write!(
                    f,
                    "不支持的 RPN 参数 ({:02X} {:02X})，MPE 分区配置仅接受 RPN 00 06",
                    msb, lsb
                )
            }
            Self::ZoneChannelOverlap {
                lower_members,
                upper_members,
                conflicting_channels,
            } => {
                write!(
                    f,
                    "MPE 上下分区通道冲突：下分区请求 {} 个成员通道、上分区请求 {} 个成员通道，重叠通道为 {:?}",
                    lower_members, upper_members, conflicting_channels
                )
            }
            Self::ZoneDisabled { zone } => {
                write!(f, "MPE {} 当前未启用，无法执行分配或控制操作", zone)
            }
            Self::InvalidMidiDataByte { field_zh, value } => {
                write!(
                    f,
                    "{}数值 {} 超出 7 位 MIDI 合法范围 0 至 127",
                    field_zh, value
                )
            }
            Self::InvalidPitchBendValue { raw } => {
                write!(
                    f,
                    "14 位弯音原始值 {} 超出合法范围 0 至 {}",
                    raw, PITCH_BEND_MAX
                )
            }
            Self::InvalidPitchBendRange { semitones, cents } => {
                write!(
                    f,
                    "弯音范围配置无效（{} 半音 {} 音分），合法上限为 {} 半音与 {} 音分",
                    semitones, cents, MAX_BEND_SEMITONES, MAX_BEND_CENTS
                )
            }
            Self::ChannelNotAssignedToMember { channel } => {
                write!(f, "{} 未分配为任何已启用分区的 MPE 成员通道", channel)
            }
            Self::ChannelZoneMismatch {
                channel,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "{} 实际归属 {}，与请求的 {} 不一致",
                    channel, actual, expected
                )
            }
            Self::NoAvailableMemberChannel {
                zone,
                active_voices,
                sustained_voices,
            } => {
                write!(
                    f,
                    "MPE {} 已无可用成员通道（活跃声部 {} 个，延音保持 {} 个）且当前策略禁止窃取",
                    zone, active_voices, sustained_voices
                )
            }
            Self::ActiveNoteNotFound { zone, note } => {
                write!(
                    f,
                    "在 MPE {} 中未找到处于激活或延音状态的音符 {}",
                    zone, note
                )
            }
        }
    }
}

impl Error for MpeSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneLayoutSnapshot {
    pub lower_member_count: u8,
    pub upper_member_count: u8,
    pub lower_members: Vec<MidiChannel>,
    pub upper_members: Vec<MidiChannel>,
}

impl ZoneLayoutSnapshot {
    pub fn from_counts(
        lower_member_count: u8,
        upper_member_count: u8,
    ) -> Result<Self, MpeSpecError> {
        if lower_member_count > MAX_SINGLE_ZONE_MEMBERS {
            return Err(MpeSpecError::InvalidMemberChannelCount {
                count: lower_member_count,
                max_allowed: MAX_SINGLE_ZONE_MEMBERS,
            });
        }
        if upper_member_count > MAX_SINGLE_ZONE_MEMBERS {
            return Err(MpeSpecError::InvalidMemberChannelCount {
                count: upper_member_count,
                max_allowed: MAX_SINGLE_ZONE_MEMBERS,
            });
        }
        let lower_set = occupied_channels_for_zone(MpeZoneKind::Lower, lower_member_count);
        let upper_set = occupied_channels_for_zone(MpeZoneKind::Upper, upper_member_count);
        let conflicting: Vec<u8> = lower_set.intersection(&upper_set).copied().collect();
        if !conflicting.is_empty() {
            return Err(MpeSpecError::ZoneChannelOverlap {
                lower_members: lower_member_count,
                upper_members: upper_member_count,
                conflicting_channels: conflicting,
            });
        }
        Ok(Self {
            lower_member_count,
            upper_member_count,
            lower_members: member_channels_for_zone(MpeZoneKind::Lower, lower_member_count),
            upper_members: member_channels_for_zone(MpeZoneKind::Upper, upper_member_count),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneConfigOutcome {
    pub updated_zone: MpeZoneKind,
    pub layout: ZoneLayoutSnapshot,
    pub trimmed_opposite_zone: Option<(MpeZoneKind, u8, u8)>,
    pub released_channels: Vec<MidiChannel>,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveNoteVoice {
    pub note: u8,
    pub velocity: u8,
    pub note_on_seq: u64,
    pub note_on_tick: u64,
    pub sustained: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberExpressionState {
    pub pitch_bend_raw: u16,
    pub pitch_bend_range: PitchBendRange,
    pub timbre_cc74: u8,
    pub channel_pressure: u8,
}

impl MemberExpressionState {
    pub fn with_range(pitch_bend_range: PitchBendRange) -> Self {
        Self {
            pitch_bend_raw: PITCH_BEND_CENTER,
            pitch_bend_range,
            timbre_cc74: DEFAULT_TIMBRE_CC74,
            channel_pressure: 0,
        }
    }

    pub fn reset_for_new_note(&mut self) {
        self.pitch_bend_raw = PITCH_BEND_CENTER;
        self.timbre_cc74 = DEFAULT_TIMBRE_CC74;
        self.channel_pressure = 0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MasterExpressionState {
    pub pitch_bend_raw: u16,
    pub pitch_bend_range: PitchBendRange,
    pub timbre_cc74: u8,
    pub channel_pressure: u8,
    pub sustain_pedal_down: bool,
}

impl MasterExpressionState {
    pub fn default_state() -> Self {
        Self {
            pitch_bend_raw: PITCH_BEND_CENTER,
            pitch_bend_range: PitchBendRange::default_master(),
            timbre_cc74: DEFAULT_TIMBRE_CC74,
            channel_pressure: 0,
            sustain_pedal_down: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberChannelSlot {
    pub channel: MidiChannel,
    pub zone: MpeZoneKind,
    pub active_note: Option<ActiveNoteVoice>,
    pub last_released_seq: Option<u64>,
    pub last_allocated_seq: u64,
    pub expression: MemberExpressionState,
}

impl MemberChannelSlot {
    fn new(channel: MidiChannel, zone: MpeZoneKind, bend_range: PitchBendRange) -> Self {
        Self {
            channel,
            zone,
            active_note: None,
            last_released_seq: None,
            last_allocated_seq: 0,
            expression: MemberExpressionState::with_range(bend_range),
        }
    }

    pub fn occupancy_state(&self) -> ChannelOccupancyState {
        match self.active_note {
            None => ChannelOccupancyState::Idle,
            Some(voice) if voice.sustained => ChannelOccupancyState::Sustained,
            Some(_) => ChannelOccupancyState::Active,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StealRecord {
    pub channel: MidiChannel,
    pub stolen_note: u8,
    pub stolen_velocity: u8,
    pub stolen_seq: u64,
    pub was_sustained: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocationDecision {
    pub zone: MpeZoneKind,
    pub channel: MidiChannel,
    pub note: u8,
    pub velocity: u8,
    pub seq: u64,
    pub reason: AllocationReason,
    pub stolen: Option<StealRecord>,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteReleaseOutcome {
    pub zone: MpeZoneKind,
    pub channel: MidiChannel,
    pub note: u8,
    pub held_by_sustain: bool,
    pub released_seq: Option<u64>,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveExpressionSnapshot {
    pub zone: MpeZoneKind,
    pub channel: MidiChannel,
    pub active_note: Option<u8>,
    pub master_bend_raw: u16,
    pub member_bend_raw: u16,
    pub master_bend_semitones: f64,
    pub member_bend_semitones: f64,
    pub combined_bend_semitones: f64,
    pub effective_pitch_semitones: Option<f64>,
    pub member_timbre_cc74: u8,
    pub member_timbre_normalized: f64,
    pub master_timbre_cc74: u8,
    pub member_channel_pressure: u8,
    pub member_pressure_normalized: f64,
    pub master_channel_pressure: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneAllocationDiagnostics {
    pub zone: MpeZoneKind,
    pub enabled: bool,
    pub member_channel_count: u8,
    pub idle_channels: usize,
    pub active_voices: usize,
    pub sustained_voices: usize,
    pub total_allocations: u64,
    pub total_retriggers: u64,
    pub total_steals: u64,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
struct ZoneRuntimeState {
    member_count: u8,
    default_member_bend_range: PitchBendRange,
    master_expression: MasterExpressionState,
    retrigger_policy: SamePitchRetriggerPolicy,
    steal_policy: VoiceStealPolicy,
    round_robin_cursor: usize,
    total_allocations: u64,
    total_retriggers: u64,
    total_steals: u64,
}

impl ZoneRuntimeState {
    fn new(member_count: u8, default_member_bend_range: PitchBendRange) -> Self {
        Self {
            member_count,
            default_member_bend_range,
            master_expression: MasterExpressionState::default_state(),
            retrigger_policy: SamePitchRetriggerPolicy::ReuseExistingChannel,
            steal_policy: VoiceStealPolicy::OldestNote,
            round_robin_cursor: 0,
            total_allocations: 0,
            total_retriggers: 0,
            total_steals: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MpeZonePitchBendAllocator {
    zones: BTreeMap<MpeZoneKind, ZoneRuntimeState>,
    member_slots: BTreeMap<MidiChannel, MemberChannelSlot>,
    next_seq: u64,
}

impl Default for MpeZonePitchBendAllocator {
    fn default() -> Self {
        Self::new()
    }
}

impl MpeZonePitchBendAllocator {
    pub fn new() -> Self {
        let mut zones = BTreeMap::new();
        zones.insert(
            MpeZoneKind::Lower,
            ZoneRuntimeState::new(0, PitchBendRange::default_member_48()),
        );
        zones.insert(
            MpeZoneKind::Upper,
            ZoneRuntimeState::new(0, PitchBendRange::default_member_48()),
        );
        Self {
            zones,
            member_slots: BTreeMap::new(),
            next_seq: 1,
        }
    }

    pub fn with_zones(lower_members: u8, upper_members: u8) -> Result<Self, MpeSpecError> {
        let layout = ZoneLayoutSnapshot::from_counts(lower_members, upper_members)?;
        let mut allocator = Self::new();
        allocator.rebuild_slots(&layout);
        Ok(allocator)
    }

    pub fn layout(&self) -> ZoneLayoutSnapshot {
        let lower_member_count = self.zone_member_count(MpeZoneKind::Lower);
        let upper_member_count = self.zone_member_count(MpeZoneKind::Upper);
        ZoneLayoutSnapshot {
            lower_member_count,
            upper_member_count,
            lower_members: member_channels_for_zone(MpeZoneKind::Lower, lower_member_count),
            upper_members: member_channels_for_zone(MpeZoneKind::Upper, upper_member_count),
        }
    }

    pub fn zone_member_count(&self, zone: MpeZoneKind) -> u8 {
        self.zones.get(&zone).map(|z| z.member_count).unwrap_or(0)
    }

    pub fn set_retrigger_policy(&mut self, zone: MpeZoneKind, policy: SamePitchRetriggerPolicy) {
        if let Some(state) = self.zones.get_mut(&zone) {
            state.retrigger_policy = policy;
        }
    }

    pub fn set_steal_policy(&mut self, zone: MpeZoneKind, policy: VoiceStealPolicy) {
        if let Some(state) = self.zones.get_mut(&zone) {
            state.steal_policy = policy;
        }
    }

    pub fn apply_rpn_mcm_strict(
        &mut self,
        msg: MpeRpnConfigMessage,
    ) -> Result<ZoneConfigOutcome, MpeSpecError> {
        let target_zone = msg.zone_kind();
        let other_zone = target_zone.opposite();
        let other_count = self.zone_member_count(other_zone);
        let (lower_count, upper_count) = match target_zone {
            MpeZoneKind::Lower => (msg.member_channel_count, other_count),
            MpeZoneKind::Upper => (other_count, msg.member_channel_count),
        };
        let layout = ZoneLayoutSnapshot::from_counts(lower_count, upper_count)?;
        let released_channels = self.rebuild_slots(&layout);
        let diagnostic_zh = format!(
            "已严格应用 RPN 00 06 配置：{}设为 {} 个成员通道，{}保持 {} 个成员通道",
            target_zone.label_zh(),
            msg.member_channel_count,
            other_zone.label_zh(),
            other_count
        );
        Ok(ZoneConfigOutcome {
            updated_zone: target_zone,
            layout,
            trimmed_opposite_zone: None,
            released_channels,
            diagnostic_zh,
        })
    }

    pub fn apply_rpn_mcm_auto_resolve(
        &mut self,
        msg: MpeRpnConfigMessage,
    ) -> Result<ZoneConfigOutcome, MpeSpecError> {
        let target_zone = msg.zone_kind();
        let other_zone = target_zone.opposite();
        let prev_other = self.zone_member_count(other_zone);
        let requested = msg.member_channel_count;

        let resolved_other = if requested == 0 {
            prev_other
        } else if requested == MAX_SINGLE_ZONE_MEMBERS {
            0
        } else if prev_other == 0 {
            0
        } else {
            let max_other = MAX_DUAL_ZONE_SHARED_MEMBERS.saturating_sub(requested);
            prev_other.min(max_other)
        };

        let (lower_count, upper_count) = match target_zone {
            MpeZoneKind::Lower => (requested, resolved_other),
            MpeZoneKind::Upper => (resolved_other, requested),
        };

        let layout = ZoneLayoutSnapshot::from_counts(lower_count, upper_count)?;
        let released_channels = self.rebuild_slots(&layout);
        let trimmed_opposite_zone = if resolved_other != prev_other {
            Some((other_zone, prev_other, resolved_other))
        } else {
            None
        };

        let diagnostic_zh = match trimmed_opposite_zone {
            Some((opp, old_c, new_c)) => format!(
                "已按后发优先规则应用 RPN 00 06：{}设为 {} 个成员通道，自动将{}由 {} 个缩减为 {} 个以消除重叠",
                target_zone.label_zh(),
                requested,
                opp.label_zh(),
                old_c,
                new_c
            ),
            None => format!(
                "已应用 RPN 00 06 配置：{}设为 {} 个成员通道，{}保持 {} 个成员通道无冲突",
                target_zone.label_zh(),
                requested,
                other_zone.label_zh(),
                resolved_other
            ),
        };

        Ok(ZoneConfigOutcome {
            updated_zone: target_zone,
            layout,
            trimmed_opposite_zone,
            released_channels,
            diagnostic_zh,
        })
    }

    pub fn set_master_pitch_bend_range(
        &mut self,
        zone: MpeZoneKind,
        range: PitchBendRange,
    ) -> Result<(), MpeSpecError> {
        self.ensure_zone_enabled(zone)?;
        if let Some(state) = self.zones.get_mut(&zone) {
            state.master_expression.pitch_bend_range = range;
        }
        Ok(())
    }

    pub fn set_zone_member_pitch_bend_range(
        &mut self,
        zone: MpeZoneKind,
        range: PitchBendRange,
    ) -> Result<(), MpeSpecError> {
        self.ensure_zone_enabled(zone)?;
        if let Some(state) = self.zones.get_mut(&zone) {
            state.default_member_bend_range = range;
        }
        for slot in self.member_slots.values_mut() {
            if slot.zone == zone {
                slot.expression.pitch_bend_range = range;
            }
        }
        Ok(())
    }

    pub fn set_single_member_pitch_bend_range(
        &mut self,
        channel: MidiChannel,
        range: PitchBendRange,
    ) -> Result<(), MpeSpecError> {
        let slot = self
            .member_slots
            .get_mut(&channel)
            .ok_or(MpeSpecError::ChannelNotAssignedToMember { channel })?;
        slot.expression.pitch_bend_range = range;
        Ok(())
    }

    pub fn set_master_pitch_bend(
        &mut self,
        zone: MpeZoneKind,
        raw_14bit: u16,
    ) -> Result<(), MpeSpecError> {
        self.ensure_zone_enabled(zone)?;
        validate_pitch_bend_raw(raw_14bit)?;
        if let Some(state) = self.zones.get_mut(&zone) {
            state.master_expression.pitch_bend_raw = raw_14bit;
        }
        Ok(())
    }

    pub fn set_member_pitch_bend(
        &mut self,
        channel: MidiChannel,
        raw_14bit: u16,
    ) -> Result<(), MpeSpecError> {
        validate_pitch_bend_raw(raw_14bit)?;
        let slot = self
            .member_slots
            .get_mut(&channel)
            .ok_or(MpeSpecError::ChannelNotAssignedToMember { channel })?;
        slot.expression.pitch_bend_raw = raw_14bit;
        Ok(())
    }

    pub fn set_master_timbre_cc74(
        &mut self,
        zone: MpeZoneKind,
        value: u8,
    ) -> Result<(), MpeSpecError> {
        self.ensure_zone_enabled(zone)?;
        validate_data_byte("主通道滑音 CC74", value)?;
        if let Some(state) = self.zones.get_mut(&zone) {
            state.master_expression.timbre_cc74 = value;
        }
        Ok(())
    }

    pub fn set_member_timbre_cc74(
        &mut self,
        channel: MidiChannel,
        value: u8,
    ) -> Result<(), MpeSpecError> {
        validate_data_byte("成员通道滑音 CC74", value)?;
        let slot = self
            .member_slots
            .get_mut(&channel)
            .ok_or(MpeSpecError::ChannelNotAssignedToMember { channel })?;
        slot.expression.timbre_cc74 = value;
        Ok(())
    }

    pub fn set_master_channel_pressure(
        &mut self,
        zone: MpeZoneKind,
        value: u8,
    ) -> Result<(), MpeSpecError> {
        self.ensure_zone_enabled(zone)?;
        validate_data_byte("主通道触后压力", value)?;
        if let Some(state) = self.zones.get_mut(&zone) {
            state.master_expression.channel_pressure = value;
        }
        Ok(())
    }

    pub fn set_member_channel_pressure(
        &mut self,
        channel: MidiChannel,
        value: u8,
    ) -> Result<(), MpeSpecError> {
        validate_data_byte("成员通道触后压力", value)?;
        let slot = self
            .member_slots
            .get_mut(&channel)
            .ok_or(MpeSpecError::ChannelNotAssignedToMember { channel })?;
        slot.expression.channel_pressure = value;
        Ok(())
    }

    pub fn set_master_sustain_pedal(
        &mut self,
        zone: MpeZoneKind,
        value: u8,
    ) -> Result<Vec<NoteReleaseOutcome>, MpeSpecError> {
        self.ensure_zone_enabled(zone)?;
        validate_data_byte("主通道延音踏板 CC64", value)?;
        let is_down = value >= SUSTAIN_PEDAL_THRESHOLD;
        let was_down = self
            .zones
            .get(&zone)
            .map(|z| z.master_expression.sustain_pedal_down)
            .unwrap_or(false);
        if let Some(state) = self.zones.get_mut(&zone) {
            state.master_expression.sustain_pedal_down = is_down;
        }

        let mut released = Vec::new();
        if was_down && !is_down {
            let channels: Vec<MidiChannel> = self
                .member_slots
                .values()
                .filter(|slot| {
                    slot.zone == zone && matches!(slot.active_note, Some(voice) if voice.sustained)
                })
                .map(|slot| slot.channel)
                .collect();

            for channel in channels {
                let release_seq = self.take_seq();
                if let Some(slot) = self.member_slots.get_mut(&channel)
                    && let Some(voice) = slot.active_note.take()
                {
                    slot.last_released_seq = Some(release_seq);
                    released.push(NoteReleaseOutcome {
                        zone,
                        channel,
                        note: voice.note,
                        held_by_sustain: false,
                        released_seq: Some(release_seq),
                        diagnostic_zh: format!(
                            "延音踏板抬起，释放 {} 上保持的音符 {}",
                            channel, voice.note
                        ),
                    });
                }
            }
        }
        Ok(released)
    }

    pub fn note_on(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<AllocationDecision, MpeSpecError> {
        self.ensure_zone_enabled(zone)?;
        validate_data_byte("音符编号", note)?;
        validate_data_byte("按键力度", velocity)?;

        if velocity == 0 {
            let _ = self.note_off(zone, None, note)?;
            return Err(MpeSpecError::InvalidMidiDataByte {
                field_zh: "触发音符力度（0 视为抬起）",
                value: 0,
            });
        }

        let retrigger_policy = self
            .zones
            .get(&zone)
            .map(|z| z.retrigger_policy)
            .unwrap_or(SamePitchRetriggerPolicy::ReuseExistingChannel);
        let steal_policy = self
            .zones
            .get(&zone)
            .map(|z| z.steal_policy)
            .unwrap_or(VoiceStealPolicy::OldestNote);

        let zone_channels = self.ordered_zone_channels(zone);

        if retrigger_policy == SamePitchRetriggerPolicy::ReuseExistingChannel
            && let Some(existing_ch) = self.find_channel_for_note(zone, note)
        {
            let seq = self.take_seq();
            if let Some(slot) = self.member_slots.get_mut(&existing_ch) {
                slot.active_note = Some(ActiveNoteVoice {
                    note,
                    velocity,
                    note_on_seq: seq,
                    note_on_tick: tick,
                    sustained: false,
                });
                slot.last_allocated_seq = seq;
                slot.expression.reset_for_new_note();
            }
            if let Some(state) = self.zones.get_mut(&zone) {
                state.total_allocations += 1;
                state.total_retriggers += 1;
            }
            return Ok(AllocationDecision {
                zone,
                channel: existing_ch,
                note,
                velocity,
                seq,
                reason: AllocationReason::SamePitchRetrigger,
                stolen: None,
                diagnostic_zh: format!(
                    "{}音符 {} 同音高重触发，复用 {}",
                    zone.label_zh(),
                    note,
                    existing_ch
                ),
            });
        }

        if let Some((idle_channel, reason, next_cursor)) =
            self.select_idle_channel(zone, &zone_channels)
        {
            let seq = self.take_seq();
            if let Some(slot) = self.member_slots.get_mut(&idle_channel) {
                slot.active_note = Some(ActiveNoteVoice {
                    note,
                    velocity,
                    note_on_seq: seq,
                    note_on_tick: tick,
                    sustained: false,
                });
                slot.last_allocated_seq = seq;
                slot.expression.reset_for_new_note();
            }
            if let Some(state) = self.zones.get_mut(&zone) {
                state.round_robin_cursor = next_cursor;
                state.total_allocations += 1;
            }
            return Ok(AllocationDecision {
                zone,
                channel: idle_channel,
                note,
                velocity,
                seq,
                reason,
                stolen: None,
                diagnostic_zh: format!(
                    "{}为音符 {} 分配 {}（{}）",
                    zone.label_zh(),
                    note,
                    idle_channel,
                    reason.label_zh()
                ),
            });
        }

        if steal_policy == VoiceStealPolicy::RejectWhenFull {
            let (active_voices, sustained_voices) = self.count_zone_occupancy(zone);
            return Err(MpeSpecError::NoAvailableMemberChannel {
                zone,
                active_voices,
                sustained_voices,
            });
        }

        let (victim_channel, victim_voice) = self
            .select_steal_victim(zone, steal_policy)
            .ok_or_else(|| {
                let (active_voices, sustained_voices) = self.count_zone_occupancy(zone);
                MpeSpecError::NoAvailableMemberChannel {
                    zone,
                    active_voices,
                    sustained_voices,
                }
            })?;

        let reason = if victim_voice.sustained {
            AllocationReason::StolenSustainedVoice
        } else {
            AllocationReason::StolenActiveVoice
        };
        let steal_record = StealRecord {
            channel: victim_channel,
            stolen_note: victim_voice.note,
            stolen_velocity: victim_voice.velocity,
            stolen_seq: victim_voice.note_on_seq,
            was_sustained: victim_voice.sustained,
        };

        let seq = self.take_seq();
        if let Some(slot) = self.member_slots.get_mut(&victim_channel) {
            slot.active_note = Some(ActiveNoteVoice {
                note,
                velocity,
                note_on_seq: seq,
                note_on_tick: tick,
                sustained: false,
            });
            slot.last_allocated_seq = seq;
            slot.expression.reset_for_new_note();
        }
        if let Some(state) = self.zones.get_mut(&zone) {
            state.total_allocations += 1;
            state.total_steals += 1;
        }

        Ok(AllocationDecision {
            zone,
            channel: victim_channel,
            note,
            velocity,
            seq,
            reason,
            stolen: Some(steal_record),
            diagnostic_zh: format!(
                "{}成员通道已满，按「{}」窃取 {}（原音符 {}）并分配给音符 {}",
                zone.label_zh(),
                steal_policy.label_zh(),
                victim_channel,
                victim_voice.note,
                note
            ),
        })
    }

    pub fn note_off(
        &mut self,
        zone: MpeZoneKind,
        preferred_channel: Option<MidiChannel>,
        note: u8,
    ) -> Result<NoteReleaseOutcome, MpeSpecError> {
        self.ensure_zone_enabled(zone)?;
        validate_data_byte("音符编号", note)?;

        let target_channel = match preferred_channel {
            Some(ch) => {
                let slot = self
                    .member_slots
                    .get(&ch)
                    .ok_or(MpeSpecError::ChannelNotAssignedToMember { channel: ch })?;
                if slot.zone != zone {
                    return Err(MpeSpecError::ChannelZoneMismatch {
                        channel: ch,
                        expected: zone,
                        actual: slot.zone,
                    });
                }
                match slot.active_note {
                    Some(voice) if voice.note == note => ch,
                    _ => return Err(MpeSpecError::ActiveNoteNotFound { zone, note }),
                }
            }
            None => self
                .find_oldest_channel_for_note(zone, note)
                .ok_or(MpeSpecError::ActiveNoteNotFound { zone, note })?,
        };

        let sustain_down = self
            .zones
            .get(&zone)
            .map(|z| z.master_expression.sustain_pedal_down)
            .unwrap_or(false);

        if sustain_down {
            if let Some(slot) = self.member_slots.get_mut(&target_channel)
                && let Some(voice) = slot.active_note.as_mut()
            {
                voice.sustained = true;
            }
            return Ok(NoteReleaseOutcome {
                zone,
                channel: target_channel,
                note,
                held_by_sustain: true,
                released_seq: None,
                diagnostic_zh: format!(
                    "{}上音符 {} 已抬起，但受主通道延音踏板保持",
                    target_channel, note
                ),
            });
        }

        let release_seq = self.take_seq();
        if let Some(slot) = self.member_slots.get_mut(&target_channel) {
            slot.active_note = None;
            slot.last_released_seq = Some(release_seq);
        }

        Ok(NoteReleaseOutcome {
            zone,
            channel: target_channel,
            note,
            held_by_sustain: false,
            released_seq: Some(release_seq),
            diagnostic_zh: format!(
                "{}上音符 {} 已释放，通道进入空闲回收队列（序号 {}）",
                target_channel, note, release_seq
            ),
        })
    }

    pub fn effective_expression(
        &self,
        channel: MidiChannel,
    ) -> Result<EffectiveExpressionSnapshot, MpeSpecError> {
        let slot = self
            .member_slots
            .get(&channel)
            .ok_or(MpeSpecError::ChannelNotAssignedToMember { channel })?;
        let master = self
            .zones
            .get(&slot.zone)
            .map(|z| z.master_expression)
            .unwrap_or_else(MasterExpressionState::default_state);

        let master_norm = normalize_pitch_bend_14bit(master.pitch_bend_raw);
        let member_norm = normalize_pitch_bend_14bit(slot.expression.pitch_bend_raw);
        let master_bend_semitones = master_norm * master.pitch_bend_range.total_semitones();
        let member_bend_semitones =
            member_norm * slot.expression.pitch_bend_range.total_semitones();
        let combined_bend_semitones = master_bend_semitones + member_bend_semitones;
        let active_note = slot.active_note.map(|v| v.note);
        let effective_pitch_semitones = active_note.map(|n| f64::from(n) + combined_bend_semitones);

        Ok(EffectiveExpressionSnapshot {
            zone: slot.zone,
            channel,
            active_note,
            master_bend_raw: master.pitch_bend_raw,
            member_bend_raw: slot.expression.pitch_bend_raw,
            master_bend_semitones,
            member_bend_semitones,
            combined_bend_semitones,
            effective_pitch_semitones,
            member_timbre_cc74: slot.expression.timbre_cc74,
            member_timbre_normalized: f64::from(slot.expression.timbre_cc74)
                / f64::from(MAX_MIDI_DATA_BYTE),
            master_timbre_cc74: master.timbre_cc74,
            member_channel_pressure: slot.expression.channel_pressure,
            member_pressure_normalized: f64::from(slot.expression.channel_pressure)
                / f64::from(MAX_MIDI_DATA_BYTE),
            master_channel_pressure: master.channel_pressure,
        })
    }

    pub fn slot(&self, channel: MidiChannel) -> Option<&MemberChannelSlot> {
        self.member_slots.get(&channel)
    }

    pub fn diagnostics(&self, zone: MpeZoneKind) -> ZoneAllocationDiagnostics {
        let member_channel_count = self.zone_member_count(zone);
        let enabled = member_channel_count > 0;
        let mut idle_channels = 0usize;
        let mut active_voices = 0usize;
        let mut sustained_voices = 0usize;

        for slot in self.member_slots.values() {
            if slot.zone == zone {
                match slot.occupancy_state() {
                    ChannelOccupancyState::Idle => idle_channels += 1,
                    ChannelOccupancyState::Active => active_voices += 1,
                    ChannelOccupancyState::Sustained => sustained_voices += 1,
                }
            }
        }

        let (total_allocations, total_retriggers, total_steals) = self
            .zones
            .get(&zone)
            .map(|z| (z.total_allocations, z.total_retriggers, z.total_steals))
            .unwrap_or((0, 0, 0));

        let summary_zh = if !enabled {
            format!("MPE {}未启用", zone.label_zh())
        } else {
            format!(
                "MPE {}：成员通道 {} 个（空闲 {} / 活跃 {} / 延音 {}），累计分配 {} 次、重触发 {} 次、窃取 {} 次",
                zone.label_zh(),
                member_channel_count,
                idle_channels,
                active_voices,
                sustained_voices,
                total_allocations,
                total_retriggers,
                total_steals
            )
        };

        ZoneAllocationDiagnostics {
            zone,
            enabled,
            member_channel_count,
            idle_channels,
            active_voices,
            sustained_voices,
            total_allocations,
            total_retriggers,
            total_steals,
            summary_zh,
        }
    }

    fn ensure_zone_enabled(&self, zone: MpeZoneKind) -> Result<(), MpeSpecError> {
        if self.zone_member_count(zone) == 0 {
            return Err(MpeSpecError::ZoneDisabled { zone });
        }
        Ok(())
    }

    fn take_seq(&mut self) -> u64 {
        let current = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        current
    }

    fn rebuild_slots(&mut self, layout: &ZoneLayoutSnapshot) -> Vec<MidiChannel> {
        let mut desired: BTreeMap<MidiChannel, MpeZoneKind> = BTreeMap::new();
        for &ch in &layout.lower_members {
            desired.insert(ch, MpeZoneKind::Lower);
        }
        for &ch in &layout.upper_members {
            desired.insert(ch, MpeZoneKind::Upper);
        }

        let mut released_channels = Vec::new();
        let existing_keys: Vec<MidiChannel> = self.member_slots.keys().copied().collect();
        for ch in existing_keys {
            let keep = desired
                .get(&ch)
                .zip(self.member_slots.get(&ch))
                .map(|(new_zone, slot)| *new_zone == slot.zone)
                .unwrap_or(false);
            if !keep {
                self.member_slots.remove(&ch);
                released_channels.push(ch);
            }
        }

        for (ch, zone) in desired {
            if !self.member_slots.contains_key(&ch) {
                let bend_range = self
                    .zones
                    .get(&zone)
                    .map(|z| z.default_member_bend_range)
                    .unwrap_or_else(PitchBendRange::default_member_48);
                self.member_slots
                    .insert(ch, MemberChannelSlot::new(ch, zone, bend_range));
            }
        }

        if let Some(lower_state) = self.zones.get_mut(&MpeZoneKind::Lower) {
            lower_state.member_count = layout.lower_member_count;
            lower_state.round_robin_cursor = 0;
        }
        if let Some(upper_state) = self.zones.get_mut(&MpeZoneKind::Upper) {
            upper_state.member_count = layout.upper_member_count;
            upper_state.round_robin_cursor = 0;
        }

        released_channels
    }

    fn ordered_zone_channels(&self, zone: MpeZoneKind) -> Vec<MidiChannel> {
        member_channels_for_zone(zone, self.zone_member_count(zone))
    }

    fn find_channel_for_note(&self, zone: MpeZoneKind, note: u8) -> Option<MidiChannel> {
        self.member_slots
            .values()
            .filter(|slot| {
                slot.zone == zone && matches!(slot.active_note, Some(voice) if voice.note == note)
            })
            .min_by_key(|slot| slot.active_note.map(|v| v.note_on_seq).unwrap_or(u64::MAX))
            .map(|slot| slot.channel)
    }

    fn find_oldest_channel_for_note(&self, zone: MpeZoneKind, note: u8) -> Option<MidiChannel> {
        self.member_slots
            .values()
            .filter(|slot| {
                slot.zone == zone && matches!(slot.active_note, Some(voice) if voice.note == note)
            })
            .min_by_key(|slot| {
                slot.active_note
                    .map(|v| (v.sustained, v.note_on_seq))
                    .unwrap_or((true, u64::MAX))
            })
            .map(|slot| slot.channel)
    }

    fn select_idle_channel(
        &self,
        zone: MpeZoneKind,
        zone_channels: &[MidiChannel],
    ) -> Option<(MidiChannel, AllocationReason, usize)> {
        let len = zone_channels.len();
        if len == 0 {
            return None;
        }
        let cursor = self
            .zones
            .get(&zone)
            .map(|z| z.round_robin_cursor % len)
            .unwrap_or(0);

        for offset in 0..len {
            let idx = (cursor + offset) % len;
            let ch = zone_channels[idx];
            if let Some(slot) = self.member_slots.get(&ch)
                && slot.active_note.is_none()
                && slot.last_released_seq.is_none()
            {
                return Some((ch, AllocationReason::NeverUsedIdle, (idx + 1) % len));
            }
        }

        let mut best_lru: Option<(u64, usize, MidiChannel)> = None;
        for (idx, &ch) in zone_channels.iter().enumerate() {
            if let Some(slot) = self.member_slots.get(&ch)
                && slot.active_note.is_none()
                && let Some(released_seq) = slot.last_released_seq
            {
                let should_replace = match best_lru {
                    None => true,
                    Some((best_seq, _, _)) => released_seq < best_seq,
                };
                if should_replace {
                    best_lru = Some((released_seq, idx, ch));
                }
            }
        }

        best_lru.map(|(_, idx, ch)| (ch, AllocationReason::LruReleasedIdle, (idx + 1) % len))
    }

    fn select_steal_victim(
        &self,
        zone: MpeZoneKind,
        policy: VoiceStealPolicy,
    ) -> Option<(MidiChannel, ActiveNoteVoice)> {
        let candidates: Vec<(MidiChannel, ActiveNoteVoice)> = self
            .member_slots
            .values()
            .filter_map(|slot| {
                if slot.zone == zone {
                    slot.active_note.map(|voice| (slot.channel, voice))
                } else {
                    None
                }
            })
            .collect();

        if candidates.is_empty() {
            return None;
        }

        let sustained_only: Vec<(MidiChannel, ActiveNoteVoice)> = candidates
            .iter()
            .copied()
            .filter(|(_, voice)| voice.sustained)
            .collect();

        let pool = if !sustained_only.is_empty() {
            sustained_only
        } else {
            candidates
        };

        match policy {
            VoiceStealPolicy::OldestNote => {
                pool.into_iter().min_by_key(|(_, voice)| voice.note_on_seq)
            }
            VoiceStealPolicy::LowestVelocity => pool
                .into_iter()
                .min_by_key(|(_, voice)| (voice.velocity, voice.note_on_seq)),
            VoiceStealPolicy::LowestPitch => pool
                .into_iter()
                .min_by_key(|(_, voice)| (voice.note, voice.note_on_seq)),
            VoiceStealPolicy::HighestPitch => pool
                .into_iter()
                .min_by_key(|(_, voice)| (u8::MAX - voice.note, voice.note_on_seq)),
            VoiceStealPolicy::RejectWhenFull => None,
        }
    }

    fn count_zone_occupancy(&self, zone: MpeZoneKind) -> (usize, usize) {
        let mut active = 0usize;
        let mut sustained = 0usize;
        for slot in self.member_slots.values() {
            if slot.zone == zone {
                match slot.occupancy_state() {
                    ChannelOccupancyState::Active => active += 1,
                    ChannelOccupancyState::Sustained => sustained += 1,
                    ChannelOccupancyState::Idle => {}
                }
            }
        }
        (active, sustained)
    }
}

pub fn normalize_pitch_bend_14bit(raw: u16) -> f64 {
    let clamped = raw.min(PITCH_BEND_MAX);
    if clamped == PITCH_BEND_CENTER {
        0.0
    } else if clamped > PITCH_BEND_CENTER {
        f64::from(clamped - PITCH_BEND_CENTER) / f64::from(PITCH_BEND_MAX - PITCH_BEND_CENTER)
    } else {
        (f64::from(clamped) - f64::from(PITCH_BEND_CENTER)) / f64::from(PITCH_BEND_CENTER)
    }
}

fn validate_data_byte(field_zh: &'static str, value: u8) -> Result<(), MpeSpecError> {
    if value > MAX_MIDI_DATA_BYTE {
        return Err(MpeSpecError::InvalidMidiDataByte { field_zh, value });
    }
    Ok(())
}

fn validate_pitch_bend_raw(raw: u16) -> Result<(), MpeSpecError> {
    if raw > PITCH_BEND_MAX {
        return Err(MpeSpecError::InvalidPitchBendValue { raw });
    }
    Ok(())
}

fn occupied_channels_for_zone(zone: MpeZoneKind, member_count: u8) -> BTreeSet<u8> {
    let mut set = BTreeSet::new();
    if member_count == 0 {
        return set;
    }
    match zone {
        MpeZoneKind::Lower => {
            set.insert(LOWER_MASTER_CHANNEL);
            for ch in 2..=(1 + member_count) {
                set.insert(ch);
            }
        }
        MpeZoneKind::Upper => {
            set.insert(UPPER_MASTER_CHANNEL);
            for ch in (16 - member_count)..=15 {
                set.insert(ch);
            }
        }
    }
    set
}

fn member_channels_for_zone(zone: MpeZoneKind, member_count: u8) -> Vec<MidiChannel> {
    if member_count == 0 {
        return Vec::new();
    }
    match zone {
        MpeZoneKind::Lower => (2..=(1 + member_count)).map(MidiChannel).collect(),
        MpeZoneKind::Upper => ((16 - member_count)..=15).rev().map(MidiChannel).collect(),
    }
}

#[cfg(test)]
mod tests;
