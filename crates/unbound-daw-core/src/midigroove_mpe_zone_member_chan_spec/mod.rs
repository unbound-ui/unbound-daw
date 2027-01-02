use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_MIDI_CHANNEL_INDEX: u8 = 15;
const MAX_MEMBER_CHANNELS_SINGLE_ZONE: u8 = 15;
const MAX_MEMBER_CHANNELS_DUAL_TOTAL: u8 = 14;
const MAX_PITCH_BEND_SEMITONES: u8 = 96;
const MAX_PITCH_BEND_CENTS: u8 = 99;
const DEFAULT_MASTER_BEND_SEMITONES: u8 = 2;
const DEFAULT_MEMBER_BEND_SEMITONES: u8 = 48;
const PITCH_BEND_CENTER_14BIT: u16 = 8192;
const PITCH_BEND_MAX_14BIT: u16 = 16383;
const RPN_MSB_CC: u8 = 101;
const RPN_LSB_CC: u8 = 100;
const DATA_ENTRY_MSB_CC: u8 = 6;
const DATA_ENTRY_LSB_CC: u8 = 38;
const RPN_PITCH_BEND_SENSITIVITY_MSB: u8 = 0;
const RPN_PITCH_BEND_SENSITIVITY_LSB: u8 = 0;
const RPN_MPE_CONFIG_MSB: u8 = 0;
const RPN_MPE_CONFIG_LSB: u8 = 6;
const RPN_NULL_VALUE: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

