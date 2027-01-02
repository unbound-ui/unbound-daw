use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIDI_CHANNEL_MIN: u8 = 1;
const MIDI_CHANNEL_MAX: u8 = 16;
const LOWER_MASTER_CHANNEL: u8 = 1;
const UPPER_MASTER_CHANNEL: u8 = 16;
const MAX_DUAL_ZONE_MEMBER_CHANNELS: u8 = 14;
const MAX_SINGLE_ZONE_MEMBER_CHANNELS: u8 = 15;
const DEFAULT_MEMBER_PITCH_BEND_RANGE: u8 = 48;
const DEFAULT_MASTER_PITCH_BEND_RANGE: u8 = 2;
const MAX_PITCH_BEND_RANGE_SEMITONES: u8 = 96;
const MIDI_NOTE_MAX: u8 = 127;
const RPN_MSB_CC: u8 = 101;
const RPN_LSB_CC: u8 = 100;
const DATA_ENTRY_MSB_CC: u8 = 6;
const MPE_RPN_MSB: u8 = 0;
const MPE_RPN_LSB: u8 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MpeZoneId {
    Lower,
    Upper,
}

impl MpeZoneId {
    pub fn master_channel(self) -> u8 {
        match self {
            Self::Lower => LOWER_MASTER_CHANNEL,
            Self::Upper => UPPER_MASTER_CHANNEL,
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Lower => Self::Upper,
            Self::Upper => Self::Lower,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lower => "下分区",
            Self::Upper => "上分区",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeChannelRole {
    LowerMaster,
    LowerMember,
    UpperMaster,
    UpperMember,
    Unassigned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeRoutingMode {
    NonMpeStandard,
    SingleLower,
    SingleUpper,
    DualSplit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeZoneSplitError {
    InvalidChannel { channel: u8 },
    LowerMemberCountOutOfRange { count: u8, limit: u8 },
    UpperMemberCountOutOfRange { count: u8, limit: u8 },
    DualZoneMemberOverflow { lower: u8, upper: u8, limit: u8 },
    PitchBendRangeOutOfRange { semitones: u8, max_semitones: u8 },
    ZoneDisabled { zone: MpeZoneId },
    ChannelNotInZone { zone: MpeZoneId, channel: u8 },
    NoAvailableMemberChannel { zone: MpeZoneId },
    NoteAlreadyActive { note_id: u64 },
    NoteNotFound { note_id: u64 },
    InvalidNotePitch { note: u8 },
}

impl fmt::Display for MpeZoneSplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "无效的 MIDI 通道：{channel}，允许范围为 1 到 16")
            }
            Self::LowerMemberCountOutOfRange { count, limit } => {
                write!(f, "下分区成员通道数 {count} 超出上限 {limit}")
            }
            Self::UpperMemberCountOutOfRange { count, limit } => {
                write!(f, "上分区成员通道数 {count} 超出上限 {limit}")
            }
            Self::DualZoneMemberOverflow {
                lower,
                upper,
                limit,
            } => {
                write!(
                    f,
                    "双分区成员通道总数超出上限：下分区 {lower} + 上分区 {upper} > {limit}"
                )
            }
            Self::PitchBendRangeOutOfRange {
                semitones,
                max_semitones,
            } => {
                write!(
                    f,
                    "弯音范围 {semitones} 半音超出允许上限 {max_semitones} 半音"
                )
            }
            Self::ZoneDisabled { zone } => {
                write!(f, "{}未启用，无法执行路由或通道分配", zone.label_zh())
            }
            Self::ChannelNotInZone { zone, channel } => {
                write!(f, "通道 {channel} 不属于{}成员通道集合", zone.label_zh())
            }
            Self::NoAvailableMemberChannel { zone } => {
                write!(f, "{}没有可用的成员通道", zone.label_zh())
            }
            Self::NoteAlreadyActive { note_id } => {
                write!(f, "音符标识 {note_id} 已处于激活状态")
            }
            Self::NoteNotFound { note_id } => {
                write!(f, "未找到激活的音符标识 {note_id}")
            }
            Self::InvalidNotePitch { note } => {
                write!(f, "无效的 MIDI 音高：{note}，允许范围为 0 到 127")
            }
        }
    }
}

