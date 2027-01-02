use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIDI_CENTER_PITCH_BEND: u16 = 8192;
const MIDI_MAX_PITCH_BEND: u16 = 16383;
const MIDI_MAX_DATA_BYTE: u8 = 127;
const MIDI_CHANNEL_MIN: u8 = 1;
const MIDI_CHANNEL_MAX: u8 = 16;
const MAX_MEMBER_CHANNELS: u8 = 15;
const MAX_BEND_RANGE_SEMITONES: u8 = 96;
const DEFAULT_MEMBER_BEND_RANGE: u8 = 48;
const DEFAULT_MASTER_BEND_RANGE: u8 = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MpeZoneError {
    InvalidMemberChannelCount { count: u8 },
    InvalidBendRange { semitones: u8 },
    ZoneChannelOverlap { lower_count: u8, upper_count: u8 },
    ZoneDisabled { zone_id: MpeZoneId },
    InvalidChannel { channel: u8 },
    ChannelNotMember { zone_id: MpeZoneId, channel: u8 },
    InvalidNote { note: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidDataByte { label: &'static str, value: u8 },
    InvalidPitchBendRaw { raw: u16 },
    InvalidPitchBendSigned { signed: i16 },
    InvalidPitchBendSemitones { semitones_label: String, range: u8 },
    NoActiveVoiceOnChannel { channel: u8 },
    VoiceNotFound { note: u8, channel: u8 },
}

impl fmt::Display for MpeZoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMemberChannelCount { count } => {
                write!(f, "成员通道数量无效：{count}，允许范围为 0..=15")
            }
            Self::InvalidBendRange { semitones } => {
                write!(f, "弯音范围无效：{semitones} 半音，允许范围为 0..=96")
            }
            Self::ZoneChannelOverlap {
                lower_count,
                upper_count,
            } => write!(
                f,
                "上下分区通道重叠：下分区 {lower_count} 通道与上分区 {upper_count} 通道之和不能超过 14"
            ),
            Self::ZoneDisabled { zone_id } => {
                write!(f, "{} 当前未启用（成员通道数为 0）", zone_id.label())
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道号无效：{channel}，允许范围为 1..=16")
            }
            Self::ChannelNotMember { zone_id, channel } => {
                write!(f, "通道 {channel} 不属于 {} 的成员通道", zone_id.label())
            }
            Self::InvalidNote { note } => {
                write!(f, "音符号无效：{note}，允许范围为 0..=127")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值无效：{velocity}，允许范围为 1..=127")
            }
            Self::InvalidDataByte { label, value } => {
                write!(f, "{label} 数据字节无效：{value}，允许范围为 0..=127")
            }
            Self::InvalidPitchBendRaw { raw } => {
                write!(f, "弯音原始值无效：{raw}，允许范围为 0..=16383")
            }
            Self::InvalidPitchBendSigned { signed } => {
                write!(f, "有符号弯音值无效：{signed}，允许范围为 -8192..=8191")
            }
            Self::InvalidPitchBendSemitones {
                semitones_label,
                range,
            } => write!(
                f,
                "弯音半音偏移无效：{semitones_label}，当前允许范围为 -{range}..=+{range}"
            ),
            Self::NoActiveVoiceOnChannel { channel } => {
                write!(f, "通道 {channel} 当前没有活动发声")
            }
            Self::VoiceNotFound { note, channel } => {
                write!(f, "未在通道 {channel} 找到音符 {note} 的活动发声")
            }
        }
    }
}

impl Error for MpeZoneError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MpeZoneId {
    Lower,
    Upper,
}

