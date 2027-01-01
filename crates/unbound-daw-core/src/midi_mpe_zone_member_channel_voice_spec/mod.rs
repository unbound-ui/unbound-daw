use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIDI_CHANNEL_COUNT: usize = 16;
const LOWER_MASTER_CHANNEL: u8 = 0;
const UPPER_MASTER_CHANNEL: u8 = 15;
const MAX_SINGLE_ZONE_MEMBERS: u8 = 15;
const MAX_DUAL_ZONE_COMBINED_MEMBERS: u8 = 14;
const DEFAULT_MASTER_BEND_SEMITONES: u8 = 2;
const DEFAULT_MEMBER_BEND_SEMITONES: u8 = 48;
const MAX_BEND_SEMITONES: u8 = 96;
const MAX_BEND_CENTS: u8 = 99;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_MAX: u16 = 16383;
const MIDI_DATA_MAX: u8 = 127;

const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const CC_SUSTAIN_PEDAL: u8 = 64;
const CC_TIMBRE_MSB: u8 = 74;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
const CC_TIMBRE_LSB: u8 = 106;

const RPN_PITCH_BEND_RANGE: u16 = 0x0000;
const RPN_MPE_CONFIG: u16 = 0x0006;
const RPN_NULL: u16 = 0x7F7F;

pub fn lower_master_channel() -> u8 {
    LOWER_MASTER_CHANNEL
}

pub fn upper_master_channel() -> u8 {
    UPPER_MASTER_CHANNEL
}

pub fn max_dual_zone_member_channels() -> u8 {
    MAX_DUAL_ZONE_COMBINED_MEMBERS
}

pub fn default_master_pitch_bend_range() -> PitchBendRange {
    PitchBendRange {
        semitones: DEFAULT_MASTER_BEND_SEMITONES,
        cents: 0,
    }
}

pub fn default_member_pitch_bend_range() -> PitchBendRange {
    PitchBendRange {
        semitones: DEFAULT_MEMBER_BEND_SEMITONES,
        cents: 0,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

    pub fn other(self) -> Self {
        match self {
            Self::Lower => Self::Upper,
            Self::Upper => Self::Lower,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lower => "下区",
            Self::Upper => "上区",
        }
    }
}

impl fmt::Display for MpeZoneId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelRole {
    Master(MpeZoneId),
    Member(MpeZoneId),
    Unassigned,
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

    pub fn semitones(self) -> u8 {
        self.semitones
    }

    pub fn cents(self) -> u8 {
        self.cents
    }

    pub fn total_semitones(self) -> f64 {
        f64::from(self.semitones) + f64::from(self.cents) / 100.0
    }

    pub fn bend_14bit_to_semitones(self, raw_14bit: u16) -> Result<f64, MpeSpecError> {
        if raw_14bit > PITCH_BEND_MAX {
            return Err(MpeSpecError::InvalidPitchBend14Bit { value: raw_14bit });
        }
        let normalized = if raw_14bit >= PITCH_BEND_CENTER {
            f64::from(raw_14bit - PITCH_BEND_CENTER) / f64::from(PITCH_BEND_MAX - PITCH_BEND_CENTER)
        } else {
            -f64::from(PITCH_BEND_CENTER - raw_14bit) / f64::from(PITCH_BEND_CENTER)
        };
        Ok(normalized * self.total_semitones())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MpeSpecError {
    InvalidMidiChannel { channel: u8 },
    InvalidDataByte { value: u8 },
    InvalidPitchBend14Bit { value: u16 },
    InvalidMemberChannelCount { count: u8 },
    InvalidPitchBendRange { semitones: u8, cents: u8 },
    InvalidSmoothingFactor { alpha: f64 },
    ZoneDisabled { zone: MpeZoneId },
    NoteNotFound { note_id: u64 },
    MalformedMidiBytes { len: usize },
    UnsupportedMidiStatus { status: u8 },
    MemberChannelMcmForbidden { channel: u8 },
}

impl fmt::Display for MpeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiChannel { channel } => {
                write!(f, "MIDI 通道编号无效：{}，有效范围为 0 至 15", channel)
            }
            Self::InvalidDataByte { value } => {
                write!(f, "MIDI 数据字节越界：{}，有效范围为 0 至 127", value)
            }
            Self::InvalidPitchBend14Bit { value } => {
                write!(f, "14 位弯音值越界：{}，有效范围为 0 至 16383", value)
            }
            Self::InvalidMemberChannelCount { count } => {
                write!(f, "MPE 成员通道数量无效：{}，有效范围为 0 至 15", count)
            }
            Self::InvalidPitchBendRange { semitones, cents } => {
                write!(
                    f,
                    "弯音范围参数无效：{} 半音 {} 音分，有效范围为 0 至 96 半音且 0 至 99 音分",
                    semitones, cents
                )
            }
            Self::InvalidSmoothingFactor { alpha } => {
                write!(
                    f,
                    "音色平滑系数无效：{}，必须为有限数且处于 0.0（不含）至 1.0（含）之间",
                    alpha
                )
            }
            Self::ZoneDisabled { zone } => {
                write!(f, "目标 MPE 分区未启用：{}", zone.label_zh())
            }
            Self::NoteNotFound { note_id } => {
                write!(f, "未找到指定的音符标识：{}", note_id)
            }
            Self::MalformedMidiBytes { len } => {
                write!(f, "原始 MIDI 字节长度无效：{}，无法解析为通道消息", len)
            }
            Self::UnsupportedMidiStatus { status } => {
                write!(f, "不支持的 MIDI 状态字节：0x{:02X}", status)
            }
            Self::MemberChannelMcmForbidden { channel } => {
                write!(
                    f,
                    "成员通道 {} 禁止发送 MPE 配置消息，仅主通道 0 或 15 允许配置分区",
                    channel
                )
            }
        }
    }
}

impl std::error::Error for MpeSpecError {}

fn validate_channel(channel: u8) -> Result<(), MpeSpecError> {
    if usize::from(channel) >= MIDI_CHANNEL_COUNT {
        return Err(MpeSpecError::InvalidMidiChannel { channel });
    }
    Ok(())
}

