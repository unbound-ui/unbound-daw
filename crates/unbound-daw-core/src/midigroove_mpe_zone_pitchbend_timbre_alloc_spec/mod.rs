use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIDI_CHANNEL_MIN: u8 = 1;
const MIDI_CHANNEL_MAX: u8 = 16;
const LOWER_MASTER_CHANNEL: u8 = 1;
const UPPER_MASTER_CHANNEL: u8 = 16;
const PITCH_BEND_MIN: u16 = 0;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_MAX: u16 = 16383;
const PITCH_BEND_RANGE_MAX: u8 = 96;
const MIDI_DATA_MAX: u8 = 127;
const DEFAULT_MASTER_BEND_RANGE: u8 = 2;
const DEFAULT_MEMBER_BEND_RANGE: u8 = 48;
const DEFAULT_TIMBRE_CC: u8 = 74;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeAllocError {
    InvalidChannel(u8),
    InvalidMemberCount {
        zone: MpeZoneId,
        count: u8,
    },
    InvalidPitchBendValue(u16),
    InvalidPitchBendRange(u8),
    InvalidMidiDataByte(u8),
    InvalidTimbreCc(u8),
    InvalidVelocity(u8),
    NonFiniteSemitones,
    ZoneOverlap {
        lower_members: u8,
        upper_members: u8,
    },
    ZoneMismatch {
        expected: MpeZoneId,
        actual: MpeZoneId,
    },
    ZoneDisabled(MpeZoneId),
    NoAvailableChannel(MpeZoneId),
    VoiceNotFound(VoiceToken),
    VoiceAlreadyReleased(VoiceToken),
    ChannelNotInZone {
        channel: MidiChannel,
        zone: MpeZoneId,
    },
}

impl fmt::Display for MpeAllocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "无效的 MIDI 声道编号：{}，必须在 1..=16 范围内", ch)
            }
            Self::InvalidMemberCount { zone, count } => {
                write!(
                    f,
                    "分区 {} 的成员声道数量 {} 无效，必须在 0..=15 范围内",
                    zone, count
                )
            }
            Self::InvalidPitchBendValue(val) => {
                write!(f, "无效的弯音值：{}，必须在 0..=16383 范围内", val)
            }
            Self::InvalidPitchBendRange(range) => {
                write!(f, "无效的弯音半音范围：{}，必须在 0..=96 范围内", range)
            }
            Self::InvalidMidiDataByte(val) => {
                write!(
                    f,
                    "无效的 MIDI 7 位数据字节：{}，必须在 0..=127 范围内",
                    val
                )
            }
            Self::InvalidTimbreCc(cc) => {
                write!(f, "无效的音色控制编号：{}，必须在 0..=127 范围内", cc)
            }
            Self::InvalidVelocity(vel) => {
                write!(f, "无效的力度值：{}，必须在 0..=127 范围内", vel)
            }
            Self::NonFiniteSemitones => write!(f, "弯音半音偏移必须为有限浮点数"),
            Self::ZoneOverlap {
                lower_members,
                upper_members,
            } => {
                write!(
                    f,
                    "下分区成员数 {} 与上分区成员数 {} 存在声道冲突，双分区同时启用时合计不得超过 14",
                    lower_members, upper_members
                )
            }
            Self::ZoneMismatch { expected, actual } => {
                write!(f, "分区配置不匹配：期望 {}，实际为 {}", expected, actual)
            }
            Self::ZoneDisabled(zone) => write!(f, "分区 {} 当前未启用", zone),
            Self::NoAvailableChannel(zone) => write!(f, "分区 {} 没有可分配的空闲成员声道", zone),
            Self::VoiceNotFound(token) => write!(f, "未找到声部令牌 {}", token.value()),
            Self::VoiceAlreadyReleased(token) => write!(f, "声部令牌 {} 已经释放", token.value()),
            Self::ChannelNotInZone { channel, zone } => {
                write!(f, "声道 {} 不属于分区 {}", channel.to_one_based(), zone)
            }
        }
    }
}