impl MpeZoneId {
    pub fn master_channel(self) -> u8 {
        match self {
            Self::Lower => MIDI_CHANNEL_MIN,
            Self::Upper => MIDI_CHANNEL_MAX,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Lower => "下分区",
            Self::Upper => "上分区",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpeAllocationPolicy {
    RoundRobin,
    OldestSteal,
    LowestVelocitySteal,
    ReuseSamePitchFirst,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MpeZoneConfig {
    pub zone_id: MpeZoneId,
    pub member_channel_count: u8,
    pub member_pitch_bend_range_semitones: u8,
    pub master_pitch_bend_range_semitones: u8,
    pub allocation_policy: MpeAllocationPolicy,
}

impl MpeZoneConfig {
    pub fn new(
        zone_id: MpeZoneId,
        member_channel_count: u8,
        member_pitch_bend_range_semitones: u8,
        master_pitch_bend_range_semitones: u8,
        allocation_policy: MpeAllocationPolicy,
    ) -> Result<Self, MpeZoneError> {
        let cfg = Self {
            zone_id,
            member_channel_count,
            member_pitch_bend_range_semitones,
            master_pitch_bend_range_semitones,
            allocation_policy,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn default_lower(member_channel_count: u8) -> Result<Self, MpeZoneError> {
        Self::new(
            MpeZoneId::Lower,
            member_channel_count,
            DEFAULT_MEMBER_BEND_RANGE,
            DEFAULT_MASTER_BEND_RANGE,
            MpeAllocationPolicy::RoundRobin,
        )
    }

    pub fn default_upper(member_channel_count: u8) -> Result<Self, MpeZoneError> {
        Self::new(
            MpeZoneId::Upper,
            member_channel_count,
            DEFAULT_MEMBER_BEND_RANGE,
            DEFAULT_MASTER_BEND_RANGE,
            MpeAllocationPolicy::RoundRobin,
        )
    }

    pub fn validate(&self) -> Result<(), MpeZoneError> {
        if self.member_channel_count > MAX_MEMBER_CHANNELS {
            return Err(MpeZoneError::InvalidMemberChannelCount {
                count: self.member_channel_count,
            });
        }
        if self.member_pitch_bend_range_semitones > MAX_BEND_RANGE_SEMITONES {
            return Err(MpeZoneError::InvalidBendRange {
                semitones: self.member_pitch_bend_range_semitones,
            });
        }
        if self.master_pitch_bend_range_semitones > MAX_BEND_RANGE_SEMITONES {
            return Err(MpeZoneError::InvalidBendRange {
                semitones: self.master_pitch_bend_range_semitones,
            });
        }
        Ok(())
    }

    pub fn is_enabled(&self) -> bool {
        self.member_channel_count > 0
    }

    pub fn master_channel(&self) -> u8 {
        self.zone_id.master_channel()
    }

    pub fn member_channels(&self) -> Vec<u8> {
        match self.zone_id {
            MpeZoneId::Lower => (2..=(1 + self.member_channel_count)).collect(),
            MpeZoneId::Upper => {
                let mut channels = Vec::with_capacity(usize::from(self.member_channel_count));
                let mut offset = 0u8;
                while offset < self.member_channel_count {
                    channels.push(15 - offset);
                    offset += 1;
                }
                channels
            }
        }
    }

    pub fn member_channel_set(&self) -> BTreeSet<u8> {
        self.member_channels().into_iter().collect()
    }

    pub fn contains_member_channel(&self, channel: u8) -> bool {
        self.member_channels().contains(&channel)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MpeZonePair {
    pub lower: MpeZoneConfig,
    pub upper: MpeZoneConfig,
}

impl MpeZonePair {
    pub fn new(lower: MpeZoneConfig, upper: MpeZoneConfig) -> Result<Self, MpeZoneError> {
        lower.validate()?;
        upper.validate()?;
        if lower.zone_id != MpeZoneId::Lower {
            return Err(MpeZoneError::InvalidChannel {
                channel: lower.master_channel(),
            });
        }
        if upper.zone_id != MpeZoneId::Upper {
            return Err(MpeZoneError::InvalidChannel {
                channel: upper.master_channel(),
            });
        }
        if lower.is_enabled()
            && upper.is_enabled()
            && lower
                .member_channel_count
                .saturating_add(upper.member_channel_count)
                > 14
        {
            return Err(MpeZoneError::ZoneChannelOverlap {
                lower_count: lower.member_channel_count,
                upper_count: upper.member_channel_count,
            });
        }
        Ok(Self { lower, upper })
    }

    pub fn channel_owner(&self, channel: u8) -> Result<Option<(MpeZoneId, bool)>, MpeZoneError> {
        validate_channel(channel)?;
        if self.lower.is_enabled() {
            if channel == self.lower.master_channel() {
                return Ok(Some((MpeZoneId::Lower, true)));
            }
            if self.lower.contains_member_channel(channel) {
                return Ok(Some((MpeZoneId::Lower, false)));
            }
        }
        if self.upper.is_enabled() {
            if channel == self.upper.master_channel() {
                return Ok(Some((MpeZoneId::Upper, true)));
            }
            if self.upper.contains_member_channel(channel) {
                return Ok(Some((MpeZoneId::Upper, false)));
            }
        }
        Ok(None)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PitchBendValue {
    raw: u16,
}

impl PitchBendValue {
    pub fn center() -> Self {
        Self {
            raw: MIDI_CENTER_PITCH_BEND,
        }
    }

    pub fn from_raw(raw: u16) -> Result<Self, MpeZoneError> {
        if raw > MIDI_MAX_PITCH_BEND {
            return Err(MpeZoneError::InvalidPitchBendRaw { raw });
        }
        Ok(Self { raw })
    }

    pub fn from_signed(signed: i16) -> Result<Self, MpeZoneError> {
        if !(-8192..=8191).contains(&signed) {
            return Err(MpeZoneError::InvalidPitchBendSigned { signed });
        }
        let raw = u16::try_from(i32::from(signed) + i32::from(MIDI_CENTER_PITCH_BEND))
            .map_err(|_| MpeZoneError::InvalidPitchBendSigned { signed })?;
        Ok(Self { raw })
    }

    pub fn from_lsb_msb(lsb: u8, msb: u8) -> Result<Self, MpeZoneError> {
        if lsb > MIDI_MAX_DATA_BYTE {
            return Err(MpeZoneError::InvalidDataByte {
                label: "弯音 LSB",
                value: lsb,
            });
        }
        if msb > MIDI_MAX_DATA_BYTE {
            return Err(MpeZoneError::InvalidDataByte {
                label: "弯音 MSB",
                value: msb,
            });
        }
        let raw = (u16::from(msb) << 7) | u16::from(lsb);
        Ok(Self { raw })
    }

    pub fn from_semitones(semitones: f64, range_semitones: u8) -> Result<Self, MpeZoneError> {
        if range_semitones > MAX_BEND_RANGE_SEMITONES {
            return Err(MpeZoneError::InvalidBendRange {
                semitones: range_semitones,
            });
        }
        if !semitones.is_finite() {
            return Err(MpeZoneError::InvalidPitchBendSemitones {
                semitones_label: format!("{semitones}"),
                range: range_semitones,
            });
        }
        if range_semitones == 0 {
            if semitones.abs() > f64::EPSILON {
                return Err(MpeZoneError::InvalidPitchBendSemitones {
                    semitones_label: format!("{semitones:.4}"),
                    range: 0,
                });
            }
            return Ok(Self::center());
        }
        let limit = f64::from(range_semitones);
        if semitones < -limit || semitones > limit {
            return Err(MpeZoneError::InvalidPitchBendSemitones {
                semitones_label: format!("{semitones:.4}"),
                range: range_semitones,
            });
        }
        let ratio = semitones / limit;
        let scaled = if ratio >= 0.0 {
            (ratio * 8191.0).round() as i32
        } else {
            (ratio * 8192.0).round() as i32
        };
        let signed = i16::try_from(scaled.clamp(-8192, 8191)).map_err(|_| {
            MpeZoneError::InvalidPitchBendSemitones {
                semitones_label: format!("{semitones:.4}"),
                range: range_semitones,
            }
        })?;
        Self::from_signed(signed)
    }

    pub fn raw(self) -> u16 {
        self.raw
    }

    pub fn as_signed(self) -> i16 {
        (i32::from(self.raw) - i32::from(MIDI_CENTER_PITCH_BEND)) as i16
    }

    pub fn to_lsb_msb(self) -> (u8, u8) {
        let lsb = (self.raw & 0x7f) as u8;
        let msb = ((self.raw >> 7) & 0x7f) as u8;
        (lsb, msb)
    }

    pub fn normalized(self) -> f64 {
        let signed = self.as_signed();
        if signed >= 0 {
            f64::from(signed) / 8191.0
        } else {
            f64::from(signed) / 8192.0
        }
    }

    pub fn to_semitones(self, range_semitones: u8) -> f64 {
        self.normalized() * f64::from(range_semitones)
    }

    pub fn to_cents(self, range_semitones: u8) -> f64 {
        self.to_semitones(range_semitones) * 100.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MpeVoiceState {
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub pitch_bend: PitchBendValue,
    pub pressure: u8,
    pub slide_cc74: u8,
    pub sustain_held: bool,
    pub allocated_tick: u64,
    pub last_updated_tick: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MpeZoneEvent {
    NoteOn {
        note: u8,
        velocity: u8,
        assigned_channel: u8,
        stolen_note: Option<u8>,
    },
    NoteOff {
        note: u8,
        channel: u8,
        deferred_by_sustain: bool,
    },
    PitchBendUpdated {
        note: u8,
        channel: u8,
        semitones: f64,
        raw: u16,
    },
    PressureUpdated {
        note: u8,
        channel: u8,
        pressure: u8,
    },
    SlideUpdated {
        note: u8,
        channel: u8,
        slide_cc74: u8,
    },
    SustainChanged {
        active: bool,
        released_channels: Vec<u8>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MpeSpecSummary {
    pub zone_id: MpeZoneId,
    pub master_channel: u8,
    pub member_channel_count: u8,
    pub active_voices: usize,
    pub free_channels: usize,
    pub sustain_active: bool,
    pub member_bend_range_semitones: u8,
    pub master_bend_range_semitones: u8,
}

#[derive(Clone, Debug)]
pub struct MpeZoneAllocator {
    config: MpeZoneConfig,
    member_channels: Vec<u8>,
    member_channel_set: BTreeSet<u8>,
    active_voices: BTreeMap<u8, MpeVoiceState>,
    last_released_tick: BTreeMap<u8, u64>,
    tick_counter: u64,
    round_robin_cursor: usize,
    sustain_active: bool,
    master_pitch_bend: PitchBendValue,
}

impl MpeZoneAllocator {
    pub fn new(config: MpeZoneConfig) -> Result<Self, MpeZoneError> {
        config.validate()?;
        let member_channels = config.member_channels();
        let member_channel_set = member_channels.iter().copied().collect();
        let mut last_released_tick = BTreeMap::new();
        for ch in &member_channels {
            last_released_tick.insert(*ch, 0);
        }
        Ok(Self {
            config,
            member_channels,
            member_channel_set,
            active_voices: BTreeMap::new(),
            last_released_tick,
            tick_counter: 0,
            round_robin_cursor: 0,
            sustain_active: false,
            master_pitch_bend: PitchBendValue::center(),
        })
    }

    pub fn config(&self) -> &MpeZoneConfig {
        &self.config
    }

    pub fn master_pitch_bend(&self) -> PitchBendValue {
        self.master_pitch_bend
    }

    pub fn is_sustain_active(&self) -> bool {
        self.sustain_active
    }

    pub fn active_voice_count(&self) -> usize {
        self.active_voices.len()
    }

    pub fn free_channel_count(&self) -> usize {
        self.member_channels
            .len()
            .saturating_sub(self.active_voices.len())
    }

    pub fn active_voices(&self) -> &BTreeMap<u8, MpeVoiceState> {
        &self.active_voices
    }

    pub fn voice_on_channel(&self, channel: u8) -> Option<&MpeVoiceState> {
        self.active_voices.get(&channel)
    }

    pub fn channels_for_note(&self, note: u8) -> Vec<u8> {
        self.active_voices
            .iter()
            .filter_map(|(ch, state)| if state.note == note { Some(*ch) } else { None })
            .collect()
    }

    pub fn summary(&self) -> MpeSpecSummary {
        MpeSpecSummary {
            zone_id: self.config.zone_id,
            master_channel: self.config.master_channel(),
            member_channel_count: self.config.member_channel_count,
            active_voices: self.active_voice_count(),
            free_channels: self.free_channel_count(),
            sustain_active: self.sustain_active,
            member_bend_range_semitones: self.config.member_pitch_bend_range_semitones,
            master_bend_range_semitones: self.config.master_pitch_bend_range_semitones,
        }
    }

    pub fn note_on(&mut self, note: u8, velocity: u8) -> Result<MpeZoneEvent, MpeZoneError> {
        if !self.config.is_enabled() {
            return Err(MpeZoneError::ZoneDisabled {
                zone_id: self.config.zone_id,
            });
        }
        validate_note(note)?;
        validate_velocity(velocity)?;

        let (assigned_channel, stolen_note) = self.select_channel(note)?;
        let tick = self.next_tick();
        let voice = MpeVoiceState {
            channel: assigned_channel,
            note,
            velocity,
            pitch_bend: PitchBendValue::center(),
            pressure: 0,
            slide_cc74: 64,
            sustain_held: false,
            allocated_tick: tick,
            last_updated_tick: tick,
        };
        self.active_voices.insert(assigned_channel, voice);

        Ok(MpeZoneEvent::NoteOn {
            note,
            velocity,
            assigned_channel,
            stolen_note,
        })
    }

    pub fn note_off(&mut self, note: u8, channel: u8) -> Result<MpeZoneEvent, MpeZoneError> {
        validate_note(note)?;
        self.ensure_member_channel(channel)?;

        let Some(existing) = self.active_voices.get_mut(&channel) else {
            return Err(MpeZoneError::NoActiveVoiceOnChannel { channel });
        };
        if existing.note != note {
            return Err(MpeZoneError::VoiceNotFound { note, channel });
        }

        if self.sustain_active {
            existing.sustain_held = true;
            existing.last_updated_tick = self.tick_counter + 1;
            self.tick_counter += 1;
            return Ok(MpeZoneEvent::NoteOff {
                note,
                channel,
                deferred_by_sustain: true,
            });
        }

        self.active_voices.remove(&channel);
        let tick = self.next_tick();
        self.last_released_tick.insert(channel, tick);
        Ok(MpeZoneEvent::NoteOff {
            note,
            channel,
            deferred_by_sustain: false,
        })
    }

    pub fn set_note_pitch_bend(
        &mut self,
        channel: u8,
        value: PitchBendValue,
    ) -> Result<MpeZoneEvent, MpeZoneError> {
        self.ensure_member_channel(channel)?;
        let tick = self.tick_counter + 1;
        let Some(voice) = self.active_voices.get_mut(&channel) else {
            return Err(MpeZoneError::NoActiveVoiceOnChannel { channel });
        };
        voice.pitch_bend = value;
        voice.last_updated_tick = tick;
        let note = voice.note;
        self.tick_counter = tick;
        let semitones = value.to_semitones(self.config.member_pitch_bend_range_semitones);
        Ok(MpeZoneEvent::PitchBendUpdated {
            note,
            channel,
            semitones,
            raw: value.raw(),
        })
    }

    pub fn set_note_pitch_bend_semitones(
        &mut self,
        channel: u8,
        semitones: f64,
    ) -> Result<MpeZoneEvent, MpeZoneError> {
        let value = PitchBendValue::from_semitones(
            semitones,
            self.config.member_pitch_bend_range_semitones,
        )?;
        self.set_note_pitch_bend(channel, value)
    }

    pub fn set_master_pitch_bend(&mut self, value: PitchBendValue) -> Result<(), MpeZoneError> {
        if !self.config.is_enabled() {
            return Err(MpeZoneError::ZoneDisabled {
                zone_id: self.config.zone_id,
            });
        }
        self.master_pitch_bend = value;
        Ok(())
    }

    pub fn effective_pitch_offset_semitones(&self, channel: u8) -> Result<f64, MpeZoneError> {
        self.ensure_member_channel(channel)?;
        let Some(voice) = self.active_voices.get(&channel) else {
            return Err(MpeZoneError::NoActiveVoiceOnChannel { channel });
        };
        let member_offset = voice
            .pitch_bend
            .to_semitones(self.config.member_pitch_bend_range_semitones);
        let master_offset = self
            .master_pitch_bend
            .to_semitones(self.config.master_pitch_bend_range_semitones);
        Ok(member_offset + master_offset)
    }

    pub fn set_note_pressure(
        &mut self,
        channel: u8,
        pressure: u8,
    ) -> Result<MpeZoneEvent, MpeZoneError> {
        self.ensure_member_channel(channel)?;
        if pressure > MIDI_MAX_DATA_BYTE {
            return Err(MpeZoneError::InvalidDataByte {
                label: "通道触后压力",
                value: pressure,
            });
        }
        let tick = self.tick_counter + 1;
        let Some(voice) = self.active_voices.get_mut(&channel) else {
            return Err(MpeZoneError::NoActiveVoiceOnChannel { channel });
        };
        voice.pressure = pressure;
        voice.last_updated_tick = tick;
        let note = voice.note;
        self.tick_counter = tick;
        Ok(MpeZoneEvent::PressureUpdated {
            note,
            channel,
            pressure,
        })
    }

    pub fn set_note_slide(
        &mut self,
        channel: u8,
        slide_cc74: u8,
    ) -> Result<MpeZoneEvent, MpeZoneError> {
        self.ensure_member_channel(channel)?;
        if slide_cc74 > MIDI_MAX_DATA_BYTE {
            return Err(MpeZoneError::InvalidDataByte {
                label: "滑音音色控制 CC74",
                value: slide_cc74,
            });
        }
        let tick = self.tick_counter + 1;
        let Some(voice) = self.active_voices.get_mut(&channel) else {
            return Err(MpeZoneError::NoActiveVoiceOnChannel { channel });
        };
        voice.slide_cc74 = slide_cc74;
        voice.last_updated_tick = tick;
        let note = voice.note;
        self.tick_counter = tick;
        Ok(MpeZoneEvent::SlideUpdated {
            note,
            channel,
            slide_cc74,
        })
    }

    pub fn set_sustain(&mut self, active: bool) -> MpeZoneEvent {
        self.sustain_active = active;
        let mut released_channels = Vec::new();
        if !active {
            let held_channels: Vec<u8> = self
                .active_voices
                .iter()
                .filter_map(|(ch, state)| if state.sustain_held { Some(*ch) } else { None })
                .collect();
            for ch in held_channels {
                self.active_voices.remove(&ch);
                let tick = self.next_tick();
                self.last_released_tick.insert(ch, tick);
                released_channels.push(ch);
            }
        }
        MpeZoneEvent::SustainChanged {
            active,
            released_channels,
        }
    }

    pub fn rpn_zone_setup_messages(&self) -> Vec<[u8; 3]> {
        let status = 0xB0 | (self.config.master_channel() - 1);
        vec![
            [status, 101, 0],
            [status, 100, 6],
            [status, 6, self.config.member_channel_count],
            [status, 38, 0],
            [status, 101, 127],
            [status, 100, 127],
        ]
    }

    pub fn rpn_member_bend_range_messages(&self) -> Vec<[u8; 3]> {
        let mut messages = Vec::new();
        for ch in &self.member_channels {
            let status = 0xB0 | (ch - 1);
            messages.push([status, 101, 0]);
            messages.push([status, 100, 0]);
            messages.push([status, 6, self.config.member_pitch_bend_range_semitones]);
            messages.push([status, 38, 0]);
            messages.push([status, 101, 127]);
            messages.push([status, 100, 127]);
        }
        messages
    }

    pub fn reset_all(&mut self) {
        self.active_voices.clear();
        self.sustain_active = false;
        self.master_pitch_bend = PitchBendValue::center();
        self.round_robin_cursor = 0;
        self.tick_counter = 0;
        for ch in &self.member_channels {
            self.last_released_tick.insert(*ch, 0);
        }
    }

    fn next_tick(&mut self) -> u64 {
        self.tick_counter += 1;
        self.tick_counter
    }

    fn ensure_member_channel(&self, channel: u8) -> Result<(), MpeZoneError> {
        validate_channel(channel)?;
        if !self.member_channel_set.contains(&channel) {
            return Err(MpeZoneError::ChannelNotMember {
                zone_id: self.config.zone_id,
                channel,
            });
        }
        Ok(())
    }

    fn select_channel(&mut self, note: u8) -> Result<(u8, Option<u8>), MpeZoneError> {
        if self.config.allocation_policy == MpeAllocationPolicy::ReuseSamePitchFirst {
            if let Some((ch, state)) = self
                .active_voices
                .iter()
                .find(|(_, state)| state.note == note)
            {
                return Ok((*ch, Some(state.note)));
            }
        }

        if let Some(free_ch) = self.pick_free_channel() {
            return Ok((free_ch, None));
        }

        let steal_ch = self.pick_steal_channel()?;
        let stolen_note = self.active_voices.get(&steal_ch).map(|s| s.note);
        Ok((steal_ch, stolen_note))
    }

    fn pick_free_channel(&mut self) -> Option<u8> {
        let len = self.member_channels.len();
        if len == 0 {
            return None;
        }
        match self.config.allocation_policy {
            MpeAllocationPolicy::RoundRobin | MpeAllocationPolicy::ReuseSamePitchFirst => {
                let mut step = 0usize;
                while step < len {
                    let idx = (self.round_robin_cursor + step) % len;
                    let ch = self.member_channels[idx];
                    if !self.active_voices.contains_key(&ch) {
                        self.round_robin_cursor = (idx + 1) % len;
                        return Some(ch);
                    }
                    step += 1;
                }
                None
            }
            MpeAllocationPolicy::OldestSteal | MpeAllocationPolicy::LowestVelocitySteal => self
                .member_channels
                .iter()
                .copied()
                .filter(|ch| !self.active_voices.contains_key(ch))
                .min_by_key(|ch| (self.last_released_tick.get(ch).copied().unwrap_or(0), *ch)),
        }
    }

    fn pick_steal_channel(&mut self) -> Result<u8, MpeZoneError> {
        match self.config.allocation_policy {
            MpeAllocationPolicy::LowestVelocitySteal => self
                .active_voices
                .values()
                .min_by_key(|v| (v.velocity, v.allocated_tick, v.channel))
                .map(|v| v.channel)
                .ok_or(MpeZoneError::ZoneDisabled {
                    zone_id: self.config.zone_id,
                }),
            MpeAllocationPolicy::RoundRobin
            | MpeAllocationPolicy::OldestSteal
            | MpeAllocationPolicy::ReuseSamePitchFirst => self
                .active_voices
                .values()
                .min_by_key(|v| (v.allocated_tick, v.channel))
                .map(|v| v.channel)
                .ok_or(MpeZoneError::ZoneDisabled {
                    zone_id: self.config.zone_id,
                }),
        }
    }
}

fn validate_channel(channel: u8) -> Result<(), MpeZoneError> {
    if !(MIDI_CHANNEL_MIN..=MIDI_CHANNEL_MAX).contains(&channel) {
        return Err(MpeZoneError::InvalidChannel { channel });
    }
    Ok(())
}

fn validate_note(note: u8) -> Result<(), MpeZoneError> {
    if note > MIDI_MAX_DATA_BYTE {
        return Err(MpeZoneError::InvalidNote { note });
    }
    Ok(())
}

fn validate_velocity(velocity: u8) -> Result<(), MpeZoneError> {
    if velocity == 0 || velocity > MIDI_MAX_DATA_BYTE {
        return Err(MpeZoneError::InvalidVelocity { velocity });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