impl Error for MpeZoneSplitError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneSpec {
    pub zone: MpeZoneId,
    pub master_channel: u8,
    pub member_channels: BTreeSet<u8>,
    pub member_pitch_bend_range: u8,
    pub master_pitch_bend_range: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeMcmApplyReport {
    pub zone: MpeZoneId,
    pub previous_count: u8,
    pub applied_count: u8,
    pub shrunk_opposite_zone: Option<MpeZoneId>,
    pub shrunk_opposite_to: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeRpnStep {
    pub channel: u8,
    pub controller: u8,
    pub value: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeZoneSplitConfig {
    pub lower_member_count: u8,
    pub upper_member_count: u8,
    pub lower_member_pb_range: u8,
    pub upper_member_pb_range: u8,
    pub lower_master_pb_range: u8,
    pub upper_master_pb_range: u8,
}

impl Default for MpeZoneSplitConfig {
    fn default() -> Self {
        Self {
            lower_member_count: MAX_SINGLE_ZONE_MEMBER_CHANNELS,
            upper_member_count: 0,
            lower_member_pb_range: DEFAULT_MEMBER_PITCH_BEND_RANGE,
            upper_member_pb_range: DEFAULT_MEMBER_PITCH_BEND_RANGE,
            lower_master_pb_range: DEFAULT_MASTER_PITCH_BEND_RANGE,
            upper_master_pb_range: DEFAULT_MASTER_PITCH_BEND_RANGE,
        }
    }
}

impl MpeZoneSplitConfig {
    pub fn new(
        lower_member_count: u8,
        upper_member_count: u8,
        lower_member_pb_range: u8,
        upper_member_pb_range: u8,
        lower_master_pb_range: u8,
        upper_master_pb_range: u8,
    ) -> Result<Self, MpeZoneSplitError> {
        let cfg = Self {
            lower_member_count,
            upper_member_count,
            lower_member_pb_range,
            upper_member_pb_range,
            lower_master_pb_range,
            upper_master_pb_range,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn single_lower(member_count: u8) -> Result<Self, MpeZoneSplitError> {
        Self::new(
            member_count,
            0,
            DEFAULT_MEMBER_PITCH_BEND_RANGE,
            DEFAULT_MEMBER_PITCH_BEND_RANGE,
            DEFAULT_MASTER_PITCH_BEND_RANGE,
            DEFAULT_MASTER_PITCH_BEND_RANGE,
        )
    }

    pub fn single_upper(member_count: u8) -> Result<Self, MpeZoneSplitError> {
        Self::new(
            0,
            member_count,
            DEFAULT_MEMBER_PITCH_BEND_RANGE,
            DEFAULT_MEMBER_PITCH_BEND_RANGE,
            DEFAULT_MASTER_PITCH_BEND_RANGE,
            DEFAULT_MASTER_PITCH_BEND_RANGE,
        )
    }

    pub fn dual_split(lower_count: u8, upper_count: u8) -> Result<Self, MpeZoneSplitError> {
        Self::new(
            lower_count,
            upper_count,
            DEFAULT_MEMBER_PITCH_BEND_RANGE,
            DEFAULT_MEMBER_PITCH_BEND_RANGE,
            DEFAULT_MASTER_PITCH_BEND_RANGE,
            DEFAULT_MASTER_PITCH_BEND_RANGE,
        )
    }

    pub fn disabled() -> Self {
        Self {
            lower_member_count: 0,
            upper_member_count: 0,
            lower_member_pb_range: DEFAULT_MEMBER_PITCH_BEND_RANGE,
            upper_member_pb_range: DEFAULT_MEMBER_PITCH_BEND_RANGE,
            lower_master_pb_range: DEFAULT_MASTER_PITCH_BEND_RANGE,
            upper_master_pb_range: DEFAULT_MASTER_PITCH_BEND_RANGE,
        }
    }

    pub fn validate(&self) -> Result<(), MpeZoneSplitError> {
        if self.lower_member_count > MAX_SINGLE_ZONE_MEMBER_CHANNELS {
            return Err(MpeZoneSplitError::LowerMemberCountOutOfRange {
                count: self.lower_member_count,
                limit: MAX_SINGLE_ZONE_MEMBER_CHANNELS,
            });
        }
        if self.upper_member_count > MAX_SINGLE_ZONE_MEMBER_CHANNELS {
            return Err(MpeZoneSplitError::UpperMemberCountOutOfRange {
                count: self.upper_member_count,
                limit: MAX_SINGLE_ZONE_MEMBER_CHANNELS,
            });
        }
        if self.lower_member_count > 0 && self.upper_member_count > 0 {
            let total = self
                .lower_member_count
                .saturating_add(self.upper_member_count);
            if total > MAX_DUAL_ZONE_MEMBER_CHANNELS {
                return Err(MpeZoneSplitError::DualZoneMemberOverflow {
                    lower: self.lower_member_count,
                    upper: self.upper_member_count,
                    limit: MAX_DUAL_ZONE_MEMBER_CHANNELS,
                });
            }
        }
        for semitones in [
            self.lower_member_pb_range,
            self.upper_member_pb_range,
            self.lower_master_pb_range,
            self.upper_master_pb_range,
        ] {
            if semitones > MAX_PITCH_BEND_RANGE_SEMITONES {
                return Err(MpeZoneSplitError::PitchBendRangeOutOfRange {
                    semitones,
                    max_semitones: MAX_PITCH_BEND_RANGE_SEMITONES,
                });
            }
        }
        Ok(())
    }

    pub fn mode(&self) -> MpeRoutingMode {
        match (self.lower_member_count > 0, self.upper_member_count > 0) {
            (false, false) => MpeRoutingMode::NonMpeStandard,
            (true, false) => MpeRoutingMode::SingleLower,
            (false, true) => MpeRoutingMode::SingleUpper,
            (true, true) => MpeRoutingMode::DualSplit,
        }
    }

    pub fn zone_enabled(&self, zone: MpeZoneId) -> bool {
        self.member_count(zone) > 0
    }

    pub fn member_count(&self, zone: MpeZoneId) -> u8 {
        match zone {
            MpeZoneId::Lower => self.lower_member_count,
            MpeZoneId::Upper => self.upper_member_count,
        }
    }

    pub fn member_channels(&self, zone: MpeZoneId) -> BTreeSet<u8> {
        let mut set = BTreeSet::new();
        match zone {
            MpeZoneId::Lower => {
                if self.lower_member_count == 0 {
                    return set;
                }
                let end = LOWER_MASTER_CHANNEL.saturating_add(self.lower_member_count);
                let mut ch = LOWER_MASTER_CHANNEL.saturating_add(1);
                while ch <= end && ch <= MIDI_CHANNEL_MAX {
                    set.insert(ch);
                    ch = ch.saturating_add(1);
                }
            }
            MpeZoneId::Upper => {
                if self.upper_member_count == 0 {
                    return set;
                }
                let start = UPPER_MASTER_CHANNEL.saturating_sub(self.upper_member_count);
                let mut ch = start.max(MIDI_CHANNEL_MIN);
                let end = UPPER_MASTER_CHANNEL.saturating_sub(1);
                while ch <= end {
                    set.insert(ch);
                    ch = ch.saturating_add(1);
                }
            }
        }
        set
    }

    pub fn member_channel_mask(&self, zone: MpeZoneId) -> u16 {
        let mut mask = 0_u16;
        for ch in self.member_channels(zone) {
            if (MIDI_CHANNEL_MIN..=MIDI_CHANNEL_MAX).contains(&ch) {
                mask |= 1_u16 << (ch - 1);
            }
        }
        mask
    }

    pub fn zone_spec(&self, zone: MpeZoneId) -> Option<MpeZoneSpec> {
        if !self.zone_enabled(zone) {
            return None;
        }
        let (member_pb, master_pb) = match zone {
            MpeZoneId::Lower => (self.lower_member_pb_range, self.lower_master_pb_range),
            MpeZoneId::Upper => (self.upper_member_pb_range, self.upper_master_pb_range),
        };
        Some(MpeZoneSpec {
            zone,
            master_channel: zone.master_channel(),
            member_channels: self.member_channels(zone),
            member_pitch_bend_range: member_pb,
            master_pitch_bend_range: master_pb,
        })
    }

    pub fn classify_channel(&self, channel: u8) -> Result<MpeChannelRole, MpeZoneSplitError> {
        validate_channel(channel)?;
        if self.lower_member_count > 0 {
            if channel == LOWER_MASTER_CHANNEL {
                return Ok(MpeChannelRole::LowerMaster);
            }
            let lower_end = LOWER_MASTER_CHANNEL.saturating_add(self.lower_member_count);
            if channel >= LOWER_MASTER_CHANNEL + 1 && channel <= lower_end {
                return Ok(MpeChannelRole::LowerMember);
            }
        }
        if self.upper_member_count > 0 {
            if channel == UPPER_MASTER_CHANNEL {
                return Ok(MpeChannelRole::UpperMaster);
            }
            let upper_start = UPPER_MASTER_CHANNEL.saturating_sub(self.upper_member_count);
            if channel >= upper_start && channel < UPPER_MASTER_CHANNEL {
                return Ok(MpeChannelRole::UpperMember);
            }
        }
        Ok(MpeChannelRole::Unassigned)
    }

    pub fn effective_pitch_bend_range(&self, channel: u8) -> Result<Option<u8>, MpeZoneSplitError> {
        match self.classify_channel(channel)? {
            MpeChannelRole::LowerMaster => Ok(Some(self.lower_master_pb_range)),
            MpeChannelRole::LowerMember => Ok(Some(self.lower_member_pb_range)),
            MpeChannelRole::UpperMaster => Ok(Some(self.upper_master_pb_range)),
            MpeChannelRole::UpperMember => Ok(Some(self.upper_member_pb_range)),
            MpeChannelRole::Unassigned => Ok(None),
        }
    }

    pub fn apply_mcm(
        &mut self,
        zone: MpeZoneId,
        requested_count: u8,
    ) -> Result<MpeMcmApplyReport, MpeZoneSplitError> {
        if requested_count > MAX_SINGLE_ZONE_MEMBER_CHANNELS {
            return Err(match zone {
                MpeZoneId::Lower => MpeZoneSplitError::LowerMemberCountOutOfRange {
                    count: requested_count,
                    limit: MAX_SINGLE_ZONE_MEMBER_CHANNELS,
                },
                MpeZoneId::Upper => MpeZoneSplitError::UpperMemberCountOutOfRange {
                    count: requested_count,
                    limit: MAX_SINGLE_ZONE_MEMBER_CHANNELS,
                },
            });
        }
        let previous_count = self.member_count(zone);
        let opposite = zone.opposite();
        let opposite_prev = self.member_count(opposite);
        let mut shrunk_opposite_zone = None;
        let mut shrunk_opposite_to = opposite_prev;

        if requested_count == 0 {
            self.set_member_count(zone, 0);
        } else if requested_count == MAX_SINGLE_ZONE_MEMBER_CHANNELS {
            self.set_member_count(zone, requested_count);
            if opposite_prev > 0 {
                self.set_member_count(opposite, 0);
                shrunk_opposite_zone = Some(opposite);
                shrunk_opposite_to = 0;
            }
        } else {
            self.set_member_count(zone, requested_count);
            if opposite_prev > 0 {
                let max_opposite = MAX_DUAL_ZONE_MEMBER_CHANNELS.saturating_sub(requested_count);
                if opposite_prev > max_opposite {
                    self.set_member_count(opposite, max_opposite);
                    shrunk_opposite_zone = Some(opposite);
                    shrunk_opposite_to = max_opposite;
                }
            }
        }
        self.validate()?;
        Ok(MpeMcmApplyReport {
            zone,
            previous_count,
            applied_count: requested_count,
            shrunk_opposite_zone,
            shrunk_opposite_to,
        })
    }

    pub fn build_mcm_rpn_sequence(&self, zone: MpeZoneId) -> [MpeRpnStep; 3] {
        let ch = zone.master_channel();
        let count = self.member_count(zone);
        [
            MpeRpnStep {
                channel: ch,
                controller: RPN_MSB_CC,
                value: MPE_RPN_MSB,
            },
            MpeRpnStep {
                channel: ch,
                controller: RPN_LSB_CC,
                value: MPE_RPN_LSB,
            },
            MpeRpnStep {
                channel: ch,
                controller: DATA_ENTRY_MSB_CC,
                value: count,
            },
        ]
    }

    fn set_member_count(&mut self, zone: MpeZoneId, count: u8) {
        match zone {
            MpeZoneId::Lower => self.lower_member_count = count,
            MpeZoneId::Upper => self.upper_member_count = count,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeMessageKind {
    NoteOn { note: u8 },
    NoteOff { note: u8 },
    PitchBend,
    TimbreCc74,
    ChannelPressure,
    ControlChange { controller: u8 },
    ProgramChange,
    SustainPedal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeRouteTarget {
    ZoneMaster { zone: MpeZoneId, master_channel: u8 },
    ZoneMember { zone: MpeZoneId, member_channel: u8 },
    PassThrough { channel: u8 },
    Dropped { zone: MpeZoneId, channel: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeRouteDecision {
    pub source_channel: u8,
    pub message_kind: MpeMessageKind,
    pub target: MpeRouteTarget,
    pub effective_pitch_bend_range: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeVoiceAllocation {
    pub note_id: u64,
    pub zone: MpeZoneId,
    pub channel: u8,
    pub note: u8,
    pub sequence: u64,
    pub stolen_note_id: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct MpeVoiceAllocator {
    config: MpeZoneSplitConfig,
    active_by_note: BTreeMap<u64, MpeVoiceAllocation>,
    channel_owners: BTreeMap<u8, u64>,
    channel_usage_count: BTreeMap<u8, u64>,
    channel_last_seq: BTreeMap<u8, u64>,
    next_sequence: u64,
}

impl MpeVoiceAllocator {
    pub fn new(config: MpeZoneSplitConfig) -> Result<Self, MpeZoneSplitError> {
        config.validate()?;
        Ok(Self {
            config,
            active_by_note: BTreeMap::new(),
            channel_owners: BTreeMap::new(),
            channel_usage_count: BTreeMap::new(),
            channel_last_seq: BTreeMap::new(),
            next_sequence: 1,
        })
    }

    pub fn config(&self) -> MpeZoneSplitConfig {
        self.config
    }

    pub fn active_binding(&self, note_id: u64) -> Option<MpeVoiceAllocation> {
        self.active_by_note.get(&note_id).copied()
    }

    pub fn active_count(&self, zone: MpeZoneId) -> usize {
        self.active_by_note
            .values()
            .filter(|alloc| alloc.zone == zone)
            .count()
    }

    pub fn free_count(&self, zone: MpeZoneId) -> usize {
        let members = self.config.member_channels(zone);
        members
            .into_iter()
            .filter(|ch| !self.channel_owners.contains_key(ch))
            .count()
    }

    pub fn active_channels(&self, zone: MpeZoneId) -> BTreeSet<u8> {
        self.active_by_note
            .values()
            .filter(|alloc| alloc.zone == zone)
            .map(|alloc| alloc.channel)
            .collect()
    }

    pub fn allocate_note(
        &mut self,
        note_id: u64,
        zone: MpeZoneId,
        note: u8,
    ) -> Result<MpeVoiceAllocation, MpeZoneSplitError> {
        if note > MIDI_NOTE_MAX {
            return Err(MpeZoneSplitError::InvalidNotePitch { note });
        }
        if !self.config.zone_enabled(zone) {
            return Err(MpeZoneSplitError::ZoneDisabled { zone });
        }
        if self.active_by_note.contains_key(&note_id) {
            return Err(MpeZoneSplitError::NoteAlreadyActive { note_id });
        }
        let members = self.config.member_channels(zone);
        if members.is_empty() {
            return Err(MpeZoneSplitError::NoAvailableMemberChannel { zone });
        }

        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);

        let free_pick = members
            .iter()
            .copied()
            .filter(|ch| !self.channel_owners.contains_key(ch))
            .min_by_key(|ch| {
                let uses = self.channel_usage_count.get(ch).copied().unwrap_or(0);
                let last = self.channel_last_seq.get(ch).copied().unwrap_or(0);
                (uses, last, *ch)
            });

        let (chosen_ch, stolen_note_id) = if let Some(ch) = free_pick {
            (ch, None)
        } else {
            let same_pitch_victim = self
                .active_by_note
                .values()
                .filter(|alloc| alloc.zone == zone && alloc.note == note)
                .min_by_key(|alloc| (alloc.sequence, alloc.channel))
                .copied();

            let victim = if let Some(v) = same_pitch_victim {
                v
            } else {
                match self
                    .active_by_note
                    .values()
                    .filter(|alloc| alloc.zone == zone)
                    .min_by_key(|alloc| (alloc.sequence, alloc.channel))
                    .copied()
                {
                    Some(v) => v,
                    None => {
                        return Err(MpeZoneSplitError::NoAvailableMemberChannel { zone });
                    }
                }
            };
            self.active_by_note.remove(&victim.note_id);
            (victim.channel, Some(victim.note_id))
        };

        let allocation = MpeVoiceAllocation {
            note_id,
            zone,
            channel: chosen_ch,
            note,
            sequence: seq,
            stolen_note_id,
        };
        self.active_by_note.insert(note_id, allocation);
        self.channel_owners.insert(chosen_ch, note_id);
        let uses = self
            .channel_usage_count
            .get(&chosen_ch)
            .copied()
            .unwrap_or(0)
            .saturating_add(1);
        self.channel_usage_count.insert(chosen_ch, uses);
        self.channel_last_seq.insert(chosen_ch, seq);
        Ok(allocation)
    }

    pub fn release_note(&mut self, note_id: u64) -> Result<MpeVoiceAllocation, MpeZoneSplitError> {
        let Some(allocation) = self.active_by_note.remove(&note_id) else {
            return Err(MpeZoneSplitError::NoteNotFound { note_id });
        };
        if self.channel_owners.get(&allocation.channel).copied() == Some(note_id) {
            self.channel_owners.remove(&allocation.channel);
        }
        Ok(allocation)
    }

    pub fn reset_zone(&mut self, zone: MpeZoneId) -> Vec<MpeVoiceAllocation> {
        let to_remove: Vec<u64> = self
            .active_by_note
            .values()
            .filter(|alloc| alloc.zone == zone)
            .map(|alloc| alloc.note_id)
            .collect();
        let mut removed = Vec::with_capacity(to_remove.len());
        for note_id in to_remove {
            if let Some(alloc) = self.active_by_note.remove(&note_id) {
                if self.channel_owners.get(&alloc.channel).copied() == Some(note_id) {
                    self.channel_owners.remove(&alloc.channel);
                }
                removed.push(alloc);
            }
        }
        removed
    }

    pub fn reconfigure(
        &mut self,
        new_config: MpeZoneSplitConfig,
    ) -> Result<Vec<MpeVoiceAllocation>, MpeZoneSplitError> {
        new_config.validate()?;
        let lower_members = new_config.member_channels(MpeZoneId::Lower);
        let upper_members = new_config.member_channels(MpeZoneId::Upper);
        let to_evict: Vec<u64> = self
            .active_by_note
            .values()
            .filter(|alloc| match alloc.zone {
                MpeZoneId::Lower => !lower_members.contains(&alloc.channel),
                MpeZoneId::Upper => !upper_members.contains(&alloc.channel),
            })
            .map(|alloc| alloc.note_id)
            .collect();
        let mut evicted = Vec::with_capacity(to_evict.len());
        for note_id in to_evict {
            if let Some(alloc) = self.active_by_note.remove(&note_id) {
                if self.channel_owners.get(&alloc.channel).copied() == Some(note_id) {
                    self.channel_owners.remove(&alloc.channel);
                }
                evicted.push(alloc);
            }
        }
        self.config = new_config;
        Ok(evicted)
    }
}

#[derive(Debug, Clone)]
pub struct MpeZoneSplitRouter {
    allocator: MpeVoiceAllocator,
}

impl MpeZoneSplitRouter {
    pub fn new(config: MpeZoneSplitConfig) -> Result<Self, MpeZoneSplitError> {
        Ok(Self {
            allocator: MpeVoiceAllocator::new(config)?,
        })
    }

    pub fn config(&self) -> MpeZoneSplitConfig {
        self.allocator.config()
    }

    pub fn allocator(&self) -> &MpeVoiceAllocator {
        &self.allocator
    }

    pub fn allocator_mut(&mut self) -> &mut MpeVoiceAllocator {
        &mut self.allocator
    }

    pub fn route_incoming_message(
        &self,
        channel: u8,
        kind: MpeMessageKind,
    ) -> Result<MpeRouteDecision, MpeZoneSplitError> {
        let cfg = self.allocator.config();
        let role = cfg.classify_channel(channel)?;
        let pb_range = cfg.effective_pitch_bend_range(channel)?;
        let target = match role {
            MpeChannelRole::LowerMaster => match kind {
                MpeMessageKind::NoteOn { .. } | MpeMessageKind::NoteOff { .. } => {
                    MpeRouteTarget::Dropped {
                        zone: MpeZoneId::Lower,
                        channel,
                    }
                }
                _ => MpeRouteTarget::ZoneMaster {
                    zone: MpeZoneId::Lower,
                    master_channel: LOWER_MASTER_CHANNEL,
                },
            },
            MpeChannelRole::UpperMaster => match kind {
                MpeMessageKind::NoteOn { .. } | MpeMessageKind::NoteOff { .. } => {
                    MpeRouteTarget::Dropped {
                        zone: MpeZoneId::Upper,
                        channel,
                    }
                }
                _ => MpeRouteTarget::ZoneMaster {
                    zone: MpeZoneId::Upper,
                    master_channel: UPPER_MASTER_CHANNEL,
                },
            },
            MpeChannelRole::LowerMember => MpeRouteTarget::ZoneMember {
                zone: MpeZoneId::Lower,
                member_channel: channel,
            },
            MpeChannelRole::UpperMember => MpeRouteTarget::ZoneMember {
                zone: MpeZoneId::Upper,
                member_channel: channel,
            },
            MpeChannelRole::Unassigned => MpeRouteTarget::PassThrough { channel },
        };
        Ok(MpeRouteDecision {
            source_channel: channel,
            message_kind: kind,
            target,
            effective_pitch_bend_range: pb_range,
        })
    }

    pub fn route_note_on(
        &mut self,
        note_id: u64,
        zone: MpeZoneId,
        note: u8,
    ) -> Result<MpeRouteDecision, MpeZoneSplitError> {
        let alloc = self.allocator.allocate_note(note_id, zone, note)?;
        let pb_range = self
            .allocator
            .config()
            .effective_pitch_bend_range(alloc.channel)?;
        Ok(MpeRouteDecision {
            source_channel: alloc.channel,
            message_kind: MpeMessageKind::NoteOn { note },
            target: MpeRouteTarget::ZoneMember {
                zone,
                member_channel: alloc.channel,
            },
            effective_pitch_bend_range: pb_range,
        })
    }

    pub fn route_note_off(&mut self, note_id: u64) -> Result<MpeRouteDecision, MpeZoneSplitError> {
        let alloc = self.allocator.release_note(note_id)?;
        let pb_range = self
            .allocator
            .config()
            .effective_pitch_bend_range(alloc.channel)?;
        Ok(MpeRouteDecision {
            source_channel: alloc.channel,
            message_kind: MpeMessageKind::NoteOff { note: alloc.note },
            target: MpeRouteTarget::ZoneMember {
                zone: alloc.zone,
                member_channel: alloc.channel,
            },
            effective_pitch_bend_range: pb_range,
        })
    }

    pub fn route_zone_expression(
        &self,
        note_id: u64,
        kind: MpeMessageKind,
    ) -> Result<MpeRouteDecision, MpeZoneSplitError> {
        let Some(alloc) = self.allocator.active_binding(note_id) else {
            return Err(MpeZoneSplitError::NoteNotFound { note_id });
        };
        let pb_range = self
            .allocator
            .config()
            .effective_pitch_bend_range(alloc.channel)?;
        Ok(MpeRouteDecision {
            source_channel: alloc.channel,
            message_kind: kind,
            target: MpeRouteTarget::ZoneMember {
                zone: alloc.zone,
                member_channel: alloc.channel,
            },
            effective_pitch_bend_range: pb_range,
        })
    }

    pub fn route_master_broadcast(
        &self,
        zone: MpeZoneId,
        kind: MpeMessageKind,
    ) -> Result<MpeRouteDecision, MpeZoneSplitError> {
        let cfg = self.allocator.config();
        if !cfg.zone_enabled(zone) {
            return Err(MpeZoneSplitError::ZoneDisabled { zone });
        }
        let master = zone.master_channel();
        let pb_range = cfg.effective_pitch_bend_range(master)?;
        Ok(MpeRouteDecision {
            source_channel: master,
            message_kind: kind,
            target: MpeRouteTarget::ZoneMaster {
                zone,
                master_channel: master,
            },
            effective_pitch_bend_range: pb_range,
        })
    }

    pub fn apply_mcm(
        &mut self,
        zone: MpeZoneId,
        requested_count: u8,
    ) -> Result<(MpeMcmApplyReport, Vec<MpeVoiceAllocation>), MpeZoneSplitError> {
        let mut next = self.allocator.config();
        let report = next.apply_mcm(zone, requested_count)?;
        let evicted = self.allocator.reconfigure(next)?;
        Ok((report, evicted))
    }
}

fn validate_channel(channel: u8) -> Result<(), MpeZoneSplitError> {
    if !(MIDI_CHANNEL_MIN..=MIDI_CHANNEL_MAX).contains(&channel) {
        return Err(MpeZoneSplitError::InvalidChannel { channel });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