impl std::error::Error for MpeAllocError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn from_one_based(channel: u8) -> Result<Self, MpeAllocError> {
        if !(MIDI_CHANNEL_MIN..=MIDI_CHANNEL_MAX).contains(&channel) {
            return Err(MpeAllocError::InvalidChannel(channel));
        }
        Ok(Self(channel))
    }

    pub fn from_zero_based(channel: u8) -> Result<Self, MpeAllocError> {
        if channel >= MIDI_CHANNEL_MAX {
            return Err(MpeAllocError::InvalidChannel(channel.saturating_add(1)));
        }
        Ok(Self(channel + 1))
    }

    pub fn to_one_based(self) -> u8 {
        self.0
    }

    pub fn to_zero_based(self) -> u8 {
        self.0 - 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MpeZoneId {
    Lower,
    Upper,
}

impl MpeZoneId {
    pub fn master_channel(self) -> MidiChannel {
        match self {
            Self::Lower => MidiChannel(LOWER_MASTER_CHANNEL),
            Self::Upper => MidiChannel(UPPER_MASTER_CHANNEL),
        }
    }
}

impl fmt::Display for MpeZoneId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lower => write!(f, "下分区"),
            Self::Upper => write!(f, "上分区"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchBendValue(u16);

impl PitchBendValue {
    pub fn center() -> Self {
        Self(PITCH_BEND_CENTER)
    }

    pub fn from_raw(value: u16) -> Result<Self, MpeAllocError> {
        if value > PITCH_BEND_MAX {
            return Err(MpeAllocError::InvalidPitchBendValue(value));
        }
        Ok(Self(value))
    }

    pub fn from_midi_bytes(lsb: u8, msb: u8) -> Result<Self, MpeAllocError> {
        if lsb > MIDI_DATA_MAX {
            return Err(MpeAllocError::InvalidMidiDataByte(lsb));
        }
        if msb > MIDI_DATA_MAX {
            return Err(MpeAllocError::InvalidMidiDataByte(msb));
        }
        let raw = u16::from(lsb) | (u16::from(msb) << 7);
        Self::from_raw(raw)
    }

    pub fn to_midi_bytes(self) -> [u8; 2] {
        let lsb = (self.0 & 0x7f) as u8;
        let msb = ((self.0 >> 7) & 0x7f) as u8;
        [lsb, msb]
    }

    pub fn raw(self) -> u16 {
        self.0
    }

    pub fn to_normalized(self) -> f64 {
        let centered = f64::from(self.0) - f64::from(PITCH_BEND_CENTER);
        if centered < 0.0 {
            centered / f64::from(PITCH_BEND_CENTER)
        } else {
            centered / f64::from(PITCH_BEND_MAX - PITCH_BEND_CENTER)
        }
    }

    pub fn to_semitones(self, range_semitones: u8) -> f64 {
        self.to_normalized() * f64::from(range_semitones)
    }

    pub fn from_semitones(semitones: f64, range_semitones: u8) -> Result<Self, MpeAllocError> {
        if !semitones.is_finite() {
            return Err(MpeAllocError::NonFiniteSemitones);
        }
        if range_semitones > PITCH_BEND_RANGE_MAX {
            return Err(MpeAllocError::InvalidPitchBendRange(range_semitones));
        }
        if range_semitones == 0 {
            return Ok(Self::center());
        }
        let normalized = (semitones / f64::from(range_semitones)).clamp(-1.0, 1.0);
        let raw_f64 = if normalized < 0.0 {
            f64::from(PITCH_BEND_CENTER) + normalized * f64::from(PITCH_BEND_CENTER)
        } else {
            f64::from(PITCH_BEND_CENTER)
                + normalized * f64::from(PITCH_BEND_MAX - PITCH_BEND_CENTER)
        };
        let clamped = raw_f64
            .round()
            .clamp(f64::from(PITCH_BEND_MIN), f64::from(PITCH_BEND_MAX))
            as u16;
        Ok(Self(clamped))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpressionFrame {
    pub pitch_bend: PitchBendValue,
    pub timbre: u8,
    pub pressure: u8,
}

impl ExpressionFrame {
    pub fn neutral() -> Self {
        Self {
            pitch_bend: PitchBendValue::center(),
            timbre: 0,
            pressure: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneConfig {
    pub zone: MpeZoneId,
    pub member_count: u8,
    pub master_pitch_bend_range: u8,
    pub member_pitch_bend_range: u8,
    pub timbre_cc: u8,
    pub reset_expression_on_alloc: bool,
}

impl MpeZoneConfig {
    pub fn default_lower(member_count: u8) -> Result<Self, MpeAllocError> {
        let cfg = Self {
            zone: MpeZoneId::Lower,
            member_count,
            master_pitch_bend_range: DEFAULT_MASTER_BEND_RANGE,
            member_pitch_bend_range: DEFAULT_MEMBER_BEND_RANGE,
            timbre_cc: DEFAULT_TIMBRE_CC,
            reset_expression_on_alloc: true,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn default_upper(member_count: u8) -> Result<Self, MpeAllocError> {
        let cfg = Self {
            zone: MpeZoneId::Upper,
            member_count,
            master_pitch_bend_range: DEFAULT_MASTER_BEND_RANGE,
            member_pitch_bend_range: DEFAULT_MEMBER_BEND_RANGE,
            timbre_cc: DEFAULT_TIMBRE_CC,
            reset_expression_on_alloc: true,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn disabled(zone: MpeZoneId) -> Self {
        Self {
            zone,
            member_count: 0,
            master_pitch_bend_range: DEFAULT_MASTER_BEND_RANGE,
            member_pitch_bend_range: DEFAULT_MEMBER_BEND_RANGE,
            timbre_cc: DEFAULT_TIMBRE_CC,
            reset_expression_on_alloc: true,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.member_count > 0
    }

    pub fn validate(&self) -> Result<(), MpeAllocError> {
        if self.member_count > MIDI_CHANNEL_MAX - 1 {
            return Err(MpeAllocError::InvalidMemberCount {
                zone: self.zone,
                count: self.member_count,
            });
        }
        if self.master_pitch_bend_range > PITCH_BEND_RANGE_MAX {
            return Err(MpeAllocError::InvalidPitchBendRange(
                self.master_pitch_bend_range,
            ));
        }
        if self.member_pitch_bend_range == 0 || self.member_pitch_bend_range > PITCH_BEND_RANGE_MAX
        {
            return Err(MpeAllocError::InvalidPitchBendRange(
                self.member_pitch_bend_range,
            ));
        }
        if self.timbre_cc > MIDI_DATA_MAX {
            return Err(MpeAllocError::InvalidTimbreCc(self.timbre_cc));
        }
        Ok(())
    }

    pub fn member_channels(&self) -> Vec<MidiChannel> {
        if self.member_count == 0 {
            return Vec::new();
        }
        match self.zone {
            MpeZoneId::Lower => {
                let start = LOWER_MASTER_CHANNEL + 1;
                let end = start + self.member_count - 1;
                (start..=end).map(MidiChannel).collect()
            }
            MpeZoneId::Upper => {
                let start = UPPER_MASTER_CHANNEL - self.member_count;
                let end = UPPER_MASTER_CHANNEL - 1;
                (start..=end).map(MidiChannel).collect()
            }
        }
    }

    pub fn contains_member(&self, channel: MidiChannel) -> bool {
        self.member_channels().contains(&channel)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeLayoutConfig {
    pub lower: MpeZoneConfig,
    pub upper: MpeZoneConfig,
}

impl MpeLayoutConfig {
    pub fn single_lower(member_count: u8) -> Result<Self, MpeAllocError> {
        let layout = Self {
            lower: MpeZoneConfig::default_lower(member_count)?,
            upper: MpeZoneConfig::disabled(MpeZoneId::Upper),
        };
        layout.validate()?;
        Ok(layout)
    }

    pub fn single_upper(member_count: u8) -> Result<Self, MpeAllocError> {
        let layout = Self {
            lower: MpeZoneConfig::disabled(MpeZoneId::Lower),
            upper: MpeZoneConfig::default_upper(member_count)?,
        };
        layout.validate()?;
        Ok(layout)
    }

    pub fn dual(lower: MpeZoneConfig, upper: MpeZoneConfig) -> Result<Self, MpeAllocError> {
        let layout = Self { lower, upper };
        layout.validate()?;
        Ok(layout)
    }

    pub fn validate(&self) -> Result<(), MpeAllocError> {
        if self.lower.zone != MpeZoneId::Lower {
            return Err(MpeAllocError::ZoneMismatch {
                expected: MpeZoneId::Lower,
                actual: self.lower.zone,
            });
        }
        if self.upper.zone != MpeZoneId::Upper {
            return Err(MpeAllocError::ZoneMismatch {
                expected: MpeZoneId::Upper,
                actual: self.upper.zone,
            });
        }
        self.lower.validate()?;
        self.upper.validate()?;
        if self.lower.is_enabled()
            && self.upper.is_enabled()
            && self
                .lower
                .member_count
                .saturating_add(self.upper.member_count)
                > MIDI_CHANNEL_MAX - 2
        {
            return Err(MpeAllocError::ZoneOverlap {
                lower_members: self.lower.member_count,
                upper_members: self.upper.member_count,
            });
        }
        Ok(())
    }

    pub fn zone_config(&self, zone: MpeZoneId) -> &MpeZoneConfig {
        match zone {
            MpeZoneId::Lower => &self.lower,
            MpeZoneId::Upper => &self.upper,
        }
    }

    pub fn zone_for_member(&self, channel: MidiChannel) -> Option<MpeZoneId> {
        if self.lower.contains_member(channel) {
            Some(MpeZoneId::Lower)
        } else if self.upper.contains_member(channel) {
            Some(MpeZoneId::Upper)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelAllocPolicy {
    RoundRobin,
    LeastRecentlyUsed,
    SameNotePreferred,
    LowestChannel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStealPolicy {
    RejectNew,
    StealOldestActive,
    StealLowestVelocity,
    StealReleasingFirst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VoiceToken(u64);

impl VoiceToken {
    pub fn value(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoicePhase {
    Active,
    Releasing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveVoice {
    pub token: VoiceToken,
    pub zone: MpeZoneId,
    pub channel: MidiChannel,
    pub note: u8,
    pub velocity: u8,
    pub note_on_tick: u64,
    pub release_tick: Option<u64>,
    pub phase: VoicePhase,
    pub expression: ExpressionFrame,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeMidiCommand {
    NoteOn {
        channel: MidiChannel,
        note: u8,
        velocity: u8,
    },
    NoteOff {
        channel: MidiChannel,
        note: u8,
        velocity: u8,
    },
    PitchBend {
        channel: MidiChannel,
        value: PitchBendValue,
    },
    ControlChange {
        channel: MidiChannel,
        controller: u8,
        value: u8,
    },
    ChannelPressure {
        channel: MidiChannel,
        pressure: u8,
    },
    AllNotesOff {
        channel: MidiChannel,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllocationOutcome {
    pub token: VoiceToken,
    pub zone: MpeZoneId,
    pub channel: MidiChannel,
    pub stolen_token: Option<VoiceToken>,
    pub commands: Vec<MpeMidiCommand>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoneSnapshot {
    pub zone: MpeZoneId,
    pub enabled: bool,
    pub member_count: u8,
    pub active_count: usize,
    pub releasing_count: usize,
    pub idle_count: usize,
    pub occupied_channels: BTreeSet<MidiChannel>,
}

#[derive(Debug, Clone)]
struct ChannelSlot {
    zone: MpeZoneId,
    occupied_by: Option<VoiceToken>,
    last_note: Option<u8>,
    last_released_tick: Option<u64>,
    last_expression: ExpressionFrame,
}

#[derive(Debug, Clone)]
pub struct MpeZoneAllocator {
    layout: MpeLayoutConfig,
    next_token_id: u64,
    slots: BTreeMap<MidiChannel, ChannelSlot>,
    voices: BTreeMap<VoiceToken, ActiveVoice>,
    master_frames: BTreeMap<MpeZoneId, ExpressionFrame>,
    rr_cursor: BTreeMap<MpeZoneId, usize>,
}

impl MpeZoneAllocator {
    pub fn new(layout: MpeLayoutConfig) -> Result<Self, MpeAllocError> {
        layout.validate()?;
        let mut slots = BTreeMap::new();
        for zone in [MpeZoneId::Lower, MpeZoneId::Upper] {
            for channel in layout.zone_config(zone).member_channels() {
                slots.insert(
                    channel,
                    ChannelSlot {
                        zone,
                        occupied_by: None,
                        last_note: None,
                        last_released_tick: None,
                        last_expression: ExpressionFrame::neutral(),
                    },
                );
            }
        }
        let mut master_frames = BTreeMap::new();
        master_frames.insert(MpeZoneId::Lower, ExpressionFrame::neutral());
        master_frames.insert(MpeZoneId::Upper, ExpressionFrame::neutral());
        let mut rr_cursor = BTreeMap::new();
        rr_cursor.insert(MpeZoneId::Lower, 0);
        rr_cursor.insert(MpeZoneId::Upper, 0);
        Ok(Self {
            layout,
            next_token_id: 1,
            slots,
            voices: BTreeMap::new(),
            master_frames,
            rr_cursor,
        })
    }

    pub fn layout(&self) -> &MpeLayoutConfig {
        &self.layout
    }

    pub fn active_voice(&self, token: VoiceToken) -> Option<&ActiveVoice> {
        self.voices.get(&token)
    }

    pub fn master_expression(&self, zone: MpeZoneId) -> ExpressionFrame {
        self.master_frames
            .get(&zone)
            .copied()
            .unwrap_or_else(ExpressionFrame::neutral)
    }

    pub fn allocate_note(
        &mut self,
        zone: MpeZoneId,
        note: u8,
        velocity: u8,
        tick: u64,
        policy: ChannelAllocPolicy,
        steal_policy: VoiceStealPolicy,
    ) -> Result<AllocationOutcome, MpeAllocError> {
        if note > MIDI_DATA_MAX {
            return Err(MpeAllocError::InvalidMidiDataByte(note));
        }
        if velocity > MIDI_DATA_MAX {
            return Err(MpeAllocError::InvalidVelocity(velocity));
        }
        let cfg = self.layout.zone_config(zone).clone();
        if !cfg.is_enabled() {
            return Err(MpeAllocError::ZoneDisabled(zone));
        }

        let members = cfg.member_channels();
        let chosen_idle = self.select_idle_channel(zone, &members, note, policy);
        let mut commands = Vec::new();
        let mut stolen_token = None;

        let channel = match chosen_idle {
            Some(ch) => ch,
            None => {
                let victim_token = self
                    .select_victim(zone, steal_policy)
                    .ok_or(MpeAllocError::NoAvailableChannel(zone))?;
                let victim = self
                    .voices
                    .remove(&victim_token)
                    .ok_or(MpeAllocError::VoiceNotFound(victim_token))?;
                stolen_token = Some(victim_token);
                commands.push(MpeMidiCommand::NoteOff {
                    channel: victim.channel,
                    note: victim.note,
                    velocity: 0,
                });
                if let Some(slot) = self.slots.get_mut(&victim.channel) {
                    slot.occupied_by = None;
                    slot.last_note = Some(victim.note);
                    slot.last_released_tick = Some(tick);
                }
                victim.channel
            }
        };

        if cfg.reset_expression_on_alloc {
            commands.push(MpeMidiCommand::PitchBend {
                channel,
                value: PitchBendValue::center(),
            });
            commands.push(MpeMidiCommand::ControlChange {
                channel,
                controller: cfg.timbre_cc,
                value: 0,
            });
            commands.push(MpeMidiCommand::ChannelPressure {
                channel,
                pressure: 0,
            });
        }

        let token = VoiceToken(self.next_token_id);
        self.next_token_id = self.next_token_id.saturating_add(1);

        let expression = if cfg.reset_expression_on_alloc {
            ExpressionFrame::neutral()
        } else {
            self.slots
                .get(&channel)
                .map(|s| s.last_expression)
                .unwrap_or_else(ExpressionFrame::neutral)
        };

        let voice = ActiveVoice {
            token,
            zone,
            channel,
            note,
            velocity,
            note_on_tick: tick,
            release_tick: None,
            phase: VoicePhase::Active,
            expression,
        };
        self.voices.insert(token, voice);
        if let Some(slot) = self.slots.get_mut(&channel) {
            slot.occupied_by = Some(token);
            slot.last_note = Some(note);
            slot.last_expression = expression;
        }

        commands.push(MpeMidiCommand::NoteOn {
            channel,
            note,
            velocity,
        });

        Ok(AllocationOutcome {
            token,
            zone,
            channel,
            stolen_token,
            commands,
        })
    }

    pub fn enter_release_tail(
        &mut self,
        token: VoiceToken,
        tick: u64,
    ) -> Result<(), MpeAllocError> {
        let voice = self
            .voices
            .get_mut(&token)
            .ok_or(MpeAllocError::VoiceNotFound(token))?;
        if voice.phase == VoicePhase::Releasing {
            return Err(MpeAllocError::VoiceAlreadyReleased(token));
        }
        voice.phase = VoicePhase::Releasing;
        voice.release_tick = Some(tick);
        Ok(())
    }

    pub fn release_note(
        &mut self,
        token: VoiceToken,
        release_velocity: u8,
        tick: u64,
    ) -> Result<Vec<MpeMidiCommand>, MpeAllocError> {
        if release_velocity > MIDI_DATA_MAX {
            return Err(MpeAllocError::InvalidVelocity(release_velocity));
        }
        let voice = self
            .voices
            .remove(&token)
            .ok_or(MpeAllocError::VoiceNotFound(token))?;
        if let Some(slot) = self.slots.get_mut(&voice.channel) {
            slot.occupied_by = None;
            slot.last_note = Some(voice.note);
            slot.last_released_tick = Some(tick);
            slot.last_expression = voice.expression;
        }
        Ok(vec![MpeMidiCommand::NoteOff {
            channel: voice.channel,
            note: voice.note,
            velocity: release_velocity,
        }])
    }

    pub fn set_member_pitch_bend(
        &mut self,
        token: VoiceToken,
        value: PitchBendValue,
    ) -> Result<MpeMidiCommand, MpeAllocError> {
        let voice = self
            .voices
            .get_mut(&token)
            .ok_or(MpeAllocError::VoiceNotFound(token))?;
        voice.expression.pitch_bend = value;
        if let Some(slot) = self.slots.get_mut(&voice.channel) {
            slot.last_expression.pitch_bend = value;
        }
        Ok(MpeMidiCommand::PitchBend {
            channel: voice.channel,
            value,
        })
    }

    pub fn set_member_pitch_bend_semitones(
        &mut self,
        token: VoiceToken,
        semitones: f64,
    ) -> Result<MpeMidiCommand, MpeAllocError> {
        let zone = self
            .voices
            .get(&token)
            .map(|v| v.zone)
            .ok_or(MpeAllocError::VoiceNotFound(token))?;
        let range = self.layout.zone_config(zone).member_pitch_bend_range;
        let value = PitchBendValue::from_semitones(semitones, range)?;
        self.set_member_pitch_bend(token, value)
    }

    pub fn set_member_timbre(
        &mut self,
        token: VoiceToken,
        value: u8,
    ) -> Result<MpeMidiCommand, MpeAllocError> {
        if value > MIDI_DATA_MAX {
            return Err(MpeAllocError::InvalidMidiDataByte(value));
        }
        let voice = self
            .voices
            .get_mut(&token)
            .ok_or(MpeAllocError::VoiceNotFound(token))?;
        let cc = self.layout.zone_config(voice.zone).timbre_cc;
        voice.expression.timbre = value;
        if let Some(slot) = self.slots.get_mut(&voice.channel) {
            slot.last_expression.timbre = value;
        }
        Ok(MpeMidiCommand::ControlChange {
            channel: voice.channel,
            controller: cc,
            value,
        })
    }

    pub fn set_member_pressure(
        &mut self,
        token: VoiceToken,
        pressure: u8,
    ) -> Result<MpeMidiCommand, MpeAllocError> {
        if pressure > MIDI_DATA_MAX {
            return Err(MpeAllocError::InvalidMidiDataByte(pressure));
        }
        let voice = self
            .voices
            .get_mut(&token)
            .ok_or(MpeAllocError::VoiceNotFound(token))?;
        voice.expression.pressure = pressure;
        if let Some(slot) = self.slots.get_mut(&voice.channel) {
            slot.last_expression.pressure = pressure;
        }
        Ok(MpeMidiCommand::ChannelPressure {
            channel: voice.channel,
            pressure,
        })
    }

    pub fn set_master_pitch_bend(
        &mut self,
        zone: MpeZoneId,
        value: PitchBendValue,
    ) -> Result<MpeMidiCommand, MpeAllocError> {
        if !self.layout.zone_config(zone).is_enabled() {
            return Err(MpeAllocError::ZoneDisabled(zone));
        }
        let frame = self
            .master_frames
            .entry(zone)
            .or_insert_with(ExpressionFrame::neutral);
        frame.pitch_bend = value;
        Ok(MpeMidiCommand::PitchBend {
            channel: zone.master_channel(),
            value,
        })
    }

    pub fn set_master_timbre(
        &mut self,
        zone: MpeZoneId,
        value: u8,
    ) -> Result<MpeMidiCommand, MpeAllocError> {
        if value > MIDI_DATA_MAX {
            return Err(MpeAllocError::InvalidMidiDataByte(value));
        }
        let cfg = self.layout.zone_config(zone);
        if !cfg.is_enabled() {
            return Err(MpeAllocError::ZoneDisabled(zone));
        }
        let cc = cfg.timbre_cc;
        let frame = self
            .master_frames
            .entry(zone)
            .or_insert_with(ExpressionFrame::neutral);
        frame.timbre = value;
        Ok(MpeMidiCommand::ControlChange {
            channel: zone.master_channel(),
            controller: cc,
            value,
        })
    }

    pub fn set_master_pressure(
        &mut self,
        zone: MpeZoneId,
        pressure: u8,
    ) -> Result<MpeMidiCommand, MpeAllocError> {
        if pressure > MIDI_DATA_MAX {
            return Err(MpeAllocError::InvalidMidiDataByte(pressure));
        }
        if !self.layout.zone_config(zone).is_enabled() {
            return Err(MpeAllocError::ZoneDisabled(zone));
        }
        let frame = self
            .master_frames
            .entry(zone)
            .or_insert_with(ExpressionFrame::neutral);
        frame.pressure = pressure;
        Ok(MpeMidiCommand::ChannelPressure {
            channel: zone.master_channel(),
            pressure,
        })
    }

    pub fn effective_pitch_semitones(&self, token: VoiceToken) -> Result<f64, MpeAllocError> {
        let voice = self
            .voices
            .get(&token)
            .ok_or(MpeAllocError::VoiceNotFound(token))?;
        let cfg = self.layout.zone_config(voice.zone);
        let master = self.master_expression(voice.zone);
        let member_offset = voice
            .expression
            .pitch_bend
            .to_semitones(cfg.member_pitch_bend_range);
        let master_offset = master.pitch_bend.to_semitones(cfg.master_pitch_bend_range);
        Ok(f64::from(voice.note) + master_offset + member_offset)
    }

    pub fn build_mcm_messages(
        &self,
        zone: MpeZoneId,
    ) -> Result<Vec<MpeMidiCommand>, MpeAllocError> {
        let cfg = self.layout.zone_config(zone);
        let master = zone.master_channel();
        let mut cmds = vec![
            MpeMidiCommand::ControlChange {
                channel: master,
                controller: 101,
                value: 0,
            },
            MpeMidiCommand::ControlChange {
                channel: master,
                controller: 100,
                value: 6,
            },
            MpeMidiCommand::ControlChange {
                channel: master,
                controller: 6,
                value: cfg.member_count,
            },
            MpeMidiCommand::ControlChange {
                channel: master,
                controller: 38,
                value: 0,
            },
            MpeMidiCommand::ControlChange {
                channel: master,
                controller: 101,
                value: 127,
            },
            MpeMidiCommand::ControlChange {
                channel: master,
                controller: 100,
                value: 127,
            },
        ];

        if cfg.is_enabled() {
            cmds.push(MpeMidiCommand::ControlChange {
                channel: master,
                controller: 101,
                value: 0,
            });
            cmds.push(MpeMidiCommand::ControlChange {
                channel: master,
                controller: 100,
                value: 0,
            });
            cmds.push(MpeMidiCommand::ControlChange {
                channel: master,
                controller: 6,
                value: cfg.master_pitch_bend_range,
            });
            cmds.push(MpeMidiCommand::ControlChange {
                channel: master,
                controller: 38,
                value: 0,
            });
            cmds.push(MpeMidiCommand::ControlChange {
                channel: master,
                controller: 101,
                value: 127,
            });
            cmds.push(MpeMidiCommand::ControlChange {
                channel: master,
                controller: 100,
                value: 127,
            });
        }
        Ok(cmds)
    }

    pub fn reconfigure_layout(
        &mut self,
        new_layout: MpeLayoutConfig,
    ) -> Result<Vec<MpeMidiCommand>, MpeAllocError> {
        new_layout.validate()?;
        let mut cmds = Vec::new();
        let mut to_remove = Vec::new();
        for (token, voice) in &self.voices {
            let belongs_same = new_layout.zone_for_member(voice.channel) == Some(voice.zone);
            if !belongs_same {
                to_remove.push(*token);
                cmds.push(MpeMidiCommand::NoteOff {
                    channel: voice.channel,
                    note: voice.note,
                    velocity: 0,
                });
                cmds.push(MpeMidiCommand::AllNotesOff {
                    channel: voice.channel,
                });
            }
        }
        for token in to_remove {
            self.voices.remove(&token);
        }

        let mut new_slots = BTreeMap::new();
        for zone in [MpeZoneId::Lower, MpeZoneId::Upper] {
            for channel in new_layout.zone_config(zone).member_channels() {
                let preserved = self.slots.get(&channel).filter(|s| s.zone == zone).cloned();
                let slot = preserved.unwrap_or(ChannelSlot {
                    zone,
                    occupied_by: None,
                    last_note: None,
                    last_released_tick: None,
                    last_expression: ExpressionFrame::neutral(),
                });
                new_slots.insert(channel, slot);
            }
        }
        self.slots = new_slots;
        self.layout = new_layout;
        Ok(cmds)
    }

    pub fn reset_zone(
        &mut self,
        zone: MpeZoneId,
        tick: u64,
    ) -> Result<Vec<MpeMidiCommand>, MpeAllocError> {
        let cfg = self.layout.zone_config(zone);
        if !cfg.is_enabled() {
            return Err(MpeAllocError::ZoneDisabled(zone));
        }
        let mut cmds = Vec::new();
        let tokens: Vec<VoiceToken> = self
            .voices
            .iter()
            .filter(|(_, v)| v.zone == zone)
            .map(|(t, _)| *t)
            .collect();
        for token in tokens {
            if let Some(voice) = self.voices.remove(&token) {
                cmds.push(MpeMidiCommand::NoteOff {
                    channel: voice.channel,
                    note: voice.note,
                    velocity: 0,
                });
            }
        }
        for channel in cfg.member_channels() {
            if let Some(slot) = self.slots.get_mut(&channel) {
                slot.occupied_by = None;
                slot.last_released_tick = Some(tick);
                slot.last_expression = ExpressionFrame::neutral();
            }
            cmds.push(MpeMidiCommand::AllNotesOff { channel });
            cmds.push(MpeMidiCommand::PitchBend {
                channel,
                value: PitchBendValue::center(),
            });
            cmds.push(MpeMidiCommand::ControlChange {
                channel,
                controller: cfg.timbre_cc,
                value: 0,
            });
            cmds.push(MpeMidiCommand::ChannelPressure {
                channel,
                pressure: 0,
            });
        }
        self.master_frames.insert(zone, ExpressionFrame::neutral());
        self.rr_cursor.insert(zone, 0);
        Ok(cmds)
    }

    pub fn snapshot_zone(&self, zone: MpeZoneId) -> ZoneSnapshot {
        let cfg = self.layout.zone_config(zone);
        let members = cfg.member_channels();
        let mut active_count = 0usize;
        let mut releasing_count = 0usize;
        let mut occupied_channels = BTreeSet::new();
        for voice in self.voices.values() {
            if voice.zone == zone {
                occupied_channels.insert(voice.channel);
                match voice.phase {
                    VoicePhase::Active => active_count += 1,
                    VoicePhase::Releasing => releasing_count += 1,
                }
            }
        }
        let idle_count = members.len().saturating_sub(occupied_channels.len());
        ZoneSnapshot {
            zone,
            enabled: cfg.is_enabled(),
            member_count: cfg.member_count,
            active_count,
            releasing_count,
            idle_count,
            occupied_channels,
        }
    }

    pub fn verify_channel_in_zone(
        &self,
        channel: MidiChannel,
        zone: MpeZoneId,
    ) -> Result<(), MpeAllocError> {
        if !self.layout.zone_config(zone).contains_member(channel) {
            return Err(MpeAllocError::ChannelNotInZone { channel, zone });
        }
        Ok(())
    }

    fn select_idle_channel(
        &mut self,
        zone: MpeZoneId,
        members: &[MidiChannel],
        note: u8,
        policy: ChannelAllocPolicy,
    ) -> Option<MidiChannel> {
        let idle: Vec<MidiChannel> = members
            .iter()
            .copied()
            .filter(|ch| {
                self.slots
                    .get(ch)
                    .map(|slot| slot.occupied_by.is_none())
                    .unwrap_or(false)
            })
            .collect();
        if idle.is_empty() {
            return None;
        }

        match policy {
            ChannelAllocPolicy::LowestChannel => idle.first().copied(),
            ChannelAllocPolicy::RoundRobin => {
                let len = members.len();
                let start = self.rr_cursor.get(&zone).copied().unwrap_or(0) % len;
                for offset in 0..len {
                    let idx = (start + offset) % len;
                    let candidate = members[idx];
                    if idle.contains(&candidate) {
                        self.rr_cursor.insert(zone, (idx + 1) % len);
                        return Some(candidate);
                    }
                }
                idle.first().copied()
            }
            ChannelAllocPolicy::LeastRecentlyUsed => self.pick_lru_channel(&idle),
            ChannelAllocPolicy::SameNotePreferred => {
                for ch in &idle {
                    if self.slots.get(ch).and_then(|s| s.last_note) == Some(note) {
                        return Some(*ch);
                    }
                }
                self.pick_lru_channel(&idle)
            }
        }
    }

    fn pick_lru_channel(&self, idle: &[MidiChannel]) -> Option<MidiChannel> {
        let mut best: Option<(u8, u64, MidiChannel)> = None;
        for ch in idle {
            let tick_opt = self.slots.get(ch).and_then(|s| s.last_released_tick);
            let key = match tick_opt {
                None => (0u8, 0u64, *ch),
                Some(t) => (1u8, t, *ch),
            };
            if best.map(|b| key < b).unwrap_or(true) {
                best = Some(key);
            }
        }
        best.map(|(_, _, ch)| ch)
    }

    fn select_victim(&self, zone: MpeZoneId, policy: VoiceStealPolicy) -> Option<VoiceToken> {
        let candidates: Vec<&ActiveVoice> =
            self.voices.values().filter(|v| v.zone == zone).collect();
        if candidates.is_empty() {
            return None;
        }
        match policy {
            VoiceStealPolicy::RejectNew => None,
            VoiceStealPolicy::StealOldestActive => candidates
                .into_iter()
                .min_by_key(|v| (v.note_on_tick, v.token))
                .map(|v| v.token),
            VoiceStealPolicy::StealLowestVelocity => candidates
                .into_iter()
                .min_by_key(|v| (v.velocity, v.note_on_tick, v.token))
                .map(|v| v.token),
            VoiceStealPolicy::StealReleasingFirst => candidates
                .into_iter()
                .min_by_key(|v| {
                    let phase_rank = match v.phase {
                        VoicePhase::Releasing => 0u8,
                        VoicePhase::Active => 1u8,
                    };
                    let tick_rank = v.release_tick.unwrap_or(v.note_on_tick);
                    (phase_rank, tick_rank, v.token)
                })
                .map(|v| v.token),
        }
    }
}

#[cfg(test)]
mod tests;