impl MpeZoneKind {
    pub fn master_channel_index(self) -> u8 {
        match self {
            Self::Lower => 0,
            Self::Upper => MAX_MIDI_CHANNEL_INDEX,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Lower => "下分区",
            Self::Upper => "上分区",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MpeChannelRole {
    Unassigned,
    Master(MpeZoneKind),
    Member(MpeZoneKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PitchBendRangeSpec {
    semitones: u8,
    cents: u8,
}

impl PitchBendRangeSpec {
    pub fn new(semitones: u8, cents: u8) -> Result<Self, MpeZoneError> {
        if semitones > MAX_PITCH_BEND_SEMITONES {
            return Err(MpeZoneError::PitchBendSemitonesOutOfRange {
                actual: semitones,
                max_allowed: MAX_PITCH_BEND_SEMITONES,
            });
        }
        if cents > MAX_PITCH_BEND_CENTS {
            return Err(MpeZoneError::PitchBendCentsOutOfRange {
                actual: cents,
                max_allowed: MAX_PITCH_BEND_CENTS,
            });
        }
        if semitones == MAX_PITCH_BEND_SEMITONES && cents > 0 {
            return Err(MpeZoneError::PitchBendCentsOutOfRange {
                actual: cents,
                max_allowed: 0,
            });
        }
        Ok(Self { semitones, cents })
    }

    pub fn default_master() -> Self {
        Self {
            semitones: DEFAULT_MASTER_BEND_SEMITONES,
            cents: 0,
        }
    }

    pub fn default_member() -> Self {
        Self {
            semitones: DEFAULT_MEMBER_BEND_SEMITONES,
            cents: 0,
        }
    }

    pub fn semitones(self) -> u8 {
        self.semitones
    }

    pub fn cents(self) -> u8 {
        self.cents
    }

    pub fn total_cents(self) -> u32 {
        u32::from(self.semitones) * 100 + u32::from(self.cents)
    }

    pub fn total_semitones(self) -> f64 {
        f64::from(self.semitones) + f64::from(self.cents) / 100.0
    }

    pub fn from_total_cents(total_cents: u32) -> Result<Self, MpeZoneError> {
        let max_total = u32::from(MAX_PITCH_BEND_SEMITONES) * 100;
        if total_cents > max_total {
            return Err(MpeZoneError::PitchBendSemitonesOutOfRange {
                actual: (total_cents / 100).min(u32::from(u8::MAX)) as u8,
                max_allowed: MAX_PITCH_BEND_SEMITONES,
            });
        }
        let semitones = (total_cents / 100) as u8;
        let cents = (total_cents % 100) as u8;
        Self::new(semitones, cents)
    }

    pub fn to_rpn_cc_events(self, channel_index: u8) -> Result<Vec<MidiCcEvent>, MpeZoneError> {
        validate_channel_index(channel_index)?;
        Ok(vec![
            MidiCcEvent {
                channel_index,
                controller: RPN_MSB_CC,
                value: RPN_PITCH_BEND_SENSITIVITY_MSB,
            },
            MidiCcEvent {
                channel_index,
                controller: RPN_LSB_CC,
                value: RPN_PITCH_BEND_SENSITIVITY_LSB,
            },
            MidiCcEvent {
                channel_index,
                controller: DATA_ENTRY_MSB_CC,
                value: self.semitones,
            },
            MidiCcEvent {
                channel_index,
                controller: DATA_ENTRY_LSB_CC,
                value: self.cents,
            },
            MidiCcEvent {
                channel_index,
                controller: RPN_MSB_CC,
                value: RPN_NULL_VALUE,
            },
            MidiCcEvent {
                channel_index,
                controller: RPN_LSB_CC,
                value: RPN_NULL_VALUE,
            },
        ])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiCcEvent {
    pub channel_index: u8,
    pub controller: u8,
    pub value: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct McmMessage {
    pub zone: MpeZoneKind,
    pub member_count: u8,
}

impl McmMessage {
    pub fn new(zone: MpeZoneKind, member_count: u8) -> Result<Self, MpeZoneError> {
        if member_count > MAX_MEMBER_CHANNELS_SINGLE_ZONE {
            return Err(MpeZoneError::ZoneMemberCountOutOfRange {
                zone,
                actual: member_count,
                max_allowed: MAX_MEMBER_CHANNELS_SINGLE_ZONE,
            });
        }
        Ok(Self { zone, member_count })
    }

    pub fn to_rpn_cc_events(self) -> Vec<MidiCcEvent> {
        let ch = self.zone.master_channel_index();
        vec![
            MidiCcEvent {
                channel_index: ch,
                controller: RPN_MSB_CC,
                value: RPN_MPE_CONFIG_MSB,
            },
            MidiCcEvent {
                channel_index: ch,
                controller: RPN_LSB_CC,
                value: RPN_MPE_CONFIG_LSB,
            },
            MidiCcEvent {
                channel_index: ch,
                controller: DATA_ENTRY_MSB_CC,
                value: self.member_count,
            },
            MidiCcEvent {
                channel_index: ch,
                controller: RPN_MSB_CC,
                value: RPN_NULL_VALUE,
            },
            MidiCcEvent {
                channel_index: ch,
                controller: RPN_LSB_CC,
                value: RPN_NULL_VALUE,
            },
        ]
    }

    pub fn from_rpn_cc_events(events: &[MidiCcEvent]) -> Result<Self, MpeZoneError> {
        if events.len() < 3 {
            return Err(MpeZoneError::InvalidMcmSequence {
                reason: "事件数量不足以构成完整的 MPE 配置消息",
            });
        }
        let ch = events[0].channel_index;
        let zone = match ch {
            0 => MpeZoneKind::Lower,
            MAX_MIDI_CHANNEL_INDEX => MpeZoneKind::Upper,
            _ => {
                return Err(MpeZoneError::InvalidMcmChannel { actual: ch });
            }
        };
        let valid_header = events[0].controller == RPN_MSB_CC
            && events[0].value == RPN_MPE_CONFIG_MSB
            && events[1].channel_index == ch
            && events[1].controller == RPN_LSB_CC
            && events[1].value == RPN_MPE_CONFIG_LSB
            && events[2].channel_index == ch
            && events[2].controller == DATA_ENTRY_MSB_CC;
        if !valid_header {
            return Err(MpeZoneError::InvalidMcmSequence {
                reason: "未匹配到标准 RPN 0x0006 通道配置序列",
            });
        }
        Self::new(zone, events[2].value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeZoneConfig {
    lower_member_count: u8,
    upper_member_count: u8,
    lower_master_bend: PitchBendRangeSpec,
    lower_member_bend: PitchBendRangeSpec,
    upper_master_bend: PitchBendRangeSpec,
    upper_member_bend: PitchBendRangeSpec,
}

impl Default for MpeZoneConfig {
    fn default() -> Self {
        Self {
            lower_member_count: 15,
            upper_member_count: 0,
            lower_master_bend: PitchBendRangeSpec::default_master(),
            lower_member_bend: PitchBendRangeSpec::default_member(),
            upper_master_bend: PitchBendRangeSpec::default_master(),
            upper_member_bend: PitchBendRangeSpec::default_member(),
        }
    }
}

impl MpeZoneConfig {
    pub fn new(lower_member_count: u8, upper_member_count: u8) -> Result<Self, MpeZoneError> {
        validate_zone_counts(lower_member_count, upper_member_count)?;
        Ok(Self {
            lower_member_count,
            upper_member_count,
            lower_master_bend: PitchBendRangeSpec::default_master(),
            lower_member_bend: PitchBendRangeSpec::default_member(),
            upper_master_bend: PitchBendRangeSpec::default_master(),
            upper_member_bend: PitchBendRangeSpec::default_member(),
        })
    }

    pub fn with_pitch_bend_ranges(
        mut self,
        zone: MpeZoneKind,
        master: PitchBendRangeSpec,
        member: PitchBendRangeSpec,
    ) -> Self {
        match zone {
            MpeZoneKind::Lower => {
                self.lower_master_bend = master;
                self.lower_member_bend = member;
            }
            MpeZoneKind::Upper => {
                self.upper_master_bend = master;
                self.upper_member_bend = member;
            }
        }
        self
    }

    pub fn lower_member_count(&self) -> u8 {
        self.lower_member_count
    }

    pub fn upper_member_count(&self) -> u8 {
        self.upper_member_count
    }

    pub fn member_count(&self, zone: MpeZoneKind) -> u8 {
        match zone {
            MpeZoneKind::Lower => self.lower_member_count,
            MpeZoneKind::Upper => self.upper_member_count,
        }
    }

    pub fn is_zone_enabled(&self, zone: MpeZoneKind) -> bool {
        self.member_count(zone) > 0
    }

    pub fn is_dual_zone(&self) -> bool {
        self.lower_member_count > 0 && self.upper_member_count > 0
    }

    pub fn master_channel_index(&self, zone: MpeZoneKind) -> Option<u8> {
        if self.is_zone_enabled(zone) {
            Some(zone.master_channel_index())
        } else {
            None
        }
    }

    pub fn member_channels(&self, zone: MpeZoneKind) -> Vec<u8> {
        let count = self.member_count(zone);
        if count == 0 {
            return Vec::new();
        }
        match zone {
            MpeZoneKind::Lower => (1..=count).collect(),
            MpeZoneKind::Upper => {
                let start = MAX_MIDI_CHANNEL_INDEX.saturating_sub(count);
                (start..MAX_MIDI_CHANNEL_INDEX).collect()
            }
        }
    }

    pub fn classify_channel(&self, channel_index: u8) -> Result<MpeChannelRole, MpeZoneError> {
        validate_channel_index(channel_index)?;
        if self.lower_member_count > 0 {
            if channel_index == 0 {
                return Ok(MpeChannelRole::Master(MpeZoneKind::Lower));
            }
            if channel_index <= self.lower_member_count {
                return Ok(MpeChannelRole::Member(MpeZoneKind::Lower));
            }
        }
        if self.upper_member_count > 0 {
            if channel_index == MAX_MIDI_CHANNEL_INDEX {
                return Ok(MpeChannelRole::Master(MpeZoneKind::Upper));
            }
            let upper_start = MAX_MIDI_CHANNEL_INDEX.saturating_sub(self.upper_member_count);
            if channel_index >= upper_start && channel_index < MAX_MIDI_CHANNEL_INDEX {
                return Ok(MpeChannelRole::Member(MpeZoneKind::Upper));
            }
        }
        Ok(MpeChannelRole::Unassigned)
    }

    pub fn master_pitch_bend_range(&self, zone: MpeZoneKind) -> PitchBendRangeSpec {
        match zone {
            MpeZoneKind::Lower => self.lower_master_bend,
            MpeZoneKind::Upper => self.upper_master_bend,
        }
    }

    pub fn member_pitch_bend_range(&self, zone: MpeZoneKind) -> PitchBendRangeSpec {
        match zone {
            MpeZoneKind::Lower => self.lower_member_bend,
            MpeZoneKind::Upper => self.upper_member_bend,
        }
    }

    pub fn build_zone_init_messages(&self, zone: MpeZoneKind) -> Vec<MidiCcEvent> {
        let count = self.member_count(zone);
        let mut events = McmMessage {
            zone,
            member_count: count,
        }
        .to_rpn_cc_events();
        if count > 0 {
            let master_ch = zone.master_channel_index();
            if let Ok(mut master_bend) = self
                .master_pitch_bend_range(zone)
                .to_rpn_cc_events(master_ch)
            {
                events.append(&mut master_bend);
            }
            let member_range = self.member_pitch_bend_range(zone);
            for ch in self.member_channels(zone) {
                if let Ok(mut member_bend) = member_range.to_rpn_cc_events(ch) {
                    events.append(&mut member_bend);
                }
            }
        }
        events
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchBendNegotiation {
    pub zone: MpeZoneKind,
    pub agreed_master: PitchBendRangeSpec,
    pub agreed_member: PitchBendRangeSpec,
    pub master_downgraded: bool,
    pub member_downgraded: bool,
}

pub fn negotiate_pitch_bend_range(
    zone: MpeZoneKind,
    host_master: PitchBendRangeSpec,
    host_member: PitchBendRangeSpec,
    device_master: PitchBendRangeSpec,
    device_member: PitchBendRangeSpec,
) -> Result<PitchBendNegotiation, MpeZoneError> {
    let agreed_master_cents = host_master.total_cents().min(device_master.total_cents());
    let agreed_member_cents = host_member.total_cents().min(device_member.total_cents());
    let agreed_master = PitchBendRangeSpec::from_total_cents(agreed_master_cents)?;
    let agreed_member = PitchBendRangeSpec::from_total_cents(agreed_member_cents)?;
    Ok(PitchBendNegotiation {
        zone,
        agreed_master,
        agreed_member,
        master_downgraded: agreed_master_cents < host_master.total_cents(),
        member_downgraded: agreed_member_cents < host_member.total_cents(),
    })
}

pub fn encode_pitch_bend_14bit(
    semitones_offset: f64,
    range: PitchBendRangeSpec,
) -> Result<u16, MpeZoneError> {
    if !semitones_offset.is_finite() {
        return Err(MpeZoneError::NonFinitePitchBend);
    }
    let max_range = range.total_semitones();
    if max_range <= 0.0 {
        return Ok(PITCH_BEND_CENTER_14BIT);
    }
    let normalized = (semitones_offset / max_range).clamp(-1.0, 1.0);
    let raw = if normalized >= 0.0 {
        f64::from(PITCH_BEND_CENTER_14BIT)
            + normalized * f64::from(PITCH_BEND_MAX_14BIT - PITCH_BEND_CENTER_14BIT)
    } else {
        f64::from(PITCH_BEND_CENTER_14BIT) + normalized * f64::from(PITCH_BEND_CENTER_14BIT)
    };
    let rounded = raw.round().clamp(0.0, f64::from(PITCH_BEND_MAX_14BIT)) as u16;
    Ok(rounded)
}

pub fn decode_pitch_bend_14bit(
    raw_value: u16,
    range: PitchBendRangeSpec,
) -> Result<f64, MpeZoneError> {
    if raw_value > PITCH_BEND_MAX_14BIT {
        return Err(MpeZoneError::RawPitchBendOutOfRange {
            actual: raw_value,
            max_allowed: PITCH_BEND_MAX_14BIT,
        });
    }
    let max_range = range.total_semitones();
    if max_range <= 0.0 {
        return Ok(0.0);
    }
    let normalized = if raw_value >= PITCH_BEND_CENTER_14BIT {
        f64::from(raw_value - PITCH_BEND_CENTER_14BIT)
            / f64::from(PITCH_BEND_MAX_14BIT - PITCH_BEND_CENTER_14BIT)
    } else {
        -f64::from(PITCH_BEND_CENTER_14BIT - raw_value) / f64::from(PITCH_BEND_CENTER_14BIT)
    };
    Ok(normalized * max_range)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceState {
    Active,
    Releasing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceAllocation {
    pub zone: MpeZoneKind,
    pub note_id: u64,
    pub midi_note: u8,
    pub channel_index: u8,
    pub state: VoiceState,
    pub last_event_tick: u64,
    pub sequence: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllocationOutcome {
    pub allocation: VoiceAllocation,
    pub stolen_voice: Option<VoiceAllocation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeAllocatorSnapshot {
    pub lower_total: usize,
    pub lower_active: usize,
    pub lower_releasing: usize,
    pub lower_idle: usize,
    pub upper_total: usize,
    pub upper_active: usize,
    pub upper_releasing: usize,
    pub upper_idle: usize,
    pub active_note_ids: BTreeSet<u64>,
}

#[derive(Debug, Clone)]
pub struct MpeMemberAllocator {
    config: MpeZoneConfig,
    lower_channels: BTreeMap<u8, Option<VoiceAllocation>>,
    upper_channels: BTreeMap<u8, Option<VoiceAllocation>>,
    note_to_channel: BTreeMap<u64, (MpeZoneKind, u8)>,
    next_seq: u64,
}

impl MpeMemberAllocator {
    pub fn new(config: MpeZoneConfig) -> Self {
        let mut lower_channels = BTreeMap::new();
        for ch in config.member_channels(MpeZoneKind::Lower) {
            lower_channels.insert(ch, None);
        }
        let mut upper_channels = BTreeMap::new();
        for ch in config.member_channels(MpeZoneKind::Upper) {
            upper_channels.insert(ch, None);
        }
        Self {
            config,
            lower_channels,
            upper_channels,
            note_to_channel: BTreeMap::new(),
            next_seq: 1,
        }
    }

    pub fn config(&self) -> &MpeZoneConfig {
        &self.config
    }

    pub fn note_on(
        &mut self,
        zone: MpeZoneKind,
        note_id: u64,
        midi_note: u8,
        tick: u64,
    ) -> Result<AllocationOutcome, MpeZoneError> {
        if midi_note > 127 {
            return Err(MpeZoneError::MidiNoteOutOfRange { actual: midi_note });
        }
        if !self.config.is_zone_enabled(zone) {
            return Err(MpeZoneError::ZoneDisabled { zone });
        }
        if self.note_to_channel.contains_key(&note_id) {
            return Err(MpeZoneError::DuplicateNoteId { note_id });
        }

        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);

        let pool = match zone {
            MpeZoneKind::Lower => &mut self.lower_channels,
            MpeZoneKind::Upper => &mut self.upper_channels,
        };

        let mut chosen_idle: Option<u8> = None;
        for (&ch, slot) in pool.iter() {
            if slot.is_none() {
                chosen_idle = Some(ch);
                break;
            }
        }

        let (channel_index, stolen_voice) = if let Some(ch) = chosen_idle {
            (ch, None)
        } else {
            let victim_ch =
                select_steal_candidate(pool).ok_or(MpeZoneError::ZoneDisabled { zone })?;
            let stolen = pool.get(&victim_ch).and_then(|s| *s);
            if let Some(prev) = stolen {
                self.note_to_channel.remove(&prev.note_id);
            }
            (victim_ch, stolen)
        };

        let allocation = VoiceAllocation {
            zone,
            note_id,
            midi_note,
            channel_index,
            state: VoiceState::Active,
            last_event_tick: tick,
            sequence: seq,
        };

        pool.insert(channel_index, Some(allocation));
        self.note_to_channel.insert(note_id, (zone, channel_index));

        Ok(AllocationOutcome {
            allocation,
            stolen_voice,
        })
    }

    pub fn note_release(
        &mut self,
        note_id: u64,
        tick: u64,
    ) -> Result<VoiceAllocation, MpeZoneError> {
        let &(zone, ch) = self
            .note_to_channel
            .get(&note_id)
            .ok_or(MpeZoneError::NoteNotFound { note_id })?;
        let pool = match zone {
            MpeZoneKind::Lower => &mut self.lower_channels,
            MpeZoneKind::Upper => &mut self.upper_channels,
        };
        let slot = pool
            .get_mut(&ch)
            .ok_or(MpeZoneError::NoteNotFound { note_id })?;
        let Some(mut voice) = *slot else {
            return Err(MpeZoneError::NoteNotFound { note_id });
        };
        voice.state = VoiceState::Releasing;
        voice.last_event_tick = tick;
        *slot = Some(voice);
        Ok(voice)
    }

    pub fn note_off(&mut self, note_id: u64) -> Result<u8, MpeZoneError> {
        let (zone, ch) = self
            .note_to_channel
            .remove(&note_id)
            .ok_or(MpeZoneError::NoteNotFound { note_id })?;
        let pool = match zone {
            MpeZoneKind::Lower => &mut self.lower_channels,
            MpeZoneKind::Upper => &mut self.upper_channels,
        };
        pool.insert(ch, None);
        Ok(ch)
    }

    pub fn reconfigure(&mut self, new_config: MpeZoneConfig) -> Vec<VoiceAllocation> {
        let mut displaced = Vec::new();
        let next_lower_set: BTreeSet<u8> = new_config
            .member_channels(MpeZoneKind::Lower)
            .into_iter()
            .collect();
        let next_upper_set: BTreeSet<u8> = new_config
            .member_channels(MpeZoneKind::Upper)
            .into_iter()
            .collect();

        let mut new_lower = BTreeMap::new();
        for &ch in &next_lower_set {
            let existing = self.lower_channels.remove(&ch).flatten();
            new_lower.insert(ch, existing);
        }
        for (_, slot) in core::mem::take(&mut self.lower_channels) {
            if let Some(voice) = slot {
                self.note_to_channel.remove(&voice.note_id);
                displaced.push(voice);
            }
        }

        let mut new_upper = BTreeMap::new();
        for &ch in &next_upper_set {
            let existing = self.upper_channels.remove(&ch).flatten();
            new_upper.insert(ch, existing);
        }
        for (_, slot) in core::mem::take(&mut self.upper_channels) {
            if let Some(voice) = slot {
                self.note_to_channel.remove(&voice.note_id);
                displaced.push(voice);
            }
        }

        self.config = new_config;
        self.lower_channels = new_lower;
        self.upper_channels = new_upper;
        displaced
    }

    pub fn snapshot(&self) -> MpeAllocatorSnapshot {
        let (lower_active, lower_releasing, lower_idle) = count_pool(&self.lower_channels);
        let (upper_active, upper_releasing, upper_idle) = count_pool(&self.upper_channels);
        MpeAllocatorSnapshot {
            lower_total: self.lower_channels.len(),
            lower_active,
            lower_releasing,
            lower_idle,
            upper_total: self.upper_channels.len(),
            upper_active,
            upper_releasing,
            upper_idle,
            active_note_ids: self.note_to_channel.keys().copied().collect(),
        }
    }
}

fn select_steal_candidate(pool: &BTreeMap<u8, Option<VoiceAllocation>>) -> Option<u8> {
    let mut best: Option<(u8, u8, u64, u64)> = None;
    for (&ch, slot) in pool {
        if let Some(voice) = *slot {
            let state_rank = match voice.state {
                VoiceState::Releasing => 0,
                VoiceState::Active => 1,
            };
            let key = (state_rank, ch, voice.last_event_tick, voice.sequence);
            let replace = match best {
                None => true,
                Some((best_rank, _, best_tick, best_seq)) => {
                    (state_rank, voice.last_event_tick, voice.sequence)
                        < (best_rank, best_tick, best_seq)
                }
            };
            if replace {
                best = Some(key);
            }
        }
    }
    best.map(|(_, ch, _, _)| ch)
}

fn count_pool(pool: &BTreeMap<u8, Option<VoiceAllocation>>) -> (usize, usize, usize) {
    let mut active = 0usize;
    let mut releasing = 0usize;
    let mut idle = 0usize;
    for slot in pool.values() {
        match slot {
            None => idle += 1,
            Some(v) => match v.state {
                VoiceState::Active => active += 1,
                VoiceState::Releasing => releasing += 1,
            },
        }
    }
    (active, releasing, idle)
}

fn validate_channel_index(channel_index: u8) -> Result<(), MpeZoneError> {
    if channel_index > MAX_MIDI_CHANNEL_INDEX {
        return Err(MpeZoneError::MidiChannelOutOfRange {
            actual: channel_index,
        });
    }
    Ok(())
}

fn validate_zone_counts(lower_count: u8, upper_count: u8) -> Result<(), MpeZoneError> {
    if lower_count > MAX_MEMBER_CHANNELS_SINGLE_ZONE {
        return Err(MpeZoneError::ZoneMemberCountOutOfRange {
            zone: MpeZoneKind::Lower,
            actual: lower_count,
            max_allowed: MAX_MEMBER_CHANNELS_SINGLE_ZONE,
        });
    }
    if upper_count > MAX_MEMBER_CHANNELS_SINGLE_ZONE {
        return Err(MpeZoneError::ZoneMemberCountOutOfRange {
            zone: MpeZoneKind::Upper,
            actual: upper_count,
            max_allowed: MAX_MEMBER_CHANNELS_SINGLE_ZONE,
        });
    }
    if lower_count > 0
        && upper_count > 0
        && lower_count.saturating_add(upper_count) > MAX_MEMBER_CHANNELS_DUAL_TOTAL
    {
        return Err(MpeZoneError::ZoneOverlap {
            lower_count,
            upper_count,
            max_combined: MAX_MEMBER_CHANNELS_DUAL_TOTAL,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeZoneError {
    MidiChannelOutOfRange {
        actual: u8,
    },
    MidiNoteOutOfRange {
        actual: u8,
    },
    ZoneMemberCountOutOfRange {
        zone: MpeZoneKind,
        actual: u8,
        max_allowed: u8,
    },
    ZoneOverlap {
        lower_count: u8,
        upper_count: u8,
        max_combined: u8,
    },
    ZoneDisabled {
        zone: MpeZoneKind,
    },
    PitchBendSemitonesOutOfRange {
        actual: u8,
        max_allowed: u8,
    },
    PitchBendCentsOutOfRange {
        actual: u8,
        max_allowed: u8,
    },
    RawPitchBendOutOfRange {
        actual: u16,
        max_allowed: u16,
    },
    NonFinitePitchBend,
    InvalidMcmChannel {
        actual: u8,
    },
    InvalidMcmSequence {
        reason: &'static str,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    NoteNotFound {
        note_id: u64,
    },
}

impl fmt::Display for MpeZoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MidiChannelOutOfRange { actual } => {
                write!(f, "MIDI 通道索引越界：{actual}，合法范围为 0..=15")
            }
            Self::MidiNoteOutOfRange { actual } => {
                write!(f, "MIDI 音符号越界：{actual}，合法范围为 0..=127")
            }
            Self::ZoneMemberCountOutOfRange {
                zone,
                actual,
                max_allowed,
            } => {
                write!(
                    f,
                    "{}成员通道数越界：{actual}，最大允许 {max_allowed}",
                    zone.display_name()
                )
            }
            Self::ZoneOverlap {
                lower_count,
                upper_count,
                max_combined,
            } => {
                write!(
                    f,
                    "上下分区成员通道重叠：下分区 {lower_count} + 上分区 {upper_count} 超过双区上限 {max_combined}"
                )
            }
            Self::ZoneDisabled { zone } => {
                write!(f, "{}未启用，无法分配成员通道", zone.display_name())
            }
            Self::PitchBendSemitonesOutOfRange {
                actual,
                max_allowed,
            } => {
                write!(f, "弯音半音范围越界：{actual}，最大允许 {max_allowed}")
            }
            Self::PitchBendCentsOutOfRange {
                actual,
                max_allowed,
            } => {
                write!(f, "弯音音分范围越界：{actual}，最大允许 {max_allowed}")
            }
            Self::RawPitchBendOutOfRange {
                actual,
                max_allowed,
            } => {
                write!(f, "14 位弯音原始值越界：{actual}，最大允许 {max_allowed}")
            }
            Self::NonFinitePitchBend => {
                write!(f, "弯音半音偏移量必须为有限数值")
            }
            Self::InvalidMcmChannel { actual } => {
                write!(
                    f,
                    "无效的 MPE 配置消息主通道索引：{actual}，仅允许 0（下分区）或 15（上分区）"
                )
            }
            Self::InvalidMcmSequence { reason } => {
                write!(f, "无效的 MPE 配置消息序列：{reason}")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "音符标识重复：{note_id} 已占用成员通道")
            }
            Self::NoteNotFound { note_id } => {
                write!(f, "未找到音符标识：{note_id}")
            }
        }
    }
}

impl std::error::Error for MpeZoneError {}

#[cfg(test)]
mod tests;
