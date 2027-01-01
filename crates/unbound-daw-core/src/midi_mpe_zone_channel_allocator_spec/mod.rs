use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIDI_CHANNEL_MIN: u8 = 1;
const MIDI_CHANNEL_MAX: u8 = 16;
const LOWER_MASTER_CHANNEL: u8 = 1;
const UPPER_MASTER_CHANNEL: u8 = 16;
const MAX_MEMBER_CHANNELS: u8 = 15;
const MAX_DUAL_ZONE_MEMBER_SUM: u8 = 14;
const MCM_RPN_MSB: u8 = 0x00;
const MCM_RPN_LSB: u8 = 0x06;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_MAX: u16 = 16383;
const DEFAULT_MASTER_PITCH_BEND_RANGE: f32 = 2.0;
const DEFAULT_MEMBER_PITCH_BEND_RANGE: f32 = 48.0;
const MAX_PITCH_BEND_RANGE_SEMITONES: f32 = 96.0;
const TIMBRE_CENTER: u8 = 64;
const SUSTAIN_THRESHOLD: u8 = 64;
const MIDI_DATA_MAX: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

impl MpeZoneKind {
    pub fn master_channel(&self) -> u8 {
        match self {
            Self::Lower => LOWER_MASTER_CHANNEL,
            Self::Upper => UPPER_MASTER_CHANNEL,
        }
    }

    pub fn opposite(&self) -> Self {
        match self {
            Self::Lower => Self::Upper,
            Self::Upper => Self::Lower,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Lower => "下区",
            Self::Upper => "上区",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelRole {
    Master,
    Member,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeError {
    InvalidChannel { channel: u8 },
    InvalidMcmMasterChannel { channel: u8 },
    InvalidMcmRpn { msb: u8, lsb: u8 },
    InvalidMemberCount { count: u8 },
    ZoneInactive { zone: MpeZoneKind },
    ChannelNotInZone { zone: MpeZoneKind, channel: u8 },
    InvalidMidiDataByte { field: &'static str, value: u8 },
    ZeroVelocityNoteOn,
    InvalidPitchBendRaw { raw: u16 },
    InvalidPitchBendRange,
    InvalidZoneLayout { detail: String },
}

impl fmt::Display for MpeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(
                    f,
                    "无效的通道编号：{}，合法范围为 {} 至 {}",
                    channel, MIDI_CHANNEL_MIN, MIDI_CHANNEL_MAX
                )
            }
            Self::InvalidMcmMasterChannel { channel } => {
                write!(
                    f,
                    "无效的配区主通道：{}，仅允许通道 1（下区）或通道 16（上区）",
                    channel
                )
            }
            Self::InvalidMcmRpn { msb, lsb } => {
                write!(
                    f,
                    "无效的配区注册参数编号：高字节 {}、低字节 {}，预期为 0 与 6",
                    msb, lsb
                )
            }
            Self::InvalidMemberCount { count } => {
                write!(
                    f,
                    "无效的成员通道数量：{}，合法范围为 0 至 {}",
                    count, MAX_MEMBER_CHANNELS
                )
            }
            Self::ZoneInactive { zone } => {
                write!(f, "{}当前未启用，无法执行声部或控制操作", zone.label_zh())
            }
            Self::ChannelNotInZone { zone, channel } => {
                write!(
                    f,
                    "通道 {} 不属于{}的成员通道范围",
                    channel,
                    zone.label_zh()
                )
            }
            Self::InvalidMidiDataByte { field, value } => {
                write!(
                    f,
                    "{}数值超出范围：{}，合法范围为 0 至 {}",
                    field, value, MIDI_DATA_MAX
                )
            }
            Self::ZeroVelocityNoteOn => {
                write!(f, "按下音符力度不能为 0，请改用松开音符或零力度转换接口")
            }
            Self::InvalidPitchBendRaw { raw } => {
                write!(
                    f,
                    "弯音原始值超出范围：{}，合法范围为 0 至 {}",
                    raw, PITCH_BEND_MAX
                )
            }
            Self::InvalidPitchBendRange => {
                write!(
                    f,
                    "弯音范围不合法，必须为有限数值且位于 0 至 {} 半音之间",
                    MAX_PITCH_BEND_RANGE_SEMITONES
                )
            }
            Self::InvalidZoneLayout { detail } => {
                write!(f, "分区通道布局非法：{}", detail)
            }
        }
    }
}

impl std::error::Error for MpeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McmMessage {
    pub master_channel: u8,
    pub rpn_msb: u8,
    pub rpn_lsb: u8,
    pub member_channel_count: u8,
}

impl McmMessage {
    pub fn new_lower(member_channel_count: u8) -> Result<Self, MpeError> {
        Self::from_rpn(
            LOWER_MASTER_CHANNEL,
            MCM_RPN_MSB,
            MCM_RPN_LSB,
            member_channel_count,
        )
    }

    pub fn new_upper(member_channel_count: u8) -> Result<Self, MpeError> {
        Self::from_rpn(
            UPPER_MASTER_CHANNEL,
            MCM_RPN_MSB,
            MCM_RPN_LSB,
            member_channel_count,
        )
    }