fn validate_data_byte(value: u8) -> Result<(), MpeSpecError> {
    if value > MIDI_DATA_MAX {
        return Err(MpeSpecError::InvalidDataByte { value });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneConfig {
    pub zone: MpeZoneId,
    pub member_count: u8,
    pub master_pitch_bend_range: PitchBendRange,
    pub member_pitch_bend_range: PitchBendRange,
}

impl MpeZoneConfig {
    pub fn disabled(zone: MpeZoneId) -> Self {
        Self {
            zone,
            member_count: 0,
            master_pitch_bend_range: default_master_pitch_bend_range(),
            member_pitch_bend_range: default_member_pitch_bend_range(),
        }
    }

    pub fn is_enabled(&self) -> bool {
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
            MpeZoneId::Lower => (1..=self.member_count).collect(),
            MpeZoneId::Upper => {
                let start = UPPER_MASTER_CHANNEL.saturating_sub(self.member_count);
                (start..=MAX_DUAL_ZONE_COMBINED_MEMBERS).collect()
            }
        }
    }

    pub fn contains_member_channel(&self, channel: u8) -> bool {
        if self.member_count == 0 {
            return false;
        }
        match self.zone {
            MpeZoneId::Lower => channel >= 1 && channel <= self.member_count,
            MpeZoneId::Upper => {
                let start = UPPER_MASTER_CHANNEL.saturating_sub(self.member_count);
                channel >= start && channel <= MAX_DUAL_ZONE_COMBINED_MEMBERS
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneOverlapResolution {
    pub configured_zone: MpeZoneId,
    pub requested_member_count: u8,
    pub adjusted_other_zone: Option<MpeZoneId>,
    pub previous_other_member_count: u8,
    pub new_other_member_count: u8,
    pub evicted_channels: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneLayout {
    lower: MpeZoneConfig,
    upper: MpeZoneConfig,
}

impl Default for MpeZoneLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl MpeZoneLayout {
    pub fn new() -> Self {
        Self {
            lower: MpeZoneConfig::disabled(MpeZoneId::Lower),
            upper: MpeZoneConfig::disabled(MpeZoneId::Upper),
        }
    }

    pub fn zone(&self, zone: MpeZoneId) -> &MpeZoneConfig {
        match zone {
            MpeZoneId::Lower => &self.lower,
            MpeZoneId::Upper => &self.upper,
        }
    }

    pub fn zone_mut(&mut self, zone: MpeZoneId) -> &mut MpeZoneConfig {
        match zone {
            MpeZoneId::Lower => &mut self.lower,
            MpeZoneId::Upper => &mut self.upper,
        }
    }

    pub fn total_member_channels(&self) -> u8 {
        self.lower
            .member_count
            .saturating_add(self.upper.member_count)
    }

    pub fn is_dual_zone_active(&self) -> bool {
        self.lower.is_enabled() && self.upper.is_enabled()
    }

    pub fn apply_mcm(
        &mut self,
        zone: MpeZoneId,
        member_count: u8,
    ) -> Result<ZoneOverlapResolution, MpeSpecError> {
        if member_count > MAX_SINGLE_ZONE_MEMBERS {
            return Err(MpeSpecError::InvalidMemberChannelCount {
                count: member_count,
            });
        }

        let old_self_channels: BTreeSet<u8> =
            self.zone(zone).member_channels().into_iter().collect();
        let other_zone = zone.other();
        let old_other_count = self.zone(other_zone).member_count;
        let old_other_channels: BTreeSet<u8> = self
            .zone(other_zone)
            .member_channels()
            .into_iter()
            .collect();

        let new_other_count = if member_count == MAX_SINGLE_ZONE_MEMBERS {
            0
        } else if member_count > 0
            && old_other_count > 0
            && member_count.saturating_add(old_other_count) > MAX_DUAL_ZONE_COMBINED_MEMBERS
        {
            MAX_DUAL_ZONE_COMBINED_MEMBERS.saturating_sub(member_count)
        } else {
            old_other_count
        };

        self.zone_mut(zone).member_count = member_count;
        if member_count == 0 {
            self.zone_mut(zone).master_pitch_bend_range = default_master_pitch_bend_range();
            self.zone_mut(zone).member_pitch_bend_range = default_member_pitch_bend_range();
        }
        self.zone_mut(other_zone).member_count = new_other_count;
        if new_other_count == 0 && old_other_count > 0 {
            self.zone_mut(other_zone).master_pitch_bend_range = default_master_pitch_bend_range();
            self.zone_mut(other_zone).member_pitch_bend_range = default_member_pitch_bend_range();
        }

        let new_self_channels: BTreeSet<u8> =
            self.zone(zone).member_channels().into_iter().collect();
        let new_other_channels: BTreeSet<u8> = self
            .zone(other_zone)
            .member_channels()
            .into_iter()
            .collect();

        let mut evicted: BTreeSet<u8> = BTreeSet::new();
        for ch in old_self_channels.difference(&new_self_channels) {
            evicted.insert(*ch);
        }
        for ch in old_other_channels.difference(&new_other_channels) {
            evicted.insert(*ch);
        }

        let adjusted_other_zone = if new_other_count != old_other_count {
            Some(other_zone)
        } else {
            None
        };

        Ok(ZoneOverlapResolution {
            configured_zone: zone,
            requested_member_count: member_count,
            adjusted_other_zone,
            previous_other_member_count: old_other_count,
            new_other_member_count: new_other_count,
            evicted_channels: evicted.into_iter().collect(),
        })
    }

    pub fn channel_role(&self, channel: u8) -> Result<ChannelRole, MpeSpecError> {
        validate_channel(channel)?;
        if self.lower.is_enabled() && channel == LOWER_MASTER_CHANNEL {
            return Ok(ChannelRole::Master(MpeZoneId::Lower));
        }
        if self.upper.is_enabled() && channel == UPPER_MASTER_CHANNEL {
            return Ok(ChannelRole::Master(MpeZoneId::Upper));
        }
        if self.lower.contains_member_channel(channel) {
            return Ok(ChannelRole::Member(MpeZoneId::Lower));
        }
        if self.upper.contains_member_channel(channel) {
            return Ok(ChannelRole::Member(MpeZoneId::Upper));
        }
        Ok(ChannelRole::Unassigned)
    }

    pub fn set_master_pitch_bend_range(
        &mut self,
        zone: MpeZoneId,
        range: PitchBendRange,
    ) -> Result<(), MpeSpecError> {
        if !self.zone(zone).is_enabled() {
            return Err(MpeSpecError::ZoneDisabled { zone });
        }
        self.zone_mut(zone).master_pitch_bend_range = range;
        Ok(())
    }

    pub fn set_member_pitch_bend_range(
        &mut self,
        zone: MpeZoneId,
        range: PitchBendRange,
    ) -> Result<(), MpeSpecError> {
        if !self.zone(zone).is_enabled() {
            return Err(MpeSpecError::ZoneDisabled { zone });
        }
        self.zone_mut(zone).member_pitch_bend_range = range;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStealingPolicy {
    OldestActive,
    LowestVelocity,
    SamePitchReuse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLifecycleState {
    Free,
    Active,
    Released,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerNoteExpressionState {
    pub pitch_bend_raw: u16,
    pub pitch_bend_semitones: f64,
    pub timbre_msb: u8,
    pub timbre_lsb: u8,
    pub timbre_normalized: f64,
    pub pressure_raw: u8,
    pub pressure_normalized: f64,
}

impl Default for PerNoteExpressionState {
    fn default() -> Self {
        Self::neutral()
    }
}

impl PerNoteExpressionState {
    pub fn neutral() -> Self {
        Self {
            pitch_bend_raw: PITCH_BEND_CENTER,
            pitch_bend_semitones: 0.0,
            timbre_msb: 0,
            timbre_lsb: 0,
            timbre_normalized: 0.0,
            pressure_raw: 0,
            pressure_normalized: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MasterExpressionState {
    pub sustain_raw: u8,
    pub sustain_pedal: bool,
    pub pitch_bend_raw: u16,
    pub pitch_bend_semitones: f64,
    pub timbre_msb: u8,
    pub timbre_lsb: u8,
    pub timbre_normalized: f64,
    pub pressure_raw: u8,
    pub pressure_normalized: f64,
}

impl Default for MasterExpressionState {
    fn default() -> Self {
        Self::neutral()
    }
}

impl MasterExpressionState {
    pub fn neutral() -> Self {
        Self {
            sustain_raw: 0,
            sustain_pedal: false,
            pitch_bend_raw: PITCH_BEND_CENTER,
            pitch_bend_semitones: 0.0,
            timbre_msb: 0,
            timbre_lsb: 0,
            timbre_normalized: 0.0,
            pressure_raw: 0,
            pressure_normalized: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MemberChannelSlot {
    pub channel: u8,
    pub state: ChannelLifecycleState,
    pub note_id: Option<u64>,
    pub pitch: Option<u8>,
    pub velocity: u8,
    pub allocated_at_tick: u64,
    pub released_at_tick: u64,
    pub sustain_held: bool,
    pub expression: PerNoteExpressionState,
}

impl MemberChannelSlot {
    fn free(channel: u8) -> Self {
        Self {
            channel,
            state: ChannelLifecycleState::Free,
            note_id: None,
            pitch: None,
            velocity: 0,
            allocated_at_tick: 0,
            released_at_tick: 0,
            sustain_held: false,
            expression: PerNoteExpressionState::neutral(),
        }
    }

    fn reset_to_free(&mut self) {
        self.state = ChannelLifecycleState::Free;
        self.note_id = None;
        self.pitch = None;
        self.velocity = 0;
        self.allocated_at_tick = 0;
        self.released_at_tick = 0;
        self.sustain_held = false;
        self.expression = PerNoteExpressionState::neutral();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceModulationSnapshot {
    pub note_id: u64,
    pub zone: MpeZoneId,
    pub member_channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub state: ChannelLifecycleState,
    pub sustain_held: bool,
    pub member_pitch_bend_semitones: f64,
    pub master_pitch_bend_semitones: f64,
    pub combined_pitch_bend_semitones: f64,
    pub member_timbre: f64,
    pub master_timbre: f64,
    pub combined_timbre: f64,
    pub member_pressure: f64,
    pub master_pressure: f64,
    pub combined_pressure: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocationOutcome {
    pub note_id: u64,
    pub zone: MpeZoneId,
    pub member_channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub stolen_note_id: Option<u64>,
    pub reused_released_channel: bool,
    pub expression_reset: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseOutcome {
    pub note_id: u64,
    pub zone: MpeZoneId,
    pub member_channel: u8,
    pub held_by_sustain: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiChannelMessage {
    NoteOn {
        channel: u8,
        pitch: u8,
        velocity: u8,
    },
    NoteOff {
        channel: u8,
        pitch: u8,
        velocity: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    ChannelPressure {
        channel: u8,
        pressure: u8,
    },
    PitchBend {
        channel: u8,
        value_14bit: u16,
    },
}

impl MidiChannelMessage {
    pub fn from_raw_bytes(bytes: &[u8]) -> Result<Self, MpeSpecError> {
        if bytes.len() < 2 || bytes.len() > 3 {
            return Err(MpeSpecError::MalformedMidiBytes { len: bytes.len() });
        }
        let status = bytes[0];
        let kind = status & 0xF0;
        let channel = status & 0x0F;
        match kind {
            0x80 => {
                if bytes.len() != 3 {
                    return Err(MpeSpecError::MalformedMidiBytes { len: bytes.len() });
                }
                validate_data_byte(bytes[1])?;
                validate_data_byte(bytes[2])?;
                Ok(Self::NoteOff {
                    channel,
                    pitch: bytes[1],
                    velocity: bytes[2],
                })
            }
            0x90 => {
                if bytes.len() != 3 {
                    return Err(MpeSpecError::MalformedMidiBytes { len: bytes.len() });
                }
                validate_data_byte(bytes[1])?;
                validate_data_byte(bytes[2])?;
                Ok(Self::NoteOn {
                    channel,
                    pitch: bytes[1],
                    velocity: bytes[2],
                })
            }
            0xB0 => {
                if bytes.len() != 3 {
                    return Err(MpeSpecError::MalformedMidiBytes { len: bytes.len() });
                }
                validate_data_byte(bytes[1])?;
                validate_data_byte(bytes[2])?;
                Ok(Self::ControlChange {
                    channel,
                    controller: bytes[1],
                    value: bytes[2],
                })
            }
            0xD0 => {
                if bytes.len() != 2 {
                    return Err(MpeSpecError::MalformedMidiBytes { len: bytes.len() });
                }
                validate_data_byte(bytes[1])?;
                Ok(Self::ChannelPressure {
                    channel,
                    pressure: bytes[1],
                })
            }
            0xE0 => {
                if bytes.len() != 3 {
                    return Err(MpeSpecError::MalformedMidiBytes { len: bytes.len() });
                }
                validate_data_byte(bytes[1])?;
                validate_data_byte(bytes[2])?;
                let value_14bit = u16::from(bytes[1]) | (u16::from(bytes[2]) << 7);
                Ok(Self::PitchBend {
                    channel,
                    value_14bit,
                })
            }
            _ => Err(MpeSpecError::UnsupportedMidiStatus { status }),
        }
    }

    pub fn to_raw_bytes(self) -> Result<Vec<u8>, MpeSpecError> {
        match self {
            Self::NoteOff {
                channel,
                pitch,
                velocity,
            } => {
                validate_channel(channel)?;
                validate_data_byte(pitch)?;
                validate_data_byte(velocity)?;
                Ok(vec![0x80 | channel, pitch, velocity])
            }
            Self::NoteOn {
                channel,
                pitch,
                velocity,
            } => {
                validate_channel(channel)?;
                validate_data_byte(pitch)?;
                validate_data_byte(velocity)?;
                Ok(vec![0x90 | channel, pitch, velocity])
            }
            Self::ControlChange {
                channel,
                controller,
                value,
            } => {
                validate_channel(channel)?;
                validate_data_byte(controller)?;
                validate_data_byte(value)?;
                Ok(vec![0xB0 | channel, controller, value])
            }
            Self::ChannelPressure { channel, pressure } => {
                validate_channel(channel)?;
                validate_data_byte(pressure)?;
                Ok(vec![0xD0 | channel, pressure])
            }
            Self::PitchBend {
                channel,
                value_14bit,
            } => {
                validate_channel(channel)?;
                if value_14bit > PITCH_BEND_MAX {
                    return Err(MpeSpecError::InvalidPitchBend14Bit { value: value_14bit });
                }
                let lsb = (value_14bit & 0x7F) as u8;
                let msb = ((value_14bit >> 7) & 0x7F) as u8;
                Ok(vec![0xE0 | channel, lsb, msb])
            }
        }
    }
}

pub fn encode_mcm_messages(
    zone: MpeZoneId,
    member_count: u8,
) -> Result<Vec<MidiChannelMessage>, MpeSpecError> {
    if member_count > MAX_SINGLE_ZONE_MEMBERS {
        return Err(MpeSpecError::InvalidMemberChannelCount {
            count: member_count,
        });
    }
    let ch = zone.master_channel();
    Ok(vec![
        MidiChannelMessage::ControlChange {
            channel: ch,
            controller: CC_RPN_MSB,
            value: 0,
        },
        MidiChannelMessage::ControlChange {
            channel: ch,
            controller: CC_RPN_LSB,
            value: 6,
        },
        MidiChannelMessage::ControlChange {
            channel: ch,
            controller: CC_DATA_ENTRY_MSB,
            value: member_count,
        },
        MidiChannelMessage::ControlChange {
            channel: ch,
            controller: CC_RPN_MSB,
            value: MIDI_DATA_MAX,
        },
        MidiChannelMessage::ControlChange {
            channel: ch,
            controller: CC_RPN_LSB,
            value: MIDI_DATA_MAX,
        },
    ])
}

pub fn encode_pitch_bend_range_messages(
    channel: u8,
    range: PitchBendRange,
) -> Result<Vec<MidiChannelMessage>, MpeSpecError> {
    validate_channel(channel)?;
    Ok(vec![
        MidiChannelMessage::ControlChange {
            channel,
            controller: CC_RPN_MSB,
            value: 0,
        },
        MidiChannelMessage::ControlChange {
            channel,
            controller: CC_RPN_LSB,
            value: 0,
        },
        MidiChannelMessage::ControlChange {
            channel,
            controller: CC_DATA_ENTRY_MSB,
            value: range.semitones(),
        },
        MidiChannelMessage::ControlChange {
            channel,
            controller: CC_DATA_ENTRY_LSB,
            value: range.cents(),
        },
        MidiChannelMessage::ControlChange {
            channel,
            controller: CC_RPN_MSB,
            value: MIDI_DATA_MAX,
        },
        MidiChannelMessage::ControlChange {
            channel,
            controller: CC_RPN_LSB,
            value: MIDI_DATA_MAX,
        },
    ])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProtocolViolationKind {
    MemberChannelMcm,
    InvalidMcmMemberCount,
    UnassignedChannelNote,
    UnassignedChannelRpn,
    MasterChannelNoteIgnored,
    OrphanNoteOff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolViolation {
    pub kind: ProtocolViolationKind,
    pub channel: u8,
    pub timestamp_tick: u64,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FoldedNoteEvent {
    ZoneConfigured {
        timestamp_tick: u64,
        resolution: ZoneOverlapResolution,
    },
    PitchBendRangeUpdated {
        timestamp_tick: u64,
        zone: MpeZoneId,
        is_master: bool,
        range: PitchBendRange,
    },
    NoteOn {
        timestamp_tick: u64,
        note_id: u64,
        zone: MpeZoneId,
        member_channel: u8,
        pitch: u8,
        velocity: u8,
        snapshot: VoiceModulationSnapshot,
    },
    NoteOff {
        timestamp_tick: u64,
        note_id: u64,
        zone: MpeZoneId,
        member_channel: u8,
        pitch: u8,
        velocity: u8,
        held_by_sustain: bool,
    },
    VoiceStolen {
        timestamp_tick: u64,
        stolen_note_id: u64,
        replacement_note_id: u64,
        zone: MpeZoneId,
        member_channel: u8,
    },
    PerNotePitchBend {
        timestamp_tick: u64,
        note_id: u64,
        zone: MpeZoneId,
        member_channel: u8,
        raw_14bit: u16,
        snapshot: VoiceModulationSnapshot,
    },
    PerNoteTimbre {
        timestamp_tick: u64,
        note_id: u64,
        zone: MpeZoneId,
        member_channel: u8,
        timbre_normalized: f64,
        snapshot: VoiceModulationSnapshot,
    },
    PerNotePressure {
        timestamp_tick: u64,
        note_id: u64,
        zone: MpeZoneId,
        member_channel: u8,
        pressure_normalized: f64,
        snapshot: VoiceModulationSnapshot,
    },
    MasterExpressionBroadcast {
        timestamp_tick: u64,
        zone: MpeZoneId,
        master_state: MasterExpressionState,
        affected_snapshots: Vec<VoiceModulationSnapshot>,
    },
    ProtocolViolation(ProtocolViolation),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SingleChannelFoldedEvent {
    pub target_channel: u8,
    pub note_id: Option<u64>,
    pub source_channel: u8,
    pub event: FoldedNoteEvent,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeAuditReport {
    pub lower_member_count: u8,
    pub upper_member_count: u8,
    pub total_notes_allocated: u64,
    pub total_voice_steals: u64,
    pub active_voice_count: usize,
    pub released_voice_count: usize,
    pub peak_active_voices: usize,
    pub lower_zone_utilization: f64,
    pub upper_zone_utilization: f64,
    pub overall_channel_utilization: f64,
    pub violations: Vec<ProtocolViolation>,
    pub violation_counts: BTreeMap<ProtocolViolationKind, u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RpnRegister {
    msb: u8,
    lsb: u8,
    pending_pb_semitones: Option<u8>,
}

impl Default for RpnRegister {
    fn default() -> Self {
        Self {
            msb: MIDI_DATA_MAX,
            lsb: MIDI_DATA_MAX,
            pending_pb_semitones: None,
        }
    }
}

impl RpnRegister {
    fn current_rpn(self) -> u16 {
        (u16::from(self.msb) << 8) | u16::from(self.lsb)
    }
}

#[derive(Debug, Clone)]
pub struct MpeRouterEngine {
    layout: MpeZoneLayout,
    slots: Vec<MemberChannelSlot>,
    rpn_registers: Vec<RpnRegister>,
    master_lower: MasterExpressionState,
    master_upper: MasterExpressionState,
    timbre_smoothing_alpha: f64,
    next_note_id: u64,
    total_notes_allocated: u64,
    total_voice_steals: u64,
    peak_active_voices: usize,
    violations: Vec<ProtocolViolation>,
    violation_counts: BTreeMap<ProtocolViolationKind, u64>,
}

impl Default for MpeRouterEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl MpeRouterEngine {
    pub fn new() -> Self {
        let slots = (0..MIDI_CHANNEL_COUNT as u8)
            .map(MemberChannelSlot::free)
            .collect();
        let rpn_registers = vec![RpnRegister::default(); MIDI_CHANNEL_COUNT];
        Self {
            layout: MpeZoneLayout::new(),
            slots,
            rpn_registers,
            master_lower: MasterExpressionState::neutral(),
            master_upper: MasterExpressionState::neutral(),
            timbre_smoothing_alpha: 1.0,
            next_note_id: 1,
            total_notes_allocated: 0,
            total_voice_steals: 0,
            peak_active_voices: 0,
            violations: Vec::new(),
            violation_counts: BTreeMap::new(),
        }
    }

    pub fn set_timbre_smoothing_alpha(&mut self, alpha: f64) -> Result<(), MpeSpecError> {
        if !alpha.is_finite() || alpha <= 0.0 || alpha > 1.0 {
            return Err(MpeSpecError::InvalidSmoothingFactor { alpha });
        }
        self.timbre_smoothing_alpha = alpha;
        Ok(())
    }

    pub fn timbre_smoothing_alpha(&self) -> f64 {
        self.timbre_smoothing_alpha
    }

    pub fn layout(&self) -> &MpeZoneLayout {
        &self.layout
    }

    pub fn master_expression(&self, zone: MpeZoneId) -> MasterExpressionState {
        match zone {
            MpeZoneId::Lower => self.master_lower,
            MpeZoneId::Upper => self.master_upper,
        }
    }

    fn master_expression_mut(&mut self, zone: MpeZoneId) -> &mut MasterExpressionState {
        match zone {
            MpeZoneId::Lower => &mut self.master_lower,
            MpeZoneId::Upper => &mut self.master_upper,
        }
    }

    pub fn slot(&self, channel: u8) -> Result<&MemberChannelSlot, MpeSpecError> {
        validate_channel(channel)?;
        Ok(&self.slots[usize::from(channel)])
    }

    pub fn configure_zone_mcm(
        &mut self,
        zone: MpeZoneId,
        member_count: u8,
    ) -> Result<ZoneOverlapResolution, MpeSpecError> {
        let resolution = self.layout.apply_mcm(zone, member_count)?;
        for evicted_ch in &resolution.evicted_channels {
            self.slots[usize::from(*evicted_ch)].reset_to_free();
        }
        if member_count == 0 {
            *self.master_expression_mut(zone) = MasterExpressionState::neutral();
        }
        if let Some(other) = resolution.adjusted_other_zone
            && resolution.new_other_member_count == 0
        {
            *self.master_expression_mut(other) = MasterExpressionState::neutral();
        }
        Ok(resolution)
    }

    pub fn allocate_member_channel(
        &mut self,
        zone: MpeZoneId,
        pitch: u8,
        velocity: u8,
        timestamp_tick: u64,
        policy: VoiceStealingPolicy,
    ) -> Result<AllocationOutcome, MpeSpecError> {
        validate_data_byte(pitch)?;
        validate_data_byte(velocity)?;
        let members = self.layout.zone(zone).member_channels();
        if members.is_empty() {
            return Err(MpeSpecError::ZoneDisabled { zone });
        }

        let mut selected_channel: Option<u8> = None;
        let mut reused_released = false;
        let mut stolen_note_id: Option<u64> = None;

        if policy == VoiceStealingPolicy::SamePitchReuse {
            for ch in &members {
                let slot = &self.slots[usize::from(*ch)];
                if slot.pitch == Some(pitch)
                    && matches!(
                        slot.state,
                        ChannelLifecycleState::Active | ChannelLifecycleState::Released
                    )
                {
                    selected_channel = Some(*ch);
                    if slot.state == ChannelLifecycleState::Active {
                        stolen_note_id = slot.note_id;
                    } else {
                        reused_released = true;
                    }
                    break;
                }
            }
        }

        if selected_channel.is_none() {
            for ch in &members {
                if self.slots[usize::from(*ch)].state == ChannelLifecycleState::Free {
                    selected_channel = Some(*ch);
                    break;
                }
            }
        }

        if selected_channel.is_none() {
            let mut earliest_released: Option<(u64, u8)> = None;
            for ch in &members {
                let slot = &self.slots[usize::from(*ch)];
                if slot.state == ChannelLifecycleState::Released {
                    let candidate = (slot.released_at_tick, *ch);
                    if earliest_released.is_none_or(|best| candidate < best) {
                        earliest_released = Some(candidate);
                    }
                }
            }
            if let Some((_, ch)) = earliest_released {
                selected_channel = Some(ch);
                reused_released = true;
            }
        }

        if selected_channel.is_none() {
            let victim = match policy {
                VoiceStealingPolicy::OldestActive | VoiceStealingPolicy::SamePitchReuse => {
                    let mut oldest: Option<(u64, u64, u8)> = None;
                    for ch in &members {
                        let slot = &self.slots[usize::from(*ch)];
                        let candidate = (
                            slot.allocated_at_tick,
                            slot.note_id.unwrap_or(u64::MAX),
                            *ch,
                        );
                        if oldest.is_none_or(|best| candidate < best) {
                            oldest = Some(candidate);
                        }
                    }
                    oldest.map(|(_, _, ch)| ch)
                }
                VoiceStealingPolicy::LowestVelocity => {
                    let mut quietest: Option<(u8, u64, u8)> = None;
                    for ch in &members {
                        let slot = &self.slots[usize::from(*ch)];
                        let candidate = (slot.velocity, slot.allocated_at_tick, *ch);
                        if quietest.is_none_or(|best| candidate < best) {
                            quietest = Some(candidate);
                        }
                    }
                    quietest.map(|(_, _, ch)| ch)
                }
            };

            if let Some(ch) = victim {
                selected_channel = Some(ch);
                stolen_note_id = self.slots[usize::from(ch)].note_id;
            }
        }

        let target_channel = match selected_channel {
            Some(ch) => ch,
            None => return Err(MpeSpecError::ZoneDisabled { zone }),
        };

        let note_id = self.next_note_id;
        self.next_note_id = self.next_note_id.saturating_add(1);
        self.total_notes_allocated = self.total_notes_allocated.saturating_add(1);
        if stolen_note_id.is_some() {
            self.total_voice_steals = self.total_voice_steals.saturating_add(1);
        }

        let slot = &mut self.slots[usize::from(target_channel)];
        let had_prior_state = slot.state != ChannelLifecycleState::Free;
        slot.state = ChannelLifecycleState::Active;
        slot.note_id = Some(note_id);
        slot.pitch = Some(pitch);
        slot.velocity = velocity;
        slot.allocated_at_tick = timestamp_tick;
        slot.released_at_tick = 0;
        slot.sustain_held = false;
        slot.expression = PerNoteExpressionState::neutral();

        self.refresh_peak_active();

        Ok(AllocationOutcome {
            note_id,
            zone,
            member_channel: target_channel,
            pitch,
            velocity,
            stolen_note_id,
            reused_released_channel: reused_released,
            expression_reset: had_prior_state,
        })
    }

    pub fn release_note(
        &mut self,
        note_id: u64,
        timestamp_tick: u64,
    ) -> Result<ReleaseOutcome, MpeSpecError> {
        let mut found_channel: Option<u8> = None;
        for slot in &self.slots {
            if slot.note_id == Some(note_id) && slot.state == ChannelLifecycleState::Active {
                found_channel = Some(slot.channel);
                break;
            }
        }
        let ch = match found_channel {
            Some(c) => c,
            None => return Err(MpeSpecError::NoteNotFound { note_id }),
        };
        let zone = match self.layout.channel_role(ch)? {
            ChannelRole::Member(z) => z,
            _ => return Err(MpeSpecError::NoteNotFound { note_id }),
        };
        let sustain_on = self.master_expression(zone).sustain_pedal;
        let slot = &mut self.slots[usize::from(ch)];
        if sustain_on {
            slot.sustain_held = true;
            slot.released_at_tick = timestamp_tick;
            Ok(ReleaseOutcome {
                note_id,
                zone,
                member_channel: ch,
                held_by_sustain: true,
            })
        } else {
            slot.state = ChannelLifecycleState::Released;
            slot.sustain_held = false;
            slot.released_at_tick = timestamp_tick;
            Ok(ReleaseOutcome {
                note_id,
                zone,
                member_channel: ch,
                held_by_sustain: false,
            })
        }
    }

    pub fn voice_snapshot(&self, note_id: u64) -> Result<VoiceModulationSnapshot, MpeSpecError> {
        for slot in &self.slots {
            if slot.note_id == Some(note_id)
                && let Some(pitch) = slot.pitch
                && let ChannelRole::Member(zone) = self.layout.channel_role(slot.channel)?
            {
                return Ok(self.build_snapshot(zone, slot, note_id, pitch));
            }
        }
        Err(MpeSpecError::NoteNotFound { note_id })
    }

    pub fn active_snapshots_for_zone(&self, zone: MpeZoneId) -> Vec<VoiceModulationSnapshot> {
        let mut out = Vec::new();
        for ch in self.layout.zone(zone).member_channels() {
            let slot = &self.slots[usize::from(ch)];
            if slot.state == ChannelLifecycleState::Active
                && let (Some(note_id), Some(pitch)) = (slot.note_id, slot.pitch)
            {
                out.push(self.build_snapshot(zone, slot, note_id, pitch));
            }
        }
        out
    }

    pub fn process_raw_bytes(
        &mut self,
        bytes: &[u8],
        timestamp_tick: u64,
    ) -> Result<Vec<FoldedNoteEvent>, MpeSpecError> {
        let msg = MidiChannelMessage::from_raw_bytes(bytes)?;
        self.process_message(msg, timestamp_tick)
    }

    pub fn process_message(
        &mut self,
        msg: MidiChannelMessage,
        timestamp_tick: u64,
    ) -> Result<Vec<FoldedNoteEvent>, MpeSpecError> {
        match msg {
            MidiChannelMessage::NoteOn {
                channel,
                pitch,
                velocity,
            } => {
                validate_channel(channel)?;
                validate_data_byte(pitch)?;
                validate_data_byte(velocity)?;
                if velocity == 0 {
                    return self.handle_inbound_note_off(channel, pitch, 0, timestamp_tick);
                }
                self.handle_inbound_note_on(channel, pitch, velocity, timestamp_tick)
            }
            MidiChannelMessage::NoteOff {
                channel,
                pitch,
                velocity,
            } => {
                validate_channel(channel)?;
                validate_data_byte(pitch)?;
                validate_data_byte(velocity)?;
                self.handle_inbound_note_off(channel, pitch, velocity, timestamp_tick)
            }
            MidiChannelMessage::ControlChange {
                channel,
                controller,
                value,
            } => {
                validate_channel(channel)?;
                validate_data_byte(controller)?;
                validate_data_byte(value)?;
                self.handle_control_change(channel, controller, value, timestamp_tick)
            }
            MidiChannelMessage::ChannelPressure { channel, pressure } => {
                validate_channel(channel)?;
                validate_data_byte(pressure)?;
                self.handle_channel_pressure(channel, pressure, timestamp_tick)
            }
            MidiChannelMessage::PitchBend {
                channel,
                value_14bit,
            } => {
                validate_channel(channel)?;
                if value_14bit > PITCH_BEND_MAX {
                    return Err(MpeSpecError::InvalidPitchBend14Bit { value: value_14bit });
                }
                self.handle_pitch_bend(channel, value_14bit, timestamp_tick)
            }
        }
    }

    pub fn fold_stream_to_single_channel(
        &mut self,
        messages: &[(u64, MidiChannelMessage)],
        target_channel: u8,
    ) -> Result<Vec<SingleChannelFoldedEvent>, MpeSpecError> {
        validate_channel(target_channel)?;
        let mut folded = Vec::new();
        for (tick, msg) in messages {
            let source_channel = match msg {
                MidiChannelMessage::NoteOn { channel, .. }
                | MidiChannelMessage::NoteOff { channel, .. }
                | MidiChannelMessage::ControlChange { channel, .. }
                | MidiChannelMessage::ChannelPressure { channel, .. }
                | MidiChannelMessage::PitchBend { channel, .. } => *channel,
            };
            let events = self.process_message(*msg, *tick)?;
            for event in events {
                let note_id = match &event {
                    FoldedNoteEvent::NoteOn { note_id, .. }
                    | FoldedNoteEvent::NoteOff { note_id, .. }
                    | FoldedNoteEvent::PerNotePitchBend { note_id, .. }
                    | FoldedNoteEvent::PerNoteTimbre { note_id, .. }
                    | FoldedNoteEvent::PerNotePressure { note_id, .. } => Some(*note_id),
                    FoldedNoteEvent::VoiceStolen {
                        replacement_note_id,
                        ..
                    } => Some(*replacement_note_id),
                    FoldedNoteEvent::ZoneConfigured { .. }
                    | FoldedNoteEvent::PitchBendRangeUpdated { .. }
                    | FoldedNoteEvent::MasterExpressionBroadcast { .. }
                    | FoldedNoteEvent::ProtocolViolation(_) => None,
                };
                folded.push(SingleChannelFoldedEvent {
                    target_channel,
                    note_id,
                    source_channel,
                    event,
                });
            }
        }
        Ok(folded)
    }

    pub fn audit_report(&self) -> MpeAuditReport {
        let mut active_count = 0usize;
        let mut released_count = 0usize;
        let mut lower_active = 0usize;
        let mut upper_active = 0usize;

        for ch in self.layout.zone(MpeZoneId::Lower).member_channels() {
            match self.slots[usize::from(ch)].state {
                ChannelLifecycleState::Active => {
                    active_count += 1;
                    lower_active += 1;
                }
                ChannelLifecycleState::Released => released_count += 1,
                ChannelLifecycleState::Free => {}
            }
        }

        for ch in self.layout.zone(MpeZoneId::Upper).member_channels() {
            match self.slots[usize::from(ch)].state {
                ChannelLifecycleState::Active => {
                    active_count += 1;
                    upper_active += 1;
                }
                ChannelLifecycleState::Released => released_count += 1,
                ChannelLifecycleState::Free => {}
            }
        }

        let lower_members = self.layout.zone(MpeZoneId::Lower).member_count;
        let upper_members = self.layout.zone(MpeZoneId::Upper).member_count;
        let total_members = usize::from(lower_members) + usize::from(upper_members);

        let lower_util = if lower_members == 0 {
            0.0
        } else {
            lower_active as f64 / f64::from(lower_members)
        };
        let upper_util = if upper_members == 0 {
            0.0
        } else {
            upper_active as f64 / f64::from(upper_members)
        };
        let overall_util = if total_members == 0 {
            0.0
        } else {
            active_count as f64 / total_members as f64
        };

        MpeAuditReport {
            lower_member_count: lower_members,
            upper_member_count: upper_members,
            total_notes_allocated: self.total_notes_allocated,
            total_voice_steals: self.total_voice_steals,
            active_voice_count: active_count,
            released_voice_count: released_count,
            peak_active_voices: self.peak_active_voices,
            lower_zone_utilization: lower_util,
            upper_zone_utilization: upper_util,
            overall_channel_utilization: overall_util,
            violations: self.violations.clone(),
            violation_counts: self.violation_counts.clone(),
        }
    }

    fn handle_inbound_note_on(
        &mut self,
        channel: u8,
        pitch: u8,
        velocity: u8,
        timestamp_tick: u64,
    ) -> Result<Vec<FoldedNoteEvent>, MpeSpecError> {
        let role = self.layout.channel_role(channel)?;
        let zone = match role {
            ChannelRole::Member(z) => z,
            ChannelRole::Master(z) => {
                let v = self.record_violation(
                    ProtocolViolationKind::MasterChannelNoteIgnored,
                    channel,
                    timestamp_tick,
                    format!(
                        "主通道 {}（{}）收到音符开启消息，按 MPE 规范忽略",
                        channel,
                        z.label_zh()
                    ),
                );
                return Ok(vec![FoldedNoteEvent::ProtocolViolation(v)]);
            }
            ChannelRole::Unassigned => {
                let v = self.record_violation(
                    ProtocolViolationKind::UnassignedChannelNote,
                    channel,
                    timestamp_tick,
                    format!(
                        "未分配通道 {} 收到音符开启消息，当前无所属 MPE 分区",
                        channel
                    ),
                );
                return Ok(vec![FoldedNoteEvent::ProtocolViolation(v)]);
            }
        };

        let mut events = Vec::new();
        let note_id = self.next_note_id;
        self.next_note_id = self.next_note_id.saturating_add(1);
        self.total_notes_allocated = self.total_notes_allocated.saturating_add(1);

        let previous_active = {
            let slot = &self.slots[usize::from(channel)];
            if slot.state == ChannelLifecycleState::Active {
                slot.note_id
            } else {
                None
            }
        };

        if let Some(stolen_id) = previous_active {
            self.total_voice_steals = self.total_voice_steals.saturating_add(1);
            events.push(FoldedNoteEvent::VoiceStolen {
                timestamp_tick,
                stolen_note_id: stolen_id,
                replacement_note_id: note_id,
                zone,
                member_channel: channel,
            });
        }

        let slot = &mut self.slots[usize::from(channel)];
        slot.state = ChannelLifecycleState::Active;
        slot.note_id = Some(note_id);
        slot.pitch = Some(pitch);
        slot.velocity = velocity;
        slot.allocated_at_tick = timestamp_tick;
        slot.released_at_tick = 0;
        slot.sustain_held = false;
        slot.expression = PerNoteExpressionState::neutral();

        self.refresh_peak_active();

        let snapshot = self.build_snapshot(zone, &self.slots[usize::from(channel)], note_id, pitch);
        events.push(FoldedNoteEvent::NoteOn {
            timestamp_tick,
            note_id,
            zone,
            member_channel: channel,
            pitch,
            velocity,
            snapshot,
        });
        Ok(events)
    }

    fn handle_inbound_note_off(
        &mut self,
        channel: u8,
        pitch: u8,
        velocity: u8,
        timestamp_tick: u64,
    ) -> Result<Vec<FoldedNoteEvent>, MpeSpecError> {
        let role = self.layout.channel_role(channel)?;
        let zone = match role {
            ChannelRole::Member(z) => z,
            ChannelRole::Master(_) | ChannelRole::Unassigned => {
                let v = self.record_violation(
                    ProtocolViolationKind::OrphanNoteOff,
                    channel,
                    timestamp_tick,
                    format!("通道 {} 收到无对应活跃音符的音符关闭消息", channel),
                );
                return Ok(vec![FoldedNoteEvent::ProtocolViolation(v)]);
            }
        };

        let active_note = {
            let slot = &self.slots[usize::from(channel)];
            if slot.state == ChannelLifecycleState::Active && slot.pitch == Some(pitch) {
                slot.note_id
            } else {
                None
            }
        };

        let note_id = match active_note {
            Some(id) => id,
            None => {
                let v = self.record_violation(
                    ProtocolViolationKind::OrphanNoteOff,
                    channel,
                    timestamp_tick,
                    format!(
                        "成员通道 {} 收到与当前活跃音高不匹配的音符关闭消息（音高 {}）",
                        channel, pitch
                    ),
                );
                return Ok(vec![FoldedNoteEvent::ProtocolViolation(v)]);
            }
        };

        let sustain_on = self.master_expression(zone).sustain_pedal;
        let slot = &mut self.slots[usize::from(channel)];
        if sustain_on {
            slot.sustain_held = true;
            slot.released_at_tick = timestamp_tick;
        } else {
            slot.state = ChannelLifecycleState::Released;
            slot.sustain_held = false;
            slot.released_at_tick = timestamp_tick;
        }

        Ok(vec![FoldedNoteEvent::NoteOff {
            timestamp_tick,
            note_id,
            zone,
            member_channel: channel,
            pitch,
            velocity,
            held_by_sustain: sustain_on,
        }])
    }

    fn handle_control_change(
        &mut self,
        channel: u8,
        controller: u8,
        value: u8,
        timestamp_tick: u64,
    ) -> Result<Vec<FoldedNoteEvent>, MpeSpecError> {
        match controller {
            CC_RPN_MSB => {
                self.rpn_registers[usize::from(channel)].msb = value;
                self.rpn_registers[usize::from(channel)].pending_pb_semitones = None;
                Ok(Vec::new())
            }
            CC_RPN_LSB => {
                self.rpn_registers[usize::from(channel)].lsb = value;
                self.rpn_registers[usize::from(channel)].pending_pb_semitones = None;
                Ok(Vec::new())
            }
            CC_DATA_ENTRY_MSB => self.handle_rpn_data_entry_msb(channel, value, timestamp_tick),
            CC_DATA_ENTRY_LSB => self.handle_rpn_data_entry_lsb(channel, value, timestamp_tick),
            CC_SUSTAIN_PEDAL => self.handle_sustain_cc(channel, value, timestamp_tick),
            CC_TIMBRE_MSB => self.handle_timbre_msb(channel, value, timestamp_tick),
            CC_TIMBRE_LSB => self.handle_timbre_lsb(channel, value, timestamp_tick),
            _ => Ok(Vec::new()),
        }
    }

    fn handle_rpn_data_entry_msb(
        &mut self,
        channel: u8,
        value: u8,
        timestamp_tick: u64,
    ) -> Result<Vec<FoldedNoteEvent>, MpeSpecError> {
        let rpn = self.rpn_registers[usize::from(channel)].current_rpn();
        match rpn {
            RPN_MPE_CONFIG => {
                let target_zone = match channel {
                    LOWER_MASTER_CHANNEL => MpeZoneId::Lower,
                    UPPER_MASTER_CHANNEL => MpeZoneId::Upper,
                    _ => {
                        let v = self.record_violation(
                            ProtocolViolationKind::MemberChannelMcm,
                            channel,
                            timestamp_tick,
                            format!(
                                "通道 {} 误发 MPE 配置消息（RPN 0x0006），仅主通道 0 或 15 允许下发",
                                channel
                            ),
                        );
                        return Ok(vec![FoldedNoteEvent::ProtocolViolation(v)]);
                    }
                };
                if value > MAX_SINGLE_ZONE_MEMBERS {
                    let v = self.record_violation(
                        ProtocolViolationKind::InvalidMcmMemberCount,
                        channel,
                        timestamp_tick,
                        format!(
                            "主通道 {} 下发的 MPE 成员通道数量无效：{}（最大允许 15）",
                            channel, value
                        ),
                    );
                    return Ok(vec![FoldedNoteEvent::ProtocolViolation(v)]);
                }
                let resolution = self.configure_zone_mcm(target_zone, value)?;
                Ok(vec![FoldedNoteEvent::ZoneConfigured {
                    timestamp_tick,
                    resolution,
                }])
            }
            RPN_PITCH_BEND_RANGE => {
                let range = PitchBendRange::new(value, 0)?;
                self.rpn_registers[usize::from(channel)].pending_pb_semitones = Some(value);
                self.apply_pitch_bend_range_for_channel(channel, range, timestamp_tick)
            }
            RPN_NULL | _ => Ok(Vec::new()),
        }
    }

    fn handle_rpn_data_entry_lsb(
        &mut self,
        channel: u8,
        value: u8,
        timestamp_tick: u64,
    ) -> Result<Vec<FoldedNoteEvent>, MpeSpecError> {
        let rpn = self.rpn_registers[usize::from(channel)].current_rpn();
        if rpn != RPN_PITCH_BEND_RANGE {
            return Ok(Vec::new());
        }
        let semitones = match self.rpn_registers[usize::from(channel)].pending_pb_semitones {
            Some(s) => s,
            None => match self.layout.channel_role(channel)? {
                ChannelRole::Master(z) => self.layout.zone(z).master_pitch_bend_range.semitones(),
                ChannelRole::Member(z) => self.layout.zone(z).member_pitch_bend_range.semitones(),
                ChannelRole::Unassigned => DEFAULT_MEMBER_BEND_SEMITONES,
            },
        };
        let range = PitchBendRange::new(semitones, value)?;
        self.apply_pitch_bend_range_for_channel(channel, range, timestamp_tick)
    }

    fn apply_pitch_bend_range_for_channel(
        &mut self,
        channel: u8,
        range: PitchBendRange,
        timestamp_tick: u64,
    ) -> Result<Vec<FoldedNoteEvent>, MpeSpecError> {
        match self.layout.channel_role(channel)? {
            ChannelRole::Master(zone) => {
                self.layout.set_master_pitch_bend_range(zone, range)?;
                let raw = self.master_expression(zone).pitch_bend_raw;
                let semitones = range.bend_14bit_to_semitones(raw)?;
                self.master_expression_mut(zone).pitch_bend_semitones = semitones;
                Ok(vec![FoldedNoteEvent::PitchBendRangeUpdated {
                    timestamp_tick,
                    zone,
                    is_master: true,
                    range,
                }])
            }
            ChannelRole::Member(zone) => {
                self.layout.set_member_pitch_bend_range(zone, range)?;
                for ch in self.layout.zone(zone).member_channels() {
                    let raw = self.slots[usize::from(ch)].expression.pitch_bend_raw;
                    let semitones = range.bend_14bit_to_semitones(raw)?;
                    self.slots[usize::from(ch)].expression.pitch_bend_semitones = semitones;
                }
                Ok(vec![FoldedNoteEvent::PitchBendRangeUpdated {
                    timestamp_tick,
                    zone,
                    is_master: false,
                    range,
                }])
            }
            ChannelRole::Unassigned => {
                let v = self.record_violation(
                    ProtocolViolationKind::UnassignedChannelRpn,
                    channel,
                    timestamp_tick,
                    format!("未分配通道 {} 收到弯音范围配置消息（RPN 0x0000）", channel),
                );
                Ok(vec![FoldedNoteEvent::ProtocolViolation(v)])
            }
        }
    }

    fn handle_sustain_cc(
        &mut self,
        channel: u8,
        value: u8,
        timestamp_tick: u64,
    ) -> Result<Vec<FoldedNoteEvent>, MpeSpecError> {
        let zone = match self.layout.channel_role(channel)? {
            ChannelRole::Master(z) => z,
            _ => return Ok(Vec::new()),
        };

        let was_on = self.master_expression(zone).sustain_pedal;
        let is_on = value >= 64;
        {
            let master = self.master_expression_mut(zone);
            master.sustain_raw = value;
            master.sustain_pedal = is_on;
        }

        let mut events = Vec::new();
        if was_on && !is_on {
            for ch in self.layout.zone(zone).member_channels() {
                let slot = &mut self.slots[usize::from(ch)];
                if slot.state == ChannelLifecycleState::Active && slot.sustain_held {
                    slot.state = ChannelLifecycleState::Released;
                    slot.sustain_held = false;
                    slot.released_at_tick = timestamp_tick;
                    if let (Some(note_id), Some(pitch)) = (slot.note_id, slot.pitch) {
                        events.push(FoldedNoteEvent::NoteOff {
                            timestamp_tick,
                            note_id,
                            zone,
                            member_channel: ch,
                            pitch,
                            velocity: 0,
                            held_by_sustain: false,
                        });
                    }
                }
            }
        }

        let master_state = self.master_expression(zone);
        let affected_snapshots = self.active_snapshots_for_zone(zone);
        events.push(FoldedNoteEvent::MasterExpressionBroadcast {
            timestamp_tick,
            zone,
            master_state,
            affected_snapshots,
        });
        Ok(events)
    }

    fn handle_timbre_msb(
        &mut self,
        channel: u8,
        value: u8,
        timestamp_tick: u64,
    ) -> Result<Vec<FoldedNoteEvent>, MpeSpecError> {
        let target = f64::from(value) / f64::from(MIDI_DATA_MAX);
        match self.layout.channel_role(channel)? {
            ChannelRole::Master(zone) => {
                let alpha = self.timbre_smoothing_alpha;
                let master = self.master_expression_mut(zone);
                master.timbre_msb = value;
                master.timbre_lsb = 0;
                master.timbre_normalized = smooth_value(master.timbre_normalized, target, alpha);
                let master_state = *master;
                let affected_snapshots = self.active_snapshots_for_zone(zone);
                Ok(vec![FoldedNoteEvent::MasterExpressionBroadcast {
                    timestamp_tick,
                    zone,
                    master_state,
                    affected_snapshots,
                }])
            }
            ChannelRole::Member(zone) => {
                let alpha = self.timbre_smoothing_alpha;
                let slot = &mut self.slots[usize::from(channel)];
                slot.expression.timbre_msb = value;
                slot.expression.timbre_lsb = 0;
                slot.expression.timbre_normalized =
                    smooth_value(slot.expression.timbre_normalized, target, alpha);
                let timbre_normalized = slot.expression.timbre_normalized;
                if slot.state == ChannelLifecycleState::Active
                    && let (Some(note_id), Some(pitch)) = (slot.note_id, slot.pitch)
                {
                    let snapshot = self.build_snapshot(
                        zone,
                        &self.slots[usize::from(channel)],
                        note_id,
                        pitch,
                    );
                    return Ok(vec![FoldedNoteEvent::PerNoteTimbre {
                        timestamp_tick,
                        note_id,
                        zone,
                        member_channel: channel,
                        timbre_normalized,
                        snapshot,
                    }]);
                }
                Ok(Vec::new())
            }
            ChannelRole::Unassigned => Ok(Vec::new()),
        }
    }

    fn handle_timbre_lsb(
        &mut self,
        channel: u8,
        value: u8,
        timestamp_tick: u64,
    ) -> Result<Vec<FoldedNoteEvent>, MpeSpecError> {
        match self.layout.channel_role(channel)? {
            ChannelRole::Master(zone) => {
                let alpha = self.timbre_smoothing_alpha;
                let master = self.master_expression_mut(zone);
                master.timbre_lsb = value;
                let raw_14bit = (u16::from(master.timbre_msb) << 7) | u16::from(value);
                let target = f64::from(raw_14bit) / f64::from(PITCH_BEND_MAX);
                master.timbre_normalized = smooth_value(master.timbre_normalized, target, alpha);
                let master_state = *master;
                let affected_snapshots = self.active_snapshots_for_zone(zone);
                Ok(vec![FoldedNoteEvent::MasterExpressionBroadcast {
                    timestamp_tick,
                    zone,
                    master_state,
                    affected_snapshots,
                }])
            }
            ChannelRole::Member(zone) => {
                let alpha = self.timbre_smoothing_alpha;
                let slot = &mut self.slots[usize::from(channel)];
                slot.expression.timbre_lsb = value;
                let raw_14bit = (u16::from(slot.expression.timbre_msb) << 7) | u16::from(value);
                let target = f64::from(raw_14bit) / f64::from(PITCH_BEND_MAX);
                slot.expression.timbre_normalized =
                    smooth_value(slot.expression.timbre_normalized, target, alpha);
                let timbre_normalized = slot.expression.timbre_normalized;
                if slot.state == ChannelLifecycleState::Active
                    && let (Some(note_id), Some(pitch)) = (slot.note_id, slot.pitch)
                {
                    let snapshot = self.build_snapshot(
                        zone,
                        &self.slots[usize::from(channel)],
                        note_id,
                        pitch,
                    );
                    return Ok(vec![FoldedNoteEvent::PerNoteTimbre {
                        timestamp_tick,
                        note_id,
                        zone,
                        member_channel: channel,
                        timbre_normalized,
                        snapshot,
                    }]);
                }
                Ok(Vec::new())
            }
            ChannelRole::Unassigned => Ok(Vec::new()),
        }
    }

    fn handle_channel_pressure(
        &mut self,
        channel: u8,
        pressure: u8,
        timestamp_tick: u64,
    ) -> Result<Vec<FoldedNoteEvent>, MpeSpecError> {
        let normalized = f64::from(pressure) / f64::from(MIDI_DATA_MAX);
        match self.layout.channel_role(channel)? {
            ChannelRole::Master(zone) => {
                let master = self.master_expression_mut(zone);
                master.pressure_raw = pressure;
                master.pressure_normalized = normalized;
                let master_state = *master;
                let affected_snapshots = self.active_snapshots_for_zone(zone);
                Ok(vec![FoldedNoteEvent::MasterExpressionBroadcast {
                    timestamp_tick,
                    zone,
                    master_state,
                    affected_snapshots,
                }])
            }
            ChannelRole::Member(zone) => {
                let slot = &mut self.slots[usize::from(channel)];
                slot.expression.pressure_raw = pressure;
                slot.expression.pressure_normalized = normalized;
                if slot.state == ChannelLifecycleState::Active
                    && let (Some(note_id), Some(pitch)) = (slot.note_id, slot.pitch)
                {
                    let snapshot = self.build_snapshot(
                        zone,
                        &self.slots[usize::from(channel)],
                        note_id,
                        pitch,
                    );
                    return Ok(vec![FoldedNoteEvent::PerNotePressure {
                        timestamp_tick,
                        note_id,
                        zone,
                        member_channel: channel,
                        pressure_normalized: normalized,
                        snapshot,
                    }]);
                }
                Ok(Vec::new())
            }
            ChannelRole::Unassigned => Ok(Vec::new()),
        }
    }

    fn handle_pitch_bend(
        &mut self,
        channel: u8,
        value_14bit: u16,
        timestamp_tick: u64,
    ) -> Result<Vec<FoldedNoteEvent>, MpeSpecError> {
        match self.layout.channel_role(channel)? {
            ChannelRole::Master(zone) => {
                let range = self.layout.zone(zone).master_pitch_bend_range;
                let semitones = range.bend_14bit_to_semitones(value_14bit)?;
                let master = self.master_expression_mut(zone);
                master.pitch_bend_raw = value_14bit;
                master.pitch_bend_semitones = semitones;
                let master_state = *master;
                let affected_snapshots = self.active_snapshots_for_zone(zone);
                Ok(vec![FoldedNoteEvent::MasterExpressionBroadcast {
                    timestamp_tick,
                    zone,
                    master_state,
                    affected_snapshots,
                }])
            }
            ChannelRole::Member(zone) => {
                let range = self.layout.zone(zone).member_pitch_bend_range;
                let semitones = range.bend_14bit_to_semitones(value_14bit)?;
                let slot = &mut self.slots[usize::from(channel)];
                slot.expression.pitch_bend_raw = value_14bit;
                slot.expression.pitch_bend_semitones = semitones;
                if slot.state == ChannelLifecycleState::Active
                    && let (Some(note_id), Some(pitch)) = (slot.note_id, slot.pitch)
                {
                    let snapshot = self.build_snapshot(
                        zone,
                        &self.slots[usize::from(channel)],
                        note_id,
                        pitch,
                    );
                    return Ok(vec![FoldedNoteEvent::PerNotePitchBend {
                        timestamp_tick,
                        note_id,
                        zone,
                        member_channel: channel,
                        raw_14bit: value_14bit,
                        snapshot,
                    }]);
                }
                Ok(Vec::new())
            }
            ChannelRole::Unassigned => Ok(Vec::new()),
        }
    }

    fn build_snapshot(
        &self,
        zone: MpeZoneId,
        slot: &MemberChannelSlot,
        note_id: u64,
        pitch: u8,
    ) -> VoiceModulationSnapshot {
        let master = self.master_expression(zone);
        let member_pb = slot.expression.pitch_bend_semitones;
        let master_pb = master.pitch_bend_semitones;
        let member_timbre = slot.expression.timbre_normalized;
        let master_timbre = master.timbre_normalized;
        let member_pressure = slot.expression.pressure_normalized;
        let master_pressure = master.pressure_normalized;
        VoiceModulationSnapshot {
            note_id,
            zone,
            member_channel: slot.channel,
            pitch,
            velocity: slot.velocity,
            state: slot.state,
            sustain_held: slot.sustain_held,
            member_pitch_bend_semitones: member_pb,
            master_pitch_bend_semitones: master_pb,
            combined_pitch_bend_semitones: member_pb + master_pb,
            member_timbre,
            master_timbre,
            combined_timbre: (member_timbre + master_timbre).clamp(0.0, 1.0),
            member_pressure,
            master_pressure,
            combined_pressure: (member_pressure + master_pressure).clamp(0.0, 1.0),
        }
    }

    fn refresh_peak_active(&mut self) {
        let active = self
            .slots
            .iter()
            .filter(|s| s.state == ChannelLifecycleState::Active)
            .count();
        if active > self.peak_active_voices {
            self.peak_active_voices = active;
        }
    }

    fn record_violation(
        &mut self,
        kind: ProtocolViolationKind,
        channel: u8,
        timestamp_tick: u64,
        detail_zh: String,
    ) -> ProtocolViolation {
        let entry = self.violation_counts.entry(kind).or_insert(0);
        *entry = entry.saturating_add(1);
        let violation = ProtocolViolation {
            kind,
            channel,
            timestamp_tick,
            detail_zh,
        };
        self.violations.push(violation.clone());
        violation
    }
}

fn smooth_value(previous: f64, target: f64, alpha: f64) -> f64 {
    previous + alpha * (target - previous)
}

#[cfg(test)]
mod tests;
