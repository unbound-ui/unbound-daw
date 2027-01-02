use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const LOWER_MASTER_CHANNEL: u8 = 1;
const UPPER_MASTER_CHANNEL: u8 = 16;
const MAX_MEMBER_CHANNELS_PER_ZONE: u8 = 15;
const MAX_COMBINED_MEMBER_CHANNELS: u8 = 14;
const DEFAULT_MEMBER_PITCH_BEND_RANGE: u8 = 48;
const DEFAULT_MASTER_PITCH_BEND_RANGE: u8 = 2;
const MAX_PITCH_BEND_RANGE: u8 = 96;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_MAX: u16 = 16383;
const DEFAULT_SLIDE_CC74: u8 = 64;
const SUSTAIN_THRESHOLD: u8 = 64;
const MIDI_DATA_MAX: u8 = 127;
const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const RPN_PITCH_BEND_MSB: u8 = 0;
const RPN_PITCH_BEND_LSB: u8 = 0;
const RPN_MCM_MSB: u8 = 0;
const RPN_MCM_LSB: u8 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MpeZone {
    Lower,
    Upper,
}

impl MpeZone {
    pub fn master_channel(self) -> u8 {
        match self {
            Self::Lower => LOWER_MASTER_CHANNEL,
            Self::Upper => UPPER_MASTER_CHANNEL,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lower => "下声区",
            Self::Upper => "上声区",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelAllocationPolicy {
    RoundRobin,
    LeastRecentlyReleased,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceStealPolicy {
    Oldest,
    Quietest,
    SamePitch,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MpeAllocatorError {
    ZoneDisabled {
        zone: MpeZone,
    },
    MemberCountOutOfRange {
        zone: MpeZone,
        count: u8,
        max_allowed: u8,
    },
    ZonesOverlap {
        lower_members: u8,
        upper_members: u8,
    },
    PitchBendRangeOutOfRange {
        semitones: u8,
        max_allowed: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    ChannelNotInZone {
        zone: MpeZone,
        channel: u8,
    },
    InvalidMidiData {
        field: &'static str,
        value: u8,
    },
    InvalidPitchBendRaw {
        value: u16,
    },
    PitchBendOutOfRange {
        semitones: f32,
        range: u8,
    },
    NoteNotActive {
        note_id: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    NoActiveVoicesToSteal {
        zone: MpeZone,
    },
    InvalidRpnMessage {
        reason: &'static str,
    },
}

impl fmt::Display for MpeAllocatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZoneDisabled { zone } => {
                write!(f, "{}未启用，无法分配或控制成员通道", zone.label_zh())
            }
            Self::MemberCountOutOfRange {
                zone,
                count,
                max_allowed,
            } => write!(
                f,
                "{}成员通道数 {} 超出允许上限 {}",
                zone.label_zh(),
                count,
                max_allowed
            ),
            Self::ZonesOverlap {
                lower_members,
                upper_members,
            } => write!(
                f,
                "下声区成员数 {} 与上声区成员数 {} 发生通道重叠，双声区成员总数不得超过 {}",
                lower_members, upper_members, MAX_COMBINED_MEMBER_CHANNELS
            ),
            Self::PitchBendRangeOutOfRange {
                semitones,
                max_allowed,
            } => write!(
                f,
                "弯音范围 {} 半音超出允许上限 {} 半音",
                semitones, max_allowed
            ),
            Self::InvalidChannel { channel } => {
                write!(f, "无效的 MIDI 通道号 {}，合法范围为 1 至 16", channel)
            }
            Self::ChannelNotInZone { zone, channel } => {
                write!(
                    f,
                    "通道 {} 不属于{}的成员通道集合",
                    channel,
                    zone.label_zh()
                )
            }
            Self::InvalidMidiData { field, value } => {
                write!(f, "{}取值 {} 无效，合法范围为 0 至 127", field, value)
            }
            Self::InvalidPitchBendRaw { value } => {
                write!(
                    f,
                    "14 位弯音原始值 {} 无效，合法范围为 0 至 {}",
                    value, PITCH_BEND_MAX
                )
            }
            Self::PitchBendOutOfRange { semitones, range } => {
                write!(
                    f,
                    "弯音半音偏移 {:.2} 超出当前通道弯音范围 ±{} 半音",
                    semitones, range
                )
            }
            Self::NoteNotActive { note_id } => {
                write!(f, "音符编号 {} 当前未处于激活状态", note_id)
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "音符编号 {} 已处于激活状态，不能重复分配", note_id)
            }
            Self::NoActiveVoicesToSteal { zone } => {
                write!(f, "{}已满载且没有可窃取的活动音符", zone.label_zh())
            }
            Self::InvalidRpnMessage { reason } => {
                write!(f, "无效的 RPN 消息：{}", reason)
            }
        }
    }
}

impl std::error::Error for MpeAllocatorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiCcTuple {
    pub channel: u8,
    pub controller: u8,
    pub value: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McmRpnMessage {
    pub manager_channel: u8,
    pub member_channel_count: u8,
}

impl McmRpnMessage {
    pub fn new(manager_channel: u8, member_channel_count: u8) -> Result<Self, MpeAllocatorError> {
        if manager_channel != LOWER_MASTER_CHANNEL && manager_channel != UPPER_MASTER_CHANNEL {
            return Err(MpeAllocatorError::InvalidRpnMessage {
                reason: "MCM 主通道必须为 1（下声区）或 16（上声区）",
            });
        }
        if member_channel_count > MAX_MEMBER_CHANNELS_PER_ZONE {
            return Err(MpeAllocatorError::MemberCountOutOfRange {
                zone: if manager_channel == LOWER_MASTER_CHANNEL {
                    MpeZone::Lower
                } else {
                    MpeZone::Upper
                },
                count: member_channel_count,
                max_allowed: MAX_MEMBER_CHANNELS_PER_ZONE,
            });
        }
        Ok(Self {
            manager_channel,
            member_channel_count,
        })
    }

    pub fn zone(self) -> MpeZone {
        if self.manager_channel == LOWER_MASTER_CHANNEL {
            MpeZone::Lower
        } else {
            MpeZone::Upper
        }
    }

    pub fn to_cc_tuples(self) -> [MidiCcTuple; 4] {
        [
            MidiCcTuple {
                channel: self.manager_channel,
                controller: CC_RPN_MSB,
                value: RPN_MCM_MSB,
            },
            MidiCcTuple {
                channel: self.manager_channel,
                controller: CC_RPN_LSB,
                value: RPN_MCM_LSB,
            },
            MidiCcTuple {
                channel: self.manager_channel,
                controller: CC_DATA_ENTRY_MSB,
                value: self.member_channel_count,
            },
            MidiCcTuple {
                channel: self.manager_channel,
                controller: CC_DATA_ENTRY_LSB,
                value: 0,
            },
        ]
    }

    pub fn from_cc_tuples(tuples: &[MidiCcTuple; 4]) -> Result<Self, MpeAllocatorError> {
        let ch = tuples[0].channel;
        if tuples.iter().any(|item| item.channel != ch) {
            return Err(MpeAllocatorError::InvalidRpnMessage {
                reason: "MCM 四条控制消息必须位于同一主通道",
            });
        }
        if tuples[0].controller != CC_RPN_MSB || tuples[0].value != RPN_MCM_MSB {
            return Err(MpeAllocatorError::InvalidRpnMessage {
                reason: "MCM RPN MSB 必须为 CC101=0",
            });
        }
        if tuples[1].controller != CC_RPN_LSB || tuples[1].value != RPN_MCM_LSB {
            return Err(MpeAllocatorError::InvalidRpnMessage {
                reason: "MCM RPN LSB 必须为 CC100=6",
            });
        }
        if tuples[2].controller != CC_DATA_ENTRY_MSB {
            return Err(MpeAllocatorError::InvalidRpnMessage {
                reason: "MCM 成员通道数必须通过 CC6 下发",
            });
        }
        if tuples[3].controller != CC_DATA_ENTRY_LSB || tuples[3].value != 0 {
            return Err(MpeAllocatorError::InvalidRpnMessage {
                reason: "MCM Data Entry LSB 必须为 CC38=0",
            });
        }
        Self::new(ch, tuples[2].value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchBendRangeRpnMessage {
    pub channel: u8,
    pub semitones: u8,
    pub cents: u8,
}

impl PitchBendRangeRpnMessage {
    pub fn new(channel: u8, semitones: u8, cents: u8) -> Result<Self, MpeAllocatorError> {
        validate_channel(channel)?;
        validate_pitch_bend_range(semitones)?;
        if cents > MIDI_DATA_MAX {
            return Err(MpeAllocatorError::InvalidMidiData {
                field: "弯音音分微调",
                value: cents,
            });
        }
        Ok(Self {
            channel,
            semitones,
            cents,
        })
    }

    pub fn to_cc_tuples(self) -> [MidiCcTuple; 4] {
        [
            MidiCcTuple {
                channel: self.channel,
                controller: CC_RPN_MSB,
                value: RPN_PITCH_BEND_MSB,
            },
            MidiCcTuple {
                channel: self.channel,
                controller: CC_RPN_LSB,
                value: RPN_PITCH_BEND_LSB,
            },
            MidiCcTuple {
                channel: self.channel,
                controller: CC_DATA_ENTRY_MSB,
                value: self.semitones,
            },
            MidiCcTuple {
                channel: self.channel,
                controller: CC_DATA_ENTRY_LSB,
                value: self.cents,
            },
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeZoneLayout {
    pub lower_members: u8,
    pub upper_members: u8,
    pub lower_member_pitch_bend_range: u8,
    pub upper_member_pitch_bend_range: u8,
    pub lower_master_pitch_bend_range: u8,
    pub upper_master_pitch_bend_range: u8,
}

impl Default for MpeZoneLayout {
    fn default() -> Self {
        Self {
            lower_members: MAX_COMBINED_MEMBER_CHANNELS,
            upper_members: 0,
            lower_member_pitch_bend_range: DEFAULT_MEMBER_PITCH_BEND_RANGE,
            upper_member_pitch_bend_range: DEFAULT_MEMBER_PITCH_BEND_RANGE,
            lower_master_pitch_bend_range: DEFAULT_MASTER_PITCH_BEND_RANGE,
            upper_master_pitch_bend_range: DEFAULT_MASTER_PITCH_BEND_RANGE,
        }
    }
}

impl MpeZoneLayout {
    pub fn new(lower_members: u8, upper_members: u8) -> Result<Self, MpeAllocatorError> {
        let layout = Self {
            lower_members,
            upper_members,
            lower_member_pitch_bend_range: DEFAULT_MEMBER_PITCH_BEND_RANGE,
            upper_member_pitch_bend_range: DEFAULT_MEMBER_PITCH_BEND_RANGE,
            lower_master_pitch_bend_range: DEFAULT_MASTER_PITCH_BEND_RANGE,
            upper_master_pitch_bend_range: DEFAULT_MASTER_PITCH_BEND_RANGE,
        };
        layout.validate()?;
        Ok(layout)
    }

    pub fn from_mcm_messages(messages: &[McmRpnMessage]) -> Result<Self, MpeAllocatorError> {
        let mut lower_members = 0_u8;
        let mut upper_members = 0_u8;
        for msg in messages {
            match msg.zone() {
                MpeZone::Lower => lower_members = msg.member_channel_count,
                MpeZone::Upper => upper_members = msg.member_channel_count,
            }
        }
        Self::new(lower_members, upper_members)
    }

    pub fn with_pitch_bend_ranges(
        mut self,
        lower_member_range: u8,
        upper_member_range: u8,
        lower_master_range: u8,
        upper_master_range: u8,
    ) -> Result<Self, MpeAllocatorError> {
        self.lower_member_pitch_bend_range = lower_member_range;
        self.upper_member_pitch_bend_range = upper_member_range;
        self.lower_master_pitch_bend_range = lower_master_range;
        self.upper_master_pitch_bend_range = upper_master_range;
        self.validate()?;
        Ok(self)
    }

    pub fn validate(&self) -> Result<(), MpeAllocatorError> {
        if self.lower_members > MAX_MEMBER_CHANNELS_PER_ZONE {
            return Err(MpeAllocatorError::MemberCountOutOfRange {
                zone: MpeZone::Lower,
                count: self.lower_members,
                max_allowed: MAX_MEMBER_CHANNELS_PER_ZONE,
            });
        }
        if self.upper_members > MAX_MEMBER_CHANNELS_PER_ZONE {
            return Err(MpeAllocatorError::MemberCountOutOfRange {
                zone: MpeZone::Upper,
                count: self.upper_members,
                max_allowed: MAX_MEMBER_CHANNELS_PER_ZONE,
            });
        }
        if self.lower_members > 0
            && self.upper_members > 0
            && self.lower_members.saturating_add(self.upper_members) > MAX_COMBINED_MEMBER_CHANNELS
        {
            return Err(MpeAllocatorError::ZonesOverlap {
                lower_members: self.lower_members,
                upper_members: self.upper_members,
            });
        }
        validate_pitch_bend_range(self.lower_member_pitch_bend_range)?;
        validate_pitch_bend_range(self.upper_member_pitch_bend_range)?;
        validate_pitch_bend_range(self.lower_master_pitch_bend_range)?;
        validate_pitch_bend_range(self.upper_master_pitch_bend_range)?;
        let mut occupied = BTreeSet::new();
        if self.lower_members > 0 {
            occupied.insert(LOWER_MASTER_CHANNEL);
            for ch in self.member_channels(MpeZone::Lower) {
                if !occupied.insert(ch) {
                    return Err(MpeAllocatorError::ZonesOverlap {
                        lower_members: self.lower_members,
                        upper_members: self.upper_members,
                    });
                }
            }
        }
        if self.upper_members > 0 {
            if !occupied.insert(UPPER_MASTER_CHANNEL) {
                return Err(MpeAllocatorError::ZonesOverlap {
                    lower_members: self.lower_members,
                    upper_members: self.upper_members,
                });
            }
            for ch in self.member_channels(MpeZone::Upper) {
                if !occupied.insert(ch) {
                    return Err(MpeAllocatorError::ZonesOverlap {
                        lower_members: self.lower_members,
                        upper_members: self.upper_members,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn is_zone_enabled(&self, zone: MpeZone) -> bool {
        match zone {
            MpeZone::Lower => self.lower_members > 0,
            MpeZone::Upper => self.upper_members > 0,
        }
    }

    pub fn member_range(&self, zone: MpeZone) -> Option<(u8, u8)> {
        match zone {
            MpeZone::Lower if self.lower_members > 0 => {
                let start = LOWER_MASTER_CHANNEL.saturating_add(1);
                let end = LOWER_MASTER_CHANNEL.saturating_add(self.lower_members);
                Some((start, end))
            }
            MpeZone::Upper if self.upper_members > 0 => {
                let start = UPPER_MASTER_CHANNEL.saturating_sub(self.upper_members);
                let end = UPPER_MASTER_CHANNEL.saturating_sub(1);
                Some((start, end))
            }
            _ => None,
        }
    }

    pub fn member_channels(&self, zone: MpeZone) -> Vec<u8> {
        match self.member_range(zone) {
            Some((start, end)) => (start..=end).collect(),
            None => Vec::new(),
        }
    }

    pub fn contains_member_channel(&self, zone: MpeZone, channel: u8) -> bool {
        match self.member_range(zone) {
            Some((start, end)) => channel >= start && channel <= end,
            None => false,
        }
    }

    pub fn classify_channel(&self, channel: u8) -> Option<(MpeZone, bool)> {
        if !(LOWER_MASTER_CHANNEL..=UPPER_MASTER_CHANNEL).contains(&channel) {
            return None;
        }
        if self.lower_members > 0 && channel == LOWER_MASTER_CHANNEL {
            return Some((MpeZone::Lower, true));
        }
        if self.upper_members > 0 && channel == UPPER_MASTER_CHANNEL {
            return Some((MpeZone::Upper, true));
        }
        if self.contains_member_channel(MpeZone::Lower, channel) {
            return Some((MpeZone::Lower, false));
        }
        if self.contains_member_channel(MpeZone::Upper, channel) {
            return Some((MpeZone::Upper, false));
        }
        None
    }

    pub fn to_mcm_messages(&self) -> Vec<McmRpnMessage> {
        let mut out = Vec::with_capacity(2);
        if let Ok(msg) = McmRpnMessage::new(LOWER_MASTER_CHANNEL, self.lower_members) {
            out.push(msg);
        }
        if let Ok(msg) = McmRpnMessage::new(UPPER_MASTER_CHANNEL, self.upper_members) {
            out.push(msg);
        }
        out
    }

    pub fn member_pitch_bend_range(&self, zone: MpeZone) -> u8 {
        match zone {
            MpeZone::Lower => self.lower_member_pitch_bend_range,
            MpeZone::Upper => self.upper_member_pitch_bend_range,
        }
    }

    pub fn master_pitch_bend_range(&self, zone: MpeZone) -> u8 {
        match zone {
            MpeZone::Lower => self.lower_master_pitch_bend_range,
            MpeZone::Upper => self.upper_master_pitch_bend_range,
        }
    }

    pub fn semitones_to_pitch_bend_14bit(
        &self,
        zone: MpeZone,
        semitones: f32,
    ) -> Result<u16, MpeAllocatorError> {
        let range = self.member_pitch_bend_range(zone);
        if !semitones.is_finite() {
            return Err(MpeAllocatorError::PitchBendOutOfRange { semitones, range });
        }
        if range == 0 {
            if semitones.abs() > f32::EPSILON {
                return Err(MpeAllocatorError::PitchBendOutOfRange { semitones, range });
            }
            return Ok(PITCH_BEND_CENTER);
        }
        let max_semitones = f32::from(range);
        if semitones < -max_semitones || semitones > max_semitones {
            return Err(MpeAllocatorError::PitchBendOutOfRange { semitones, range });
        }
        let normalized = semitones / max_semitones;
        let scaled = if normalized >= 0.0 {
            f32::from(PITCH_BEND_CENTER)
                + normalized * f32::from(PITCH_BEND_MAX - PITCH_BEND_CENTER)
        } else {
            f32::from(PITCH_BEND_CENTER) + normalized * f32::from(PITCH_BEND_CENTER)
        };
        let rounded = scaled.round().clamp(0.0, f32::from(PITCH_BEND_MAX));
        Ok(rounded as u16)
    }

    pub fn pitch_bend_14bit_to_semitones(
        &self,
        zone: MpeZone,
        raw: u16,
    ) -> Result<f32, MpeAllocatorError> {
        validate_pitch_bend_raw(raw)?;
        let range = f32::from(self.member_pitch_bend_range(zone));
        if raw >= PITCH_BEND_CENTER {
            let offset = f32::from(raw - PITCH_BEND_CENTER);
            let span = f32::from(PITCH_BEND_MAX - PITCH_BEND_CENTER);
            Ok((offset / span) * range)
        } else {
            let offset = f32::from(PITCH_BEND_CENTER - raw);
            let span = f32::from(PITCH_BEND_CENTER);
            Ok(-(offset / span) * range)
        }
    }

    pub fn master_pitch_bend_14bit_to_semitones(
        &self,
        zone: MpeZone,
        raw: u16,
    ) -> Result<f32, MpeAllocatorError> {
        validate_pitch_bend_raw(raw)?;
        let range = f32::from(self.master_pitch_bend_range(zone));
        if raw >= PITCH_BEND_CENTER {
            let offset = f32::from(raw - PITCH_BEND_CENTER);
            let span = f32::from(PITCH_BEND_MAX - PITCH_BEND_CENTER);
            Ok((offset / span) * range)
        } else {
            let offset = f32::from(PITCH_BEND_CENTER - raw);
            let span = f32::from(PITCH_BEND_CENTER);
            Ok(-(offset / span) * range)
        }
    }

    pub fn pitch_bend_rpn_messages(&self) -> Vec<PitchBendRangeRpnMessage> {
        let mut messages = Vec::new();
        for zone in [MpeZone::Lower, MpeZone::Upper] {
            if !self.is_zone_enabled(zone) {
                continue;
            }
            if let Ok(master_msg) = PitchBendRangeRpnMessage::new(
                zone.master_channel(),
                self.master_pitch_bend_range(zone),
                0,
            ) {
                messages.push(master_msg);
            }
            let member_range = self.member_pitch_bend_range(zone);
            for ch in self.member_channels(zone) {
                if let Ok(member_msg) = PitchBendRangeRpnMessage::new(ch, member_range, 0) {
                    messages.push(member_msg);
                }
            }
        }
        messages
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteExpressionState {
    pub pitch_bend_raw: u16,
    pub pitch_bend_semitones: f32,
    pub slide_cc74: u8,
    pub sustain_held: bool,
    pub pressure: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AllocatedVoice {
    pub note_id: u64,
    pub zone: MpeZone,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub started_seq: u64,
    pub sustaining_after_note_off: bool,
    pub expression: NoteExpressionState,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AllocationOutcome {
    pub voice: AllocatedVoice,
    pub stolen_voice: Option<AllocatedVoice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReleaseOutcome {
    pub released_note_id: u64,
    pub channel: u8,
    pub deferred_by_sustain: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ChannelSlot {
    channel: u8,
    active_note_id: Option<u64>,
    last_released_seq: u64,
    pitch_bend_raw: u16,
    slide_cc74: u8,
    sustain_down: bool,
    pressure: u8,
}

impl ChannelSlot {
    fn new(channel: u8) -> Self {
        Self {
            channel,
            active_note_id: None,
            last_released_seq: 0,
            pitch_bend_raw: PITCH_BEND_CENTER,
            slide_cc74: DEFAULT_SLIDE_CC74,
            sustain_down: false,
            pressure: 0,
        }
    }

    fn reset_expression(&mut self) {
        self.pitch_bend_raw = PITCH_BEND_CENTER;
        self.slide_cc74 = DEFAULT_SLIDE_CC74;
        self.pressure = 0;
    }
}

#[derive(Debug, Clone)]
pub struct MpeZoneAllocator {
    layout: MpeZoneLayout,
    allocation_policy: ChannelAllocationPolicy,
    steal_policy: VoiceStealPolicy,
    slots_by_zone: BTreeMap<MpeZone, BTreeMap<u8, ChannelSlot>>,
    active_voices: BTreeMap<u64, AllocatedVoice>,
    round_robin_cursor: BTreeMap<MpeZone, usize>,
    zone_sustain_pedal: BTreeMap<MpeZone, bool>,
    zone_master_pitch_bend: BTreeMap<MpeZone, u16>,
    sequence: u64,
}

impl MpeZoneAllocator {
    pub fn new(
        layout: MpeZoneLayout,
        allocation_policy: ChannelAllocationPolicy,
        steal_policy: VoiceStealPolicy,
    ) -> Result<Self, MpeAllocatorError> {
        layout.validate()?;
        let mut slots_by_zone = BTreeMap::new();
        let mut round_robin_cursor = BTreeMap::new();
        let mut zone_sustain_pedal = BTreeMap::new();
        let mut zone_master_pitch_bend = BTreeMap::new();
        for zone in [MpeZone::Lower, MpeZone::Upper] {
            let mut zone_slots = BTreeMap::new();
            for ch in layout.member_channels(zone) {
                zone_slots.insert(ch, ChannelSlot::new(ch));
            }
            slots_by_zone.insert(zone, zone_slots);
            round_robin_cursor.insert(zone, 0);
            zone_sustain_pedal.insert(zone, false);
            zone_master_pitch_bend.insert(zone, PITCH_BEND_CENTER);
        }
        Ok(Self {
            layout,
            allocation_policy,
            steal_policy,
            slots_by_zone,
            active_voices: BTreeMap::new(),
            round_robin_cursor,
            zone_sustain_pedal,
            zone_master_pitch_bend,
            sequence: 0,
        })
    }

    pub fn layout(&self) -> &MpeZoneLayout {
        &self.layout
    }

    pub fn allocation_policy(&self) -> ChannelAllocationPolicy {
        self.allocation_policy
    }

    pub fn steal_policy(&self) -> VoiceStealPolicy {
        self.steal_policy
    }

    pub fn reconfigure_layout(
        &mut self,
        new_layout: MpeZoneLayout,
    ) -> Result<(), MpeAllocatorError> {
        let replacement = Self::new(new_layout, self.allocation_policy, self.steal_policy)?;
        *self = replacement;
        Ok(())
    }

    pub fn active_voice(&self, note_id: u64) -> Option<&AllocatedVoice> {
        self.active_voices.get(&note_id)
    }

    pub fn active_voice_count(&self, zone: MpeZone) -> usize {
        self.active_voices
            .values()
            .filter(|voice| voice.zone == zone)
            .count()
    }

    pub fn free_channel_count(&self, zone: MpeZone) -> usize {
        match self.slots_by_zone.get(&zone) {
            Some(slots) => slots
                .values()
                .filter(|slot| slot.active_note_id.is_none())
                .count(),
            None => 0,
        }
    }

    pub fn allocate_note(
        &mut self,
        zone: MpeZone,
        note_id: u64,
        pitch: u8,
        velocity: u8,
    ) -> Result<AllocationOutcome, MpeAllocatorError> {
        if !self.layout.is_zone_enabled(zone) {
            return Err(MpeAllocatorError::ZoneDisabled { zone });
        }
        validate_midi_data("音符音高", pitch)?;
        validate_midi_data("音符力度", velocity)?;
        if self.active_voices.contains_key(&note_id) {
            return Err(MpeAllocatorError::DuplicateNoteId { note_id });
        }

        let selected_free = self.select_free_channel(zone);
        let (channel, stolen_voice) = match selected_free {
            Some(ch) => (ch, None),
            None => {
                let victim = self.select_voice_to_steal(zone, pitch)?;
                self.active_voices.remove(&victim.note_id);
                (victim.channel, Some(victim))
            }
        };

        self.sequence = self.sequence.saturating_add(1);
        let seq = self.sequence;
        let zone_sustain = *self.zone_sustain_pedal.get(&zone).unwrap_or(&false);

        let expression = match self
            .slots_by_zone
            .get_mut(&zone)
            .and_then(|slots| slots.get_mut(&channel))
        {
            Some(slot) => {
                slot.active_note_id = Some(note_id);
                slot.reset_expression();
                NoteExpressionState {
                    pitch_bend_raw: slot.pitch_bend_raw,
                    pitch_bend_semitones: 0.0,
                    slide_cc74: slot.slide_cc74,
                    sustain_held: slot.sustain_down || zone_sustain,
                    pressure: slot.pressure,
                }
            }
            None => return Err(MpeAllocatorError::ChannelNotInZone { zone, channel }),
        };

        let voice = AllocatedVoice {
            note_id,
            zone,
            channel,
            pitch,
            velocity,
            started_seq: seq,
            sustaining_after_note_off: false,
            expression,
        };
        self.active_voices.insert(note_id, voice);
        Ok(AllocationOutcome {
            voice,
            stolen_voice,
        })
    }

    pub fn release_note(&mut self, note_id: u64) -> Result<ReleaseOutcome, MpeAllocatorError> {
        let voice = *self
            .active_voices
            .get(&note_id)
            .ok_or(MpeAllocatorError::NoteNotActive { note_id })?;
        let zone_sustain = *self.zone_sustain_pedal.get(&voice.zone).unwrap_or(&false);
        let member_sustain = self
            .slots_by_zone
            .get(&voice.zone)
            .and_then(|slots| slots.get(&voice.channel))
            .map(|slot| slot.sustain_down)
            .unwrap_or(false);

        if member_sustain || zone_sustain {
            if let Some(active) = self.active_voices.get_mut(&note_id) {
                active.sustaining_after_note_off = true;
                active.expression.sustain_held = true;
            }
            return Ok(ReleaseOutcome {
                released_note_id: note_id,
                channel: voice.channel,
                deferred_by_sustain: true,
            });
        }

        self.finalize_release(note_id, voice.zone, voice.channel);
        Ok(ReleaseOutcome {
            released_note_id: note_id,
            channel: voice.channel,
            deferred_by_sustain: false,
        })
    }

    pub fn set_member_pitch_bend_raw(
        &mut self,
        zone: MpeZone,
        channel: u8,
        raw: u16,
    ) -> Result<(), MpeAllocatorError> {
        self.ensure_member_channel(zone, channel)?;
        let semitones = self.layout.pitch_bend_14bit_to_semitones(zone, raw)?;
        let active_note_id = match self
            .slots_by_zone
            .get_mut(&zone)
            .and_then(|slots| slots.get_mut(&channel))
        {
            Some(slot) => {
                slot.pitch_bend_raw = raw;
                slot.active_note_id
            }
            None => return Err(MpeAllocatorError::ChannelNotInZone { zone, channel }),
        };
        if let Some(note_id) = active_note_id
            && let Some(voice) = self.active_voices.get_mut(&note_id)
        {
            voice.expression.pitch_bend_raw = raw;
            voice.expression.pitch_bend_semitones = semitones;
        }
        Ok(())
    }

    pub fn set_member_pitch_bend_semitones(
        &mut self,
        zone: MpeZone,
        channel: u8,
        semitones: f32,
    ) -> Result<u16, MpeAllocatorError> {
        self.ensure_member_channel(zone, channel)?;
        let raw = self.layout.semitones_to_pitch_bend_14bit(zone, semitones)?;
        self.set_member_pitch_bend_raw(zone, channel, raw)?;
        Ok(raw)
    }

    pub fn set_member_slide_cc74(
        &mut self,
        zone: MpeZone,
        channel: u8,
        value: u8,
    ) -> Result<(), MpeAllocatorError> {
        self.ensure_member_channel(zone, channel)?;
        validate_midi_data("CC74 音色滑移", value)?;
        let active_note_id = match self
            .slots_by_zone
            .get_mut(&zone)
            .and_then(|slots| slots.get_mut(&channel))
        {
            Some(slot) => {
                slot.slide_cc74 = value;
                slot.active_note_id
            }
            None => return Err(MpeAllocatorError::ChannelNotInZone { zone, channel }),
        };
        if let Some(note_id) = active_note_id
            && let Some(voice) = self.active_voices.get_mut(&note_id)
        {
            voice.expression.slide_cc74 = value;
        }
        Ok(())
    }

    pub fn set_member_pressure(
        &mut self,
        zone: MpeZone,
        channel: u8,
        value: u8,
    ) -> Result<(), MpeAllocatorError> {
        self.ensure_member_channel(zone, channel)?;
        validate_midi_data("通道触后压力", value)?;
        let active_note_id = match self
            .slots_by_zone
            .get_mut(&zone)
            .and_then(|slots| slots.get_mut(&channel))
        {
            Some(slot) => {
                slot.pressure = value;
                slot.active_note_id
            }
            None => return Err(MpeAllocatorError::ChannelNotInZone { zone, channel }),
        };
        if let Some(note_id) = active_note_id
            && let Some(voice) = self.active_voices.get_mut(&note_id)
        {
            voice.expression.pressure = value;
        }
        Ok(())
    }

    pub fn set_member_sustain_pedal(
        &mut self,
        zone: MpeZone,
        channel: u8,
        value: u8,
    ) -> Result<Vec<ReleaseOutcome>, MpeAllocatorError> {
        self.ensure_member_channel(zone, channel)?;
        validate_midi_data("延音踏板", value)?;
        let is_down = value >= SUSTAIN_THRESHOLD;
        let zone_sustain = *self.zone_sustain_pedal.get(&zone).unwrap_or(&false);
        let active_note_id = match self
            .slots_by_zone
            .get_mut(&zone)
            .and_then(|slots| slots.get_mut(&channel))
        {
            Some(slot) => {
                slot.sustain_down = is_down;
                slot.active_note_id
            }
            None => return Err(MpeAllocatorError::ChannelNotInZone { zone, channel }),
        };

        let mut released = Vec::new();
        if let Some(note_id) = active_note_id {
            let effective_sustain = is_down || zone_sustain;
            let should_finalize = match self.active_voices.get_mut(&note_id) {
                Some(voice) => {
                    voice.expression.sustain_held = effective_sustain;
                    !effective_sustain && voice.sustaining_after_note_off
                }
                None => false,
            };
            if should_finalize {
                self.finalize_release(note_id, zone, channel);
                released.push(ReleaseOutcome {
                    released_note_id: note_id,
                    channel,
                    deferred_by_sustain: false,
                });
            }
        }
        Ok(released)
    }

    pub fn set_zone_sustain_pedal(
        &mut self,
        zone: MpeZone,
        value: u8,
    ) -> Result<Vec<ReleaseOutcome>, MpeAllocatorError> {
        if !self.layout.is_zone_enabled(zone) {
            return Err(MpeAllocatorError::ZoneDisabled { zone });
        }
        validate_midi_data("声区延音踏板", value)?;
        let is_down = value >= SUSTAIN_THRESHOLD;
        self.zone_sustain_pedal.insert(zone, is_down);

        let mut to_release = Vec::new();
        let member_sustain_map: BTreeMap<u8, bool> = self
            .slots_by_zone
            .get(&zone)
            .map(|slots| {
                slots
                    .iter()
                    .map(|(ch, slot)| (*ch, slot.sustain_down))
                    .collect()
            })
            .unwrap_or_default();

        for voice in self.active_voices.values_mut() {
            if voice.zone != zone {
                continue;
            }
            let member_down = *member_sustain_map.get(&voice.channel).unwrap_or(&false);
            let effective_sustain = is_down || member_down;
            voice.expression.sustain_held = effective_sustain;
            if !effective_sustain && voice.sustaining_after_note_off {
                to_release.push((voice.note_id, voice.channel));
            }
        }

        let mut outcomes = Vec::with_capacity(to_release.len());
        for (note_id, channel) in to_release {
            self.finalize_release(note_id, zone, channel);
            outcomes.push(ReleaseOutcome {
                released_note_id: note_id,
                channel,
                deferred_by_sustain: false,
            });
        }
        Ok(outcomes)
    }

    pub fn set_zone_master_pitch_bend_raw(
        &mut self,
        zone: MpeZone,
        raw: u16,
    ) -> Result<(), MpeAllocatorError> {
        if !self.layout.is_zone_enabled(zone) {
            return Err(MpeAllocatorError::ZoneDisabled { zone });
        }
        validate_pitch_bend_raw(raw)?;
        self.zone_master_pitch_bend.insert(zone, raw);
        Ok(())
    }

    pub fn member_expression_snapshot(
        &self,
        zone: MpeZone,
        channel: u8,
    ) -> Result<NoteExpressionState, MpeAllocatorError> {
        self.ensure_member_channel(zone, channel)?;
        let slot = self
            .slots_by_zone
            .get(&zone)
            .and_then(|slots| slots.get(&channel))
            .ok_or(MpeAllocatorError::ChannelNotInZone { zone, channel })?;
        let zone_sustain = *self.zone_sustain_pedal.get(&zone).unwrap_or(&false);
        let pitch_bend_semitones = self
            .layout
            .pitch_bend_14bit_to_semitones(zone, slot.pitch_bend_raw)?;
        Ok(NoteExpressionState {
            pitch_bend_raw: slot.pitch_bend_raw,
            pitch_bend_semitones,
            slide_cc74: slot.slide_cc74,
            sustain_held: slot.sustain_down || zone_sustain,
            pressure: slot.pressure,
        })
    }

    pub fn effective_pitch_bend_semitones(
        &self,
        zone: MpeZone,
        channel: u8,
    ) -> Result<f32, MpeAllocatorError> {
        self.ensure_member_channel(zone, channel)?;
        let slot = self
            .slots_by_zone
            .get(&zone)
            .and_then(|slots| slots.get(&channel))
            .ok_or(MpeAllocatorError::ChannelNotInZone { zone, channel })?;
        let member_semis = self
            .layout
            .pitch_bend_14bit_to_semitones(zone, slot.pitch_bend_raw)?;
        let master_raw = *self
            .zone_master_pitch_bend
            .get(&zone)
            .unwrap_or(&PITCH_BEND_CENTER);
        let master_semis = self
            .layout
            .master_pitch_bend_14bit_to_semitones(zone, master_raw)?;
        Ok(member_semis + master_semis)
    }

    fn ensure_member_channel(&self, zone: MpeZone, channel: u8) -> Result<(), MpeAllocatorError> {
        validate_channel(channel)?;
        if !self.layout.is_zone_enabled(zone) {
            return Err(MpeAllocatorError::ZoneDisabled { zone });
        }
        if !self.layout.contains_member_channel(zone, channel) {
            return Err(MpeAllocatorError::ChannelNotInZone { zone, channel });
        }
        Ok(())
    }

    fn select_free_channel(&mut self, zone: MpeZone) -> Option<u8> {
        let slots = self.slots_by_zone.get(&zone)?;
        let channels: Vec<u8> = slots.keys().copied().collect();
        if channels.is_empty() {
            return None;
        }
        match self.allocation_policy {
            ChannelAllocationPolicy::RoundRobin => {
                let len = channels.len();
                let start = *self.round_robin_cursor.get(&zone).unwrap_or(&0) % len;
                for offset in 0..len {
                    let idx = (start + offset) % len;
                    let ch = channels[idx];
                    if let Some(slot) = slots.get(&ch)
                        && slot.active_note_id.is_none()
                    {
                        self.round_robin_cursor.insert(zone, (idx + 1) % len);
                        return Some(ch);
                    }
                }
                None
            }
            ChannelAllocationPolicy::LeastRecentlyReleased => {
                let mut best: Option<(u64, u8)> = None;
                for slot in slots.values() {
                    if slot.active_note_id.is_some() {
                        continue;
                    }
                    let candidate = (slot.last_released_seq, slot.channel);
                    match best {
                        None => best = Some(candidate),
                        Some(current) if candidate < current => best = Some(candidate),
                        Some(_) => {}
                    }
                }
                best.map(|(_, ch)| ch)
            }
        }
    }

    fn select_voice_to_steal(
        &self,
        zone: MpeZone,
        incoming_pitch: u8,
    ) -> Result<AllocatedVoice, MpeAllocatorError> {
        let candidates: Vec<AllocatedVoice> = self
            .active_voices
            .values()
            .filter(|voice| voice.zone == zone)
            .copied()
            .collect();
        if candidates.is_empty() {
            return Err(MpeAllocatorError::NoActiveVoicesToSteal { zone });
        }
        let chosen = match self.steal_policy {
            VoiceStealPolicy::Oldest => candidates
                .iter()
                .min_by_key(|voice| (voice.started_seq, voice.channel))
                .copied(),
            VoiceStealPolicy::Quietest => candidates
                .iter()
                .min_by_key(|voice| (voice.velocity, voice.started_seq, voice.channel))
                .copied(),
            VoiceStealPolicy::SamePitch => candidates
                .iter()
                .filter(|voice| voice.pitch == incoming_pitch)
                .min_by_key(|voice| (voice.started_seq, voice.channel))
                .copied()
                .or_else(|| {
                    candidates
                        .iter()
                        .min_by_key(|voice| (voice.started_seq, voice.channel))
                        .copied()
                }),
        };
        chosen.ok_or(MpeAllocatorError::NoActiveVoicesToSteal { zone })
    }

    fn finalize_release(&mut self, note_id: u64, zone: MpeZone, channel: u8) {
        self.active_voices.remove(&note_id);
        self.sequence = self.sequence.saturating_add(1);
        let seq = self.sequence;
        if let Some(slot) = self
            .slots_by_zone
            .get_mut(&zone)
            .and_then(|slots| slots.get_mut(&channel))
        {
            slot.active_note_id = None;
            slot.last_released_seq = seq;
            slot.reset_expression();
        }
    }
}

fn validate_channel(channel: u8) -> Result<(), MpeAllocatorError> {
    if !(LOWER_MASTER_CHANNEL..=UPPER_MASTER_CHANNEL).contains(&channel) {
        return Err(MpeAllocatorError::InvalidChannel { channel });
    }
    Ok(())
}

fn validate_pitch_bend_range(semitones: u8) -> Result<(), MpeAllocatorError> {
    if semitones > MAX_PITCH_BEND_RANGE {
        return Err(MpeAllocatorError::PitchBendRangeOutOfRange {
            semitones,
            max_allowed: MAX_PITCH_BEND_RANGE,
        });
    }
    Ok(())
}

fn validate_pitch_bend_raw(value: u16) -> Result<(), MpeAllocatorError> {
    if value > PITCH_BEND_MAX {
        return Err(MpeAllocatorError::InvalidPitchBendRaw { value });
    }
    Ok(())
}

fn validate_midi_data(field: &'static str, value: u8) -> Result<(), MpeAllocatorError> {
    if value > MIDI_DATA_MAX {
        return Err(MpeAllocatorError::InvalidMidiData { field, value });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