    pub fn from_rpn(
        master_channel: u8,
        rpn_msb: u8,
        rpn_lsb: u8,
        member_channel_count: u8,
    ) -> Result<Self, MpeError> {
        if !(MIDI_CHANNEL_MIN..=MIDI_CHANNEL_MAX).contains(&master_channel) {
            return Err(MpeError::InvalidChannel {
                channel: master_channel,
            });
        }
        if master_channel != LOWER_MASTER_CHANNEL && master_channel != UPPER_MASTER_CHANNEL {
            return Err(MpeError::InvalidMcmMasterChannel {
                channel: master_channel,
            });
        }
        if rpn_msb != MCM_RPN_MSB || rpn_lsb != MCM_RPN_LSB {
            return Err(MpeError::InvalidMcmRpn {
                msb: rpn_msb,
                lsb: rpn_lsb,
            });
        }
        if member_channel_count > MAX_MEMBER_CHANNELS {
            return Err(MpeError::InvalidMemberCount {
                count: member_channel_count,
            });
        }
        Ok(Self {
            master_channel,
            rpn_msb,
            rpn_lsb,
            member_channel_count,
        })
    }

    pub fn target_zone(&self) -> Result<MpeZoneKind, MpeError> {
        match self.master_channel {
            LOWER_MASTER_CHANNEL => Ok(MpeZoneKind::Lower),
            UPPER_MASTER_CHANNEL => Ok(MpeZoneKind::Upper),
            channel => Err(MpeError::InvalidMcmMasterChannel { channel }),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZoneConfig {
    pub zone: MpeZoneKind,
    pub member_count: u8,
    pub master_pitch_bend_range_semitones: f32,
    pub member_pitch_bend_range_semitones: f32,
}

impl ZoneConfig {
    pub fn new(zone: MpeZoneKind, member_count: u8) -> Result<Self, MpeError> {
        if member_count > MAX_MEMBER_CHANNELS {
            return Err(MpeError::InvalidMemberCount {
                count: member_count,
            });
        }
        Ok(Self {
            zone,
            member_count,
            master_pitch_bend_range_semitones: DEFAULT_MASTER_PITCH_BEND_RANGE,
            member_pitch_bend_range_semitones: DEFAULT_MEMBER_PITCH_BEND_RANGE,
        })
    }

    pub fn is_active(&self) -> bool {
        self.member_count > 0
    }

    pub fn master_channel(&self) -> u8 {
        self.zone.master_channel()
    }

    pub fn member_channels(&self) -> Vec<u8> {
        if self.member_count == 0 {
            return Vec::new();
        }
        match self.zone {
            MpeZoneKind::Lower => {
                let end = LOWER_MASTER_CHANNEL.saturating_add(self.member_count);
                (2..=end).collect()
            }
            MpeZoneKind::Upper => {
                let start = UPPER_MASTER_CHANNEL.saturating_sub(self.member_count);
                (start..=15).collect()
            }
        }
    }

    pub fn member_channel_set(&self) -> BTreeSet<u8> {
        self.member_channels().into_iter().collect()
    }

    pub fn occupied_channels(&self) -> BTreeSet<u8> {
        if !self.is_active() {
            return BTreeSet::new();
        }
        let mut channels = self.member_channel_set();
        channels.insert(self.master_channel());
        channels
    }

    pub fn contains_member(&self, channel: u8) -> bool {
        if self.member_count == 0 {
            return false;
        }
        match self.zone {
            MpeZoneKind::Lower => {
                let end = LOWER_MASTER_CHANNEL.saturating_add(self.member_count);
                (2..=end).contains(&channel)
            }
            MpeZoneKind::Upper => {
                let start = UPPER_MASTER_CHANNEL.saturating_sub(self.member_count);
                (start..=15).contains(&channel)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McmApplyOutcome {
    pub configured_zone: MpeZoneKind,
    pub new_member_count: u8,
    pub opposite_zone_trimmed: bool,
    pub opposite_previous_count: u8,
    pub opposite_new_count: u8,
    pub added_channels: BTreeSet<u8>,
    pub removed_channels: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeZoneLayout {
    pub lower: ZoneConfig,
    pub upper: ZoneConfig,
}

impl MpeZoneLayout {
    pub fn new_disabled() -> Self {
        Self {
            lower: ZoneConfig {
                zone: MpeZoneKind::Lower,
                member_count: 0,
                master_pitch_bend_range_semitones: DEFAULT_MASTER_PITCH_BEND_RANGE,
                member_pitch_bend_range_semitones: DEFAULT_MEMBER_PITCH_BEND_RANGE,
            },
            upper: ZoneConfig {
                zone: MpeZoneKind::Upper,
                member_count: 0,
                master_pitch_bend_range_semitones: DEFAULT_MASTER_PITCH_BEND_RANGE,
                member_pitch_bend_range_semitones: DEFAULT_MEMBER_PITCH_BEND_RANGE,
            },
        }
    }

    pub fn default_lower_full() -> Self {
        let mut layout = Self::new_disabled();
        layout.lower.member_count = MAX_MEMBER_CHANNELS;
        layout
    }

    pub fn zone_config(&self, zone: MpeZoneKind) -> &ZoneConfig {
        match zone {
            MpeZoneKind::Lower => &self.lower,
            MpeZoneKind::Upper => &self.upper,
        }
    }

    pub fn zone_config_mut(&mut self, zone: MpeZoneKind) -> &mut ZoneConfig {
        match zone {
            MpeZoneKind::Lower => &mut self.lower,
            MpeZoneKind::Upper => &mut self.upper,
        }
    }

    pub fn validate(&self) -> Result<(), MpeError> {
        if self.lower.zone != MpeZoneKind::Lower {
            return Err(MpeError::InvalidZoneLayout {
                detail: String::from("下区配置标识不匹配"),
            });
        }
        if self.upper.zone != MpeZoneKind::Upper {
            return Err(MpeError::InvalidZoneLayout {
                detail: String::from("上区配置标识不匹配"),
            });
        }
        if self.lower.member_count > MAX_MEMBER_CHANNELS {
            return Err(MpeError::InvalidMemberCount {
                count: self.lower.member_count,
            });
        }
        if self.upper.member_count > MAX_MEMBER_CHANNELS {
            return Err(MpeError::InvalidMemberCount {
                count: self.upper.member_count,
            });
        }
        validate_pitch_bend_range(self.lower.master_pitch_bend_range_semitones)?;
        validate_pitch_bend_range(self.lower.member_pitch_bend_range_semitones)?;
        validate_pitch_bend_range(self.upper.master_pitch_bend_range_semitones)?;
        validate_pitch_bend_range(self.upper.member_pitch_bend_range_semitones)?;

        let lower_occupied = self.lower.occupied_channels();
        let upper_occupied = self.upper.occupied_channels();
        let overlap: Vec<u8> = lower_occupied
            .intersection(&upper_occupied)
            .copied()
            .collect();
        if !overlap.is_empty() {
            return Err(MpeError::InvalidZoneLayout {
                detail: format!("上下区存在重叠通道：{:?}", overlap),
            });
        }
        Ok(())
    }

    pub fn apply_mcm(&mut self, msg: McmMessage) -> Result<McmApplyOutcome, MpeError> {
        let validated = McmMessage::from_rpn(
            msg.master_channel,
            msg.rpn_msb,
            msg.rpn_lsb,
            msg.member_channel_count,
        )?;
        let target_zone = validated.target_zone()?;
        let new_count = validated.member_channel_count;

        let before_all = self.all_member_channels();
        let opposite_zone = target_zone.opposite();
        let opposite_previous_count = self.zone_config(opposite_zone).member_count;

        self.zone_config_mut(target_zone).member_count = new_count;

        let mut opposite_new_count = opposite_previous_count;
        if new_count == MAX_MEMBER_CHANNELS {
            opposite_new_count = 0;
        } else if new_count > 0 && opposite_previous_count > 0 {
            let max_opposite = MAX_DUAL_ZONE_MEMBER_SUM.saturating_sub(new_count);
            if opposite_previous_count > max_opposite {
                opposite_new_count = max_opposite;
            }
        }
        self.zone_config_mut(opposite_zone).member_count = opposite_new_count;

        let after_all = self.all_member_channels();
        let added_channels: BTreeSet<u8> = after_all.difference(&before_all).copied().collect();
        let removed_channels: BTreeSet<u8> = before_all.difference(&after_all).copied().collect();

        self.validate()?;

        Ok(McmApplyOutcome {
            configured_zone: target_zone,
            new_member_count: new_count,
            opposite_zone_trimmed: opposite_new_count != opposite_previous_count,
            opposite_previous_count,
            opposite_new_count,
            added_channels,
            removed_channels,
        })
    }

    pub fn zone_for_channel(
        &self,
        channel: u8,
    ) -> Result<Option<(MpeZoneKind, ChannelRole)>, MpeError> {
        validate_channel(channel)?;
        if self.lower.is_active() {
            if channel == self.lower.master_channel() {
                return Ok(Some((MpeZoneKind::Lower, ChannelRole::Master)));
            }
            if self.lower.contains_member(channel) {
                return Ok(Some((MpeZoneKind::Lower, ChannelRole::Member)));
            }
        }
        if self.upper.is_active() {
            if channel == self.upper.master_channel() {
                return Ok(Some((MpeZoneKind::Upper, ChannelRole::Master)));
            }
            if self.upper.contains_member(channel) {
                return Ok(Some((MpeZoneKind::Upper, ChannelRole::Member)));
            }
        }
        Ok(None)
    }

    fn all_member_channels(&self) -> BTreeSet<u8> {
        let mut set = self.lower.member_channel_set();
        set.extend(self.upper.member_channel_set());
        set
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStealPolicy {
    OldestReleased,
    OldestHeld,
    LowestVelocity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceState {
    Idle,
    Held,
    Sustained,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerNoteExpression {
    pub pitch_bend_raw: u16,
    pub timbre_cc74: u8,
    pub pressure: u8,
}

impl PerNoteExpression {
    pub fn neutral() -> Self {
        Self {
            pitch_bend_raw: PITCH_BEND_CENTER,
            timbre_cc74: TIMBRE_CENTER,
            pressure: 0,
        }
    }

    pub fn pitch_bend_normalized(&self) -> f32 {
        pitch_bend_raw_to_normalized(self.pitch_bend_raw)
    }

    pub fn pitch_bend_semitones(&self, range_semitones: f32) -> f32 {
        self.pitch_bend_normalized() * range_semitones
    }

    pub fn timbre_normalized(&self) -> f32 {
        f32::from(self.timbre_cc74) / f32::from(MIDI_DATA_MAX)
    }

    pub fn pressure_normalized(&self) -> f32 {
        f32::from(self.pressure) / f32::from(MIDI_DATA_MAX)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MasterExpression {
    pub pitch_bend_raw: u16,
    pub timbre_cc74: u8,
    pub pressure: u8,
    pub sustain_pedal: bool,
}

impl MasterExpression {
    pub fn neutral() -> Self {
        Self {
            pitch_bend_raw: PITCH_BEND_CENTER,
            timbre_cc74: TIMBRE_CENTER,
            pressure: 0,
            sustain_pedal: false,
        }
    }

    pub fn pitch_bend_normalized(&self) -> f32 {
        pitch_bend_raw_to_normalized(self.pitch_bend_raw)
    }

    pub fn pitch_bend_semitones(&self, range_semitones: f32) -> f32 {
        self.pitch_bend_normalized() * range_semitones
    }

    pub fn timbre_offset(&self) -> f32 {
        if self.timbre_cc74 >= TIMBRE_CENTER {
            f32::from(self.timbre_cc74 - TIMBRE_CENTER) / 63.0
        } else {
            -(f32::from(TIMBRE_CENTER - self.timbre_cc74) / 64.0)
        }
    }

    pub fn pressure_normalized(&self) -> f32 {
        f32::from(self.pressure) / f32::from(MIDI_DATA_MAX)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectiveVoiceExpression {
    pub channel: u8,
    pub note: Option<u8>,
    pub member_pitch_bend_semitones: f32,
    pub master_pitch_bend_semitones: f32,
    pub total_pitch_bend_semitones: f32,
    pub effective_midi_note: Option<f32>,
    pub effective_timbre: f32,
    pub effective_pressure: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberVoiceSlot {
    pub channel: u8,
    pub state: VoiceState,
    pub note: Option<u8>,
    pub velocity: u8,
    pub started_seq: u64,
    pub released_seq: u64,
    pub last_freed_seq: u64,
    pub member_sustain_pedal: bool,
    pub expression: PerNoteExpression,
}

impl MemberVoiceSlot {
    fn new_idle(channel: u8) -> Self {
        Self {
            channel,
            state: VoiceState::Idle,
            note: None,
            velocity: 0,
            started_seq: 0,
            released_seq: 0,
            last_freed_seq: 0,
            member_sustain_pedal: false,
            expression: PerNoteExpression::neutral(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocationKind {
    IdleLru,
    SamePitchReuse,
    VoiceStolen {
        stolen_note: u8,
        stolen_velocity: u8,
        stolen_was_sustained: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllocationOutcome {
    pub zone: MpeZoneKind,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub kind: AllocationKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReleasedVoice {
    pub zone: MpeZoneKind,
    pub channel: u8,
    pub note: u8,
    pub release_velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteOffOutcome {
    Sustained {
        zone: MpeZoneKind,
        channel: u8,
        note: u8,
    },
    Released(ReleasedVoice),
    NotFound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteOnOrOffOutcome {
    Allocated(AllocationOutcome),
    ReleasedOrSustained(NoteOffOutcome),
}

#[derive(Debug, Clone)]
pub struct MpeAllocatorEngine {
    layout: MpeZoneLayout,
    steal_policy: VoiceStealPolicy,
    lower_master_expr: MasterExpression,
    upper_master_expr: MasterExpression,
    lower_slots: BTreeMap<u8, MemberVoiceSlot>,
    upper_slots: BTreeMap<u8, MemberVoiceSlot>,
    sequence_counter: u64,
}

impl MpeAllocatorEngine {
    pub fn new(steal_policy: VoiceStealPolicy) -> Self {
        Self {
            layout: MpeZoneLayout::new_disabled(),
            steal_policy,
            lower_master_expr: MasterExpression::neutral(),
            upper_master_expr: MasterExpression::neutral(),
            lower_slots: BTreeMap::new(),
            upper_slots: BTreeMap::new(),
            sequence_counter: 0,
        }
    }

    pub fn with_layout(
        layout: MpeZoneLayout,
        steal_policy: VoiceStealPolicy,
    ) -> Result<Self, MpeError> {
        layout.validate()?;
        let mut engine = Self {
            layout,
            steal_policy,
            lower_master_expr: MasterExpression::neutral(),
            upper_master_expr: MasterExpression::neutral(),
            lower_slots: BTreeMap::new(),
            upper_slots: BTreeMap::new(),
            sequence_counter: 0,
        };
        engine.sync_slots_with_layout();
        Ok(engine)
    }

    pub fn layout(&self) -> &MpeZoneLayout {
        &self.layout
    }

    pub fn steal_policy(&self) -> VoiceStealPolicy {
        self.steal_policy
    }

    pub fn set_steal_policy(&mut self, policy: VoiceStealPolicy) {
        self.steal_policy = policy;
    }

    pub fn apply_mcm(&mut self, msg: McmMessage) -> Result<McmApplyOutcome, MpeError> {
        let outcome = self.layout.apply_mcm(msg)?;
        self.sync_slots_with_layout();
        if !self.layout.lower.is_active() {
            self.lower_master_expr = MasterExpression::neutral();
        }
        if !self.layout.upper.is_active() {
            self.upper_master_expr = MasterExpression::neutral();
        }
        Ok(outcome)
    }

    pub fn set_pitch_bend_range(
        &mut self,
        zone: MpeZoneKind,
        role: ChannelRole,
        semitones: f32,
    ) -> Result<(), MpeError> {
        validate_pitch_bend_range(semitones)?;
        let cfg = self.layout.zone_config_mut(zone);
        if !cfg.is_active() {
            return Err(MpeError::ZoneInactive { zone });
        }
        match role {
            ChannelRole::Master => cfg.master_pitch_bend_range_semitones = semitones,
            ChannelRole::Member => cfg.member_pitch_bend_range_semitones = semitones,
        }
        Ok(())
    }

    pub fn note_on(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
        velocity: u8,
    ) -> Result<AllocationOutcome, MpeError> {
        self.ensure_zone_active(zone)?;
        validate_data_byte("音高", note)?;
        validate_data_byte("力度", velocity)?;
        if velocity == 0 {
            return Err(MpeError::ZeroVelocityNoteOn);
        }

        let seq = self.next_seq();
        let steal_policy = self.steal_policy;
        let slots = self.slots_mut(zone);

        if let Some((&channel, slot)) = slots
            .iter_mut()
            .find(|(_, s)| s.state != VoiceState::Idle && s.note == Some(note))
        {
            slot.state = VoiceState::Held;
            slot.velocity = velocity;
            slot.started_seq = seq;
            slot.released_seq = 0;
            return Ok(AllocationOutcome {
                zone,
                channel,
                note,
                velocity,
                kind: AllocationKind::SamePitchReuse,
            });
        }

        if let Some(channel) = select_idle_lru_channel(slots) {
            if let Some(slot) = slots.get_mut(&channel) {
                slot.state = VoiceState::Held;
                slot.note = Some(note);
                slot.velocity = velocity;
                slot.started_seq = seq;
                slot.released_seq = 0;
                slot.expression = PerNoteExpression::neutral();
                return Ok(AllocationOutcome {
                    zone,
                    channel,
                    note,
                    velocity,
                    kind: AllocationKind::IdleLru,
                });
            }
        }

        let victim_channel =
            select_steal_victim(slots, steal_policy).ok_or(MpeError::ZoneInactive { zone })?;
        let slot = slots
            .get_mut(&victim_channel)
            .ok_or(MpeError::ChannelNotInZone {
                zone,
                channel: victim_channel,
            })?;
        let stolen_note = match slot.note {
            Some(n) => n,
            None => 0,
        };
        let stolen_velocity = slot.velocity;
        let stolen_was_sustained = slot.state == VoiceState::Sustained;

        slot.state = VoiceState::Held;
        slot.note = Some(note);
        slot.velocity = velocity;
        slot.started_seq = seq;
        slot.released_seq = 0;
        slot.expression = PerNoteExpression::neutral();

        Ok(AllocationOutcome {
            zone,
            channel: victim_channel,
            note,
            velocity,
            kind: AllocationKind::VoiceStolen {
                stolen_note,
                stolen_velocity,
                stolen_was_sustained,
            },
        })
    }

    pub fn note_on_or_zero_off(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
        velocity: u8,
    ) -> Result<NoteOnOrOffOutcome, MpeError> {
        validate_data_byte("音高", note)?;
        validate_data_byte("力度", velocity)?;
        if velocity == 0 {
            let off = self.note_off(zone, note, 0)?;
            Ok(NoteOnOrOffOutcome::ReleasedOrSustained(off))
        } else {
            let alloc = self.note_on(zone, note, velocity)?;
            Ok(NoteOnOrOffOutcome::Allocated(alloc))
        }
    }

    pub fn note_off(
        &mut self,
        zone: MpeZoneKind,
        note: u8,
        release_velocity: u8,
    ) -> Result<NoteOffOutcome, MpeError> {
        self.ensure_zone_active(zone)?;
        validate_data_byte("音高", note)?;
        validate_data_byte("松键力度", release_velocity)?;

        let target_channel = self
            .slots(zone)
            .iter()
            .find(|(_, slot)| slot.state == VoiceState::Held && slot.note == Some(note))
            .map(|(&ch, _)| ch);

        match target_channel {
            Some(channel) => self.note_off_on_channel(zone, channel, note, release_velocity),
            None => Ok(NoteOffOutcome::NotFound),
        }
    }

    pub fn note_off_on_channel(
        &mut self,
        zone: MpeZoneKind,
        channel: u8,
        note: u8,
        release_velocity: u8,
    ) -> Result<NoteOffOutcome, MpeError> {
        self.ensure_member_channel(zone, channel)?;
        validate_data_byte("音高", note)?;
        validate_data_byte("松键力度", release_velocity)?;

        let master_sustain = self.master_expression(zone).sustain_pedal;
        let seq = self.next_seq();
        let slot = self
            .slots_mut(zone)
            .get_mut(&channel)
            .ok_or(MpeError::ChannelNotInZone { zone, channel })?;

        if slot.state == VoiceState::Idle || slot.note != Some(note) {
            return Ok(NoteOffOutcome::NotFound);
        }

        if master_sustain || slot.member_sustain_pedal {
            slot.state = VoiceState::Sustained;
            slot.released_seq = seq;
            Ok(NoteOffOutcome::Sustained {
                zone,
                channel,
                note,
            })
        } else {
            slot.state = VoiceState::Idle;
            slot.note = None;
            slot.velocity = 0;
            slot.released_seq = seq;
            slot.last_freed_seq = seq;
            Ok(NoteOffOutcome::Released(ReleasedVoice {
                zone,
                channel,
                note,
                release_velocity,
            }))
        }
    }

    pub fn set_master_sustain(
        &mut self,
        zone: MpeZoneKind,
        cc_value: u8,
    ) -> Result<Vec<ReleasedVoice>, MpeError> {
        self.ensure_zone_active(zone)?;
        validate_data_byte("延音踏板控制器", cc_value)?;
        let pedal_down = cc_value >= SUSTAIN_THRESHOLD;
        self.master_expression_mut(zone).sustain_pedal = pedal_down;

        if pedal_down {
            return Ok(Vec::new());
        }

        let mut released = Vec::new();
        let channels: Vec<u8> = self.slots(zone).keys().copied().collect();
        for channel in channels {
            let should_release = self
                .slots(zone)
                .get(&channel)
                .is_some_and(|s| s.state == VoiceState::Sustained && !s.member_sustain_pedal);
            if should_release {
                let seq = self.next_seq();
                if let Some(slot) = self.slots_mut(zone).get_mut(&channel) {
                    if let Some(note) = slot.note.take() {
                        slot.state = VoiceState::Idle;
                        slot.velocity = 0;
                        slot.last_freed_seq = seq;
                        released.push(ReleasedVoice {
                            zone,
                            channel,
                            note,
                            release_velocity: 0,
                        });
                    }
                }
            }
        }
        Ok(released)
    }

    pub fn set_member_sustain(
        &mut self,
        zone: MpeZoneKind,
        channel: u8,
        cc_value: u8,
    ) -> Result<Option<ReleasedVoice>, MpeError> {
        self.ensure_member_channel(zone, channel)?;
        validate_data_byte("成员通道延音控制器", cc_value)?;
        let pedal_down = cc_value >= SUSTAIN_THRESHOLD;
        let master_sustain = self.master_expression(zone).sustain_pedal;
        let seq = self.next_seq();

        let slot = self
            .slots_mut(zone)
            .get_mut(&channel)
            .ok_or(MpeError::ChannelNotInZone { zone, channel })?;
        slot.member_sustain_pedal = pedal_down;

        if !pedal_down && !master_sustain && slot.state == VoiceState::Sustained {
            if let Some(note) = slot.note.take() {
                slot.state = VoiceState::Idle;
                slot.velocity = 0;
                slot.last_freed_seq = seq;
                return Ok(Some(ReleasedVoice {
                    zone,
                    channel,
                    note,
                    release_velocity: 0,
                }));
            }
        }
        Ok(None)
    }

    pub fn set_master_pitch_bend(&mut self, zone: MpeZoneKind, raw: u16) -> Result<(), MpeError> {
        self.ensure_zone_active(zone)?;
        validate_pitch_bend_raw(raw)?;
        self.master_expression_mut(zone).pitch_bend_raw = raw;
        Ok(())
    }

    pub fn set_member_pitch_bend(
        &mut self,
        zone: MpeZoneKind,
        channel: u8,
        raw: u16,
    ) -> Result<(), MpeError> {
        self.ensure_member_channel(zone, channel)?;
        validate_pitch_bend_raw(raw)?;
        let slot = self
            .slots_mut(zone)
            .get_mut(&channel)
            .ok_or(MpeError::ChannelNotInZone { zone, channel })?;
        slot.expression.pitch_bend_raw = raw;
        Ok(())
    }

    pub fn set_master_timbre(&mut self, zone: MpeZoneKind, cc74: u8) -> Result<(), MpeError> {
        self.ensure_zone_active(zone)?;
        validate_data_byte("主通道音色滑移控制器", cc74)?;
        self.master_expression_mut(zone).timbre_cc74 = cc74;
        Ok(())
    }

    pub fn set_member_timbre(
        &mut self,
        zone: MpeZoneKind,
        channel: u8,
        cc74: u8,
    ) -> Result<(), MpeError> {
        self.ensure_member_channel(zone, channel)?;
        validate_data_byte("成员通道音色滑移控制器", cc74)?;
        let slot = self
            .slots_mut(zone)
            .get_mut(&channel)
            .ok_or(MpeError::ChannelNotInZone { zone, channel })?;
        slot.expression.timbre_cc74 = cc74;
        Ok(())
    }

    pub fn set_master_pressure(&mut self, zone: MpeZoneKind, pressure: u8) -> Result<(), MpeError> {
        self.ensure_zone_active(zone)?;
        validate_data_byte("主通道触后压力", pressure)?;
        self.master_expression_mut(zone).pressure = pressure;
        Ok(())
    }

    pub fn set_member_pressure(
        &mut self,
        zone: MpeZoneKind,
        channel: u8,
        pressure: u8,
    ) -> Result<(), MpeError> {
        self.ensure_member_channel(zone, channel)?;
        validate_data_byte("成员通道触后压力", pressure)?;
        let slot = self
            .slots_mut(zone)
            .get_mut(&channel)
            .ok_or(MpeError::ChannelNotInZone { zone, channel })?;
        slot.expression.pressure = pressure;
        Ok(())
    }

    pub fn effective_expression(
        &self,
        zone: MpeZoneKind,
        channel: u8,
    ) -> Result<EffectiveVoiceExpression, MpeError> {
        self.ensure_member_channel(zone, channel)?;
        let cfg = self.layout.zone_config(zone);
        let master = self.master_expression(zone);
        let slot = self
            .slots(zone)
            .get(&channel)
            .ok_or(MpeError::ChannelNotInZone { zone, channel })?;

        let member_pb = slot
            .expression
            .pitch_bend_semitones(cfg.member_pitch_bend_range_semitones);
        let master_pb = master.pitch_bend_semitones(cfg.master_pitch_bend_range_semitones);
        let total_pb = member_pb + master_pb;
        let effective_midi_note = slot.note.map(|n| f32::from(n) + total_pb);
        let effective_timbre =
            (slot.expression.timbre_normalized() + master.timbre_offset()).clamp(0.0, 1.0);
        let effective_pressure =
            (slot.expression.pressure_normalized() + master.pressure_normalized()).clamp(0.0, 1.0);

        Ok(EffectiveVoiceExpression {
            channel,
            note: slot.note,
            member_pitch_bend_semitones: member_pb,
            master_pitch_bend_semitones: master_pb,
            total_pitch_bend_semitones: total_pb,
            effective_midi_note,
            effective_timbre,
            effective_pressure,
        })
    }

    pub fn all_notes_off(&mut self, zone: MpeZoneKind) -> Result<Vec<ReleasedVoice>, MpeError> {
        self.ensure_zone_active(zone)?;
        self.master_expression_mut(zone).sustain_pedal = false;
        let mut released = Vec::new();
        let channels: Vec<u8> = self.slots(zone).keys().copied().collect();
        for channel in channels {
            let seq = self.next_seq();
            if let Some(slot) = self.slots_mut(zone).get_mut(&channel) {
                slot.member_sustain_pedal = false;
                if slot.state != VoiceState::Idle {
                    if let Some(note) = slot.note.take() {
                        released.push(ReleasedVoice {
                            zone,
                            channel,
                            note,
                            release_velocity: 0,
                        });
                    }
                    slot.state = VoiceState::Idle;
                    slot.velocity = 0;
                    slot.last_freed_seq = seq;
                }
            }
        }
        Ok(released)
    }

    pub fn all_notes_off_all_zones(&mut self) -> Vec<ReleasedVoice> {
        let mut released = Vec::new();
        if self.layout.lower.is_active() {
            if let Ok(lower_released) = self.all_notes_off(MpeZoneKind::Lower) {
                released.extend(lower_released);
            }
        }
        if self.layout.upper.is_active() {
            if let Ok(upper_released) = self.all_notes_off(MpeZoneKind::Upper) {
                released.extend(upper_released);
            }
        }
        released
    }

    pub fn reset_zone_controllers(&mut self, zone: MpeZoneKind) -> Result<(), MpeError> {
        self.ensure_zone_active(zone)?;
        *self.master_expression_mut(zone) = MasterExpression::neutral();
        for slot in self.slots_mut(zone).values_mut() {
            slot.member_sustain_pedal = false;
            slot.expression = PerNoteExpression::neutral();
        }
        Ok(())
    }

    pub fn active_voice_count(&self, zone: MpeZoneKind) -> usize {
        self.slots(zone)
            .values()
            .filter(|slot| slot.state != VoiceState::Idle)
            .count()
    }

    pub fn slot(&self, zone: MpeZoneKind, channel: u8) -> Option<&MemberVoiceSlot> {
        self.slots(zone).get(&channel)
    }

    pub fn master_expression(&self, zone: MpeZoneKind) -> &MasterExpression {
        match zone {
            MpeZoneKind::Lower => &self.lower_master_expr,
            MpeZoneKind::Upper => &self.upper_master_expr,
        }
    }

    pub fn pitch_bend_raw_to_semitones(raw: u16, range_semitones: f32) -> Result<f32, MpeError> {
        validate_pitch_bend_raw(raw)?;
        validate_pitch_bend_range(range_semitones)?;
        Ok(pitch_bend_raw_to_normalized(raw) * range_semitones)
    }

    fn master_expression_mut(&mut self, zone: MpeZoneKind) -> &mut MasterExpression {
        match zone {
            MpeZoneKind::Lower => &mut self.lower_master_expr,
            MpeZoneKind::Upper => &mut self.upper_master_expr,
        }
    }

    fn slots(&self, zone: MpeZoneKind) -> &BTreeMap<u8, MemberVoiceSlot> {
        match zone {
            MpeZoneKind::Lower => &self.lower_slots,
            MpeZoneKind::Upper => &self.upper_slots,
        }
    }

    fn slots_mut(&mut self, zone: MpeZoneKind) -> &mut BTreeMap<u8, MemberVoiceSlot> {
        match zone {
            MpeZoneKind::Lower => &mut self.lower_slots,
            MpeZoneKind::Upper => &mut self.upper_slots,
        }
    }

    fn ensure_zone_active(&self, zone: MpeZoneKind) -> Result<(), MpeError> {
        if !self.layout.zone_config(zone).is_active() {
            return Err(MpeError::ZoneInactive { zone });
        }
        Ok(())
    }

    fn ensure_member_channel(&self, zone: MpeZoneKind, channel: u8) -> Result<(), MpeError> {
        validate_channel(channel)?;
        self.ensure_zone_active(zone)?;
        if !self.layout.zone_config(zone).contains_member(channel) {
            return Err(MpeError::ChannelNotInZone { zone, channel });
        }
        Ok(())
    }

    fn next_seq(&mut self) -> u64 {
        self.sequence_counter = self.sequence_counter.saturating_add(1);
        self.sequence_counter
    }

    fn sync_slots_with_layout(&mut self) {
        let lower_channels = self.layout.lower.member_channel_set();
        self.lower_slots.retain(|ch, _| lower_channels.contains(ch));
        for ch in lower_channels {
            self.lower_slots
                .entry(ch)
                .or_insert_with(|| MemberVoiceSlot::new_idle(ch));
        }

        let upper_channels = self.layout.upper.member_channel_set();
        self.upper_slots.retain(|ch, _| upper_channels.contains(ch));
        for ch in upper_channels {
            self.upper_slots
                .entry(ch)
                .or_insert_with(|| MemberVoiceSlot::new_idle(ch));
        }
    }
}

fn select_idle_lru_channel(slots: &BTreeMap<u8, MemberVoiceSlot>) -> Option<u8> {
    slots
        .values()
        .filter(|slot| slot.state == VoiceState::Idle)
        .min_by_key(|slot| (slot.last_freed_seq, slot.channel))
        .map(|slot| slot.channel)
}

fn select_steal_victim(
    slots: &BTreeMap<u8, MemberVoiceSlot>,
    policy: VoiceStealPolicy,
) -> Option<u8> {
    match policy {
        VoiceStealPolicy::OldestReleased => {
            let sustained_victim = slots
                .values()
                .filter(|slot| slot.state == VoiceState::Sustained)
                .min_by_key(|slot| (slot.released_seq, slot.started_seq, slot.channel))
                .map(|slot| slot.channel);
            if sustained_victim.is_some() {
                return sustained_victim;
            }
            slots
                .values()
                .filter(|slot| slot.state != VoiceState::Idle)
                .min_by_key(|slot| (slot.started_seq, slot.channel))
                .map(|slot| slot.channel)
        }
        VoiceStealPolicy::OldestHeld => slots
            .values()
            .filter(|slot| slot.state != VoiceState::Idle)
            .min_by_key(|slot| (slot.started_seq, slot.channel))
            .map(|slot| slot.channel),
        VoiceStealPolicy::LowestVelocity => slots
            .values()
            .filter(|slot| slot.state != VoiceState::Idle)
            .min_by_key(|slot| {
                let state_rank = match slot.state {
                    VoiceState::Sustained => 0u8,
                    VoiceState::Held => 1u8,
                    VoiceState::Idle => 2u8,
                };
                (slot.velocity, state_rank, slot.started_seq, slot.channel)
            })
            .map(|slot| slot.channel),
    }
}

fn validate_channel(channel: u8) -> Result<(), MpeError> {
    if !(MIDI_CHANNEL_MIN..=MIDI_CHANNEL_MAX).contains(&channel) {
        return Err(MpeError::InvalidChannel { channel });
    }
    Ok(())
}

fn validate_data_byte(field: &'static str, value: u8) -> Result<(), MpeError> {
    if value > MIDI_DATA_MAX {
        return Err(MpeError::InvalidMidiDataByte { field, value });
    }
    Ok(())
}

fn validate_pitch_bend_raw(raw: u16) -> Result<(), MpeError> {
    if raw > PITCH_BEND_MAX {
        return Err(MpeError::InvalidPitchBendRaw { raw });
    }
    Ok(())
}

fn validate_pitch_bend_range(semitones: f32) -> Result<(), MpeError> {
    if !semitones.is_finite() || !(0.0..=MAX_PITCH_BEND_RANGE_SEMITONES).contains(&semitones) {
        return Err(MpeError::InvalidPitchBendRange);
    }
    Ok(())
}

fn pitch_bend_raw_to_normalized(raw: u16) -> f32 {
    if raw >= PITCH_BEND_CENTER {
        f32::from(raw - PITCH_BEND_CENTER) / 8191.0
    } else {
        -(f32::from(PITCH_BEND_CENTER - raw) / 8192.0)
    }
}

#[cfg(test)]
mod tests;
