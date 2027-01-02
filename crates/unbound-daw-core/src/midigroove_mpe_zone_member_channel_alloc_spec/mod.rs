use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_SINGLE_ZONE_MEMBERS: u8 = 15;
const MAX_COMBINED_DUAL_ZONE_MEMBERS: u8 = 14;
const MAX_PITCH_BEND_RANGE_SEMITONES: u8 = 96;
const LOWER_MASTER_CHANNEL: u8 = 0;
const UPPER_MASTER_CHANNEL: u8 = 15;
const MAX_MIDI_DATA: u8 = 127;
const CC_RPN_MSB: u8 = 101;
const CC_RPN_LSB: u8 = 100;
const CC_DATA_ENTRY_MSB: u8 = 6;
const CC_DATA_ENTRY_LSB: u8 = 38;
const RPN_NULL_VALUE: u8 = 127;
const PITCH_BEND_CENTER: i32 = 8192;
const PITCH_BEND_MIN: i32 = 0;
const PITCH_BEND_MAX: i32 = 16383;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Lower => "下区",
            Self::Upper => "上区",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceStealPolicy {
    OldestActive,
    LowestVelocity,
    QuietOrReleasingFirst,
    RejectWhenFull,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MpeZoneConfig {
    pub lower_member_count: u8,
    pub upper_member_count: u8,
    pub lower_pitch_bend_range_semitones: u8,
    pub upper_pitch_bend_range_semitones: u8,
    pub master_pitch_bend_range_semitones: u8,
    pub steal_policy: VoiceStealPolicy,
}

impl Default for MpeZoneConfig {
    fn default() -> Self {
        Self {
            lower_member_count: 15,
            upper_member_count: 0,
            lower_pitch_bend_range_semitones: 48,
            upper_pitch_bend_range_semitones: 48,
            master_pitch_bend_range_semitones: 2,
            steal_policy: VoiceStealPolicy::QuietOrReleasingFirst,
        }
    }
}

impl MpeZoneConfig {
    pub fn validate(&self) -> Result<(), MpeZoneError> {
        if self.lower_member_count > MAX_SINGLE_ZONE_MEMBERS {
            return Err(MpeZoneError::MemberCountOutOfRange {
                zone: MpeZone::Lower,
                count: self.lower_member_count,
            });
        }
        if self.upper_member_count > MAX_SINGLE_ZONE_MEMBERS {
            return Err(MpeZoneError::MemberCountOutOfRange {
                zone: MpeZone::Upper,
                count: self.upper_member_count,
            });
        }
        if self.lower_member_count > 0
            && self.upper_member_count > 0
            && self
                .lower_member_count
                .saturating_add(self.upper_member_count)
                > MAX_COMBINED_DUAL_ZONE_MEMBERS
        {
            return Err(MpeZoneError::ZoneOverlap {
                lower_members: self.lower_member_count,
                upper_members: self.upper_member_count,
            });
        }
        for semitones in [
            self.lower_pitch_bend_range_semitones,
            self.upper_pitch_bend_range_semitones,
            self.master_pitch_bend_range_semitones,
        ] {
            if semitones > MAX_PITCH_BEND_RANGE_SEMITONES {
                return Err(MpeZoneError::PitchBendRangeOutOfRange { semitones });
            }
        }
        Ok(())
    }

    pub fn member_channels(&self, zone: MpeZone) -> Vec<u8> {
        match zone {
            MpeZone::Lower => {
                let mut out = Vec::with_capacity(usize::from(self.lower_member_count));
                for offset in 1..=self.lower_member_count {
                    out.push(offset);
                }
                out
            }
            MpeZone::Upper => {
                let mut out = Vec::with_capacity(usize::from(self.upper_member_count));
                for offset in 1..=self.upper_member_count {
                    out.push(UPPER_MASTER_CHANNEL.saturating_sub(offset));
                }
                out
            }
        }
    }

    pub fn zone_pitch_bend_range(&self, zone: MpeZone) -> u8 {
        match zone {
            MpeZone::Lower => self.lower_pitch_bend_range_semitones,
            MpeZone::Upper => self.upper_pitch_bend_range_semitones,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MpeZoneError {
    ZoneOverlap {
        lower_members: u8,
        upper_members: u8,
    },
    MemberCountOutOfRange {
        zone: MpeZone,
        count: u8,
    },
    PitchBendRangeOutOfRange {
        semitones: u8,
    },
    ZoneDisabled {
        zone: MpeZone,
    },
    NoteOutOfRange {
        note: u8,
    },
    VelocityOutOfRange {
        velocity: u8,
    },
    ChannelNotInZone {
        zone: MpeZone,
        channel: u8,
    },
    ZoneExhausted {
        zone: MpeZone,
    },
    VoiceNotFound {
        zone: MpeZone,
        channel: u8,
    },
}

impl fmt::Display for MpeZoneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZoneOverlap {
                lower_members,
                upper_members,
            } => write!(
                f,
                "上下区成员通道总数超限并发生重叠：下区 {}，上区 {}，双区合计上限为 {}",
                lower_members, upper_members, MAX_COMBINED_DUAL_ZONE_MEMBERS
            ),
            Self::MemberCountOutOfRange { zone, count } => write!(
                f,
                "{}成员通道数量超出合法范围：{}（合法范围 0..={}）",
                zone.display_name(),
                count,
                MAX_SINGLE_ZONE_MEMBERS
            ),
            Self::PitchBendRangeOutOfRange { semitones } => write!(
                f,
                "弯音范围超出合法范围：{} 半音（合法范围 0..={}）",
                semitones, MAX_PITCH_BEND_RANGE_SEMITONES
            ),
            Self::ZoneDisabled { zone } => {
                write!(f, "{}当前未启用成员通道，无法分配声部", zone.display_name())
            }
            Self::NoteOutOfRange { note } => {
                write!(f, "音符号超出合法范围：{}（合法范围 0..=127）", note)
            }
            Self::VelocityOutOfRange { velocity } => {
                write!(f, "力度值超出合法范围：{}（合法范围 0..=127）", velocity)
            }
            Self::ChannelNotInZone { zone, channel } => write!(
                f,
                "通道 {} 不属于{}的成员通道集合",
                channel,
                zone.display_name()
            ),
            Self::ZoneExhausted { zone } => write!(
                f,
                "{}成员通道已全部占满且策略拒绝窃取声部",
                zone.display_name()
            ),
            Self::VoiceNotFound { zone, channel } => {
                write!(
                    f,
                    "{}通道 {} 上不存在活跃或释放中声部",
                    zone.display_name(),
                    channel
                )
            }
        }
    }
}

impl std::error::Error for MpeZoneError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PitchBendSyncMessage {
    pub channel: u8,
    pub controller: u8,
    pub value: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PitchBendRangeReport {
    pub zone: MpeZone,
    pub master_semitones: u8,
    pub member_semitones: u8,
    pub messages: Vec<PitchBendSyncMessage>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MpeVoiceState {
    pub zone: MpeZone,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub alloc_seq: u64,
    pub start_tick: u64,
    pub release_tick: Option<u64>,
    pub pitch_bend_range_semitones: u8,
    pub pitch_bend_14bit: u16,
    pub slide_cc74: u8,
    pub pressure: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MpeAllocationOutcome {
    pub zone: MpeZone,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub alloc_seq: u64,
    pub pitch_bend_range_semitones: u8,
    pub stolen_voice: Option<MpeVoiceState>,
    pub reused_released: bool,
}

#[derive(Clone, Debug)]
struct ZoneState {
    member_channels: Vec<u8>,
    member_set: BTreeSet<u8>,
    round_robin_cursor: usize,
    voices: BTreeMap<u8, MpeVoiceState>,
    released_channels: BTreeSet<u8>,
    pitch_bend_range_semitones: u8,
    sync_revision: u64,
}

impl ZoneState {
    fn new(member_channels: Vec<u8>, pitch_bend_range_semitones: u8) -> Self {
        let member_set = member_channels.iter().copied().collect();
        Self {
            member_channels,
            member_set,
            round_robin_cursor: 0,
            voices: BTreeMap::new(),
            released_channels: BTreeSet::new(),
            pitch_bend_range_semitones,
            sync_revision: 0,
        }
    }

    fn find_free_round_robin(&mut self) -> Option<u8> {
        let total = self.member_channels.len();
        if total == 0 {
            return None;
        }
        let start = self.round_robin_cursor % total;
        for step in 0..total {
            let idx = (start + step) % total;
            let ch = self.member_channels[idx];
            if !self.voices.contains_key(&ch) {
                self.round_robin_cursor = (idx + 1) % total;
                return Some(ch);
            }
        }
        None
    }

    fn find_oldest_released(&self) -> Option<u8> {
        let mut best: Option<(u64, u64, u8)> = None;
        for &ch in &self.released_channels {
            if let Some(voice) = self.voices.get(&ch) {
                let rel_tick = voice.release_tick.unwrap_or(voice.start_tick);
                let candidate = (rel_tick, voice.alloc_seq, ch);
                match best {
                    None => best = Some(candidate),
                    Some(current) if candidate < current => best = Some(candidate),
                    Some(_) => {}
                }
            }
        }
        best.map(|entry| entry.2)
    }

    fn find_steal_victim(&self, policy: VoiceStealPolicy) -> Option<u8> {
        if policy == VoiceStealPolicy::RejectWhenFull {
            return None;
        }
        let mut best_key: Option<(u8, u8, u64, u8)> = None;
        for (&ch, voice) in &self.voices {
            let release_rank = if self.released_channels.contains(&ch) {
                0
            } else {
                1
            };
            let key = match policy {
                VoiceStealPolicy::OldestActive => (0, 0, voice.alloc_seq, ch),
                VoiceStealPolicy::LowestVelocity => (0, voice.velocity, voice.alloc_seq, ch),
                VoiceStealPolicy::QuietOrReleasingFirst => {
                    (release_rank, voice.velocity, voice.alloc_seq, ch)
                }
                VoiceStealPolicy::RejectWhenFull => return None,
            };
            match best_key {
                None => best_key = Some(key),
                Some(current) if key < current => best_key = Some(key),
                Some(_) => {}
            }
        }
        best_key.map(|entry| entry.3)
    }
}

#[derive(Clone, Debug)]
pub struct MpeZoneAllocator {
    config: MpeZoneConfig,
    lower: ZoneState,
    upper: ZoneState,
    next_seq: u64,
}

impl MpeZoneAllocator {
    pub fn new(config: MpeZoneConfig) -> Result<Self, MpeZoneError> {
        config.validate()?;
        let lower = ZoneState::new(
            config.member_channels(MpeZone::Lower),
            config.lower_pitch_bend_range_semitones,
        );
        let upper = ZoneState::new(
            config.member_channels(MpeZone::Upper),
            config.upper_pitch_bend_range_semitones,
        );
        Ok(Self {
            config,
            lower,
            upper,
            next_seq: 1,
        })
    }

    pub fn config(&self) -> MpeZoneConfig {
        self.config
    }

    pub fn member_channels(&self, zone: MpeZone) -> &[u8] {
        &self.zone_ref(zone).member_channels
    }

    pub fn active_voice_count(&self, zone: MpeZone) -> usize {
        let state = self.zone_ref(zone);
        state
            .voices
            .keys()
            .filter(|ch| !state.released_channels.contains(ch))
            .count()
    }

    pub fn occupied_channel_count(&self, zone: MpeZone) -> usize {
        self.zone_ref(zone).voices.len()
    }

    pub fn sync_revision(&self, zone: MpeZone) -> u64 {
        self.zone_ref(zone).sync_revision
    }

    pub fn voice(&self, zone: MpeZone, channel: u8) -> Option<&MpeVoiceState> {
        self.zone_ref(zone).voices.get(&channel)
    }

    pub fn allocate_note(
        &mut self,
        zone: MpeZone,
        note: u8,
        velocity: u8,
        start_tick: u64,
    ) -> Result<MpeAllocationOutcome, MpeZoneError> {
        if note > MAX_MIDI_DATA {
            return Err(MpeZoneError::NoteOutOfRange { note });
        }
        if velocity > MAX_MIDI_DATA {
            return Err(MpeZoneError::VelocityOutOfRange { velocity });
        }
        let policy = self.config.steal_policy;
        let seq = self.next_seq;
        let state = self.zone_mut(zone);
        if state.member_channels.is_empty() {
            return Err(MpeZoneError::ZoneDisabled { zone });
        }
        let (channel, stolen_voice, reused_released) =
            if let Some(free_ch) = state.find_free_round_robin() {
                (free_ch, None, false)
            } else if let Some(rel_ch) = state.find_oldest_released() {
                let prev = state.voices.remove(&rel_ch);
                state.released_channels.remove(&rel_ch);
                (rel_ch, prev, true)
            } else if let Some(victim_ch) = state.find_steal_victim(policy) {
                let prev = state.voices.remove(&victim_ch);
                state.released_channels.remove(&victim_ch);
                (victim_ch, prev, false)
            } else {
                return Err(MpeZoneError::ZoneExhausted { zone });
            };
        let bend_range = state.pitch_bend_range_semitones;
        let voice = MpeVoiceState {
            zone,
            channel,
            note,
            velocity,
            alloc_seq: seq,
            start_tick,
            release_tick: None,
            pitch_bend_range_semitones: bend_range,
            pitch_bend_14bit: PITCH_BEND_CENTER as u16,
            slide_cc74: 64,
            pressure: 0,
        };
        state.voices.insert(channel, voice);
        self.next_seq = self.next_seq.saturating_add(1);
        Ok(MpeAllocationOutcome {
            zone,
            channel,
            note,
            velocity,
            alloc_seq: seq,
            pitch_bend_range_semitones: bend_range,
            stolen_voice,
            reused_released,
        })
    }

    pub fn mark_note_off(
        &mut self,
        zone: MpeZone,
        channel: u8,
        release_tick: u64,
    ) -> Result<(), MpeZoneError> {
        let state = self.zone_mut(zone);
        if !state.member_set.contains(&channel) {
            return Err(MpeZoneError::ChannelNotInZone { zone, channel });
        }
        let Some(voice) = state.voices.get_mut(&channel) else {
            return Err(MpeZoneError::VoiceNotFound { zone, channel });
        };
        voice.release_tick = Some(release_tick);
        state.released_channels.insert(channel);
        Ok(())
    }

    pub fn retire_channel(
        &mut self,
        zone: MpeZone,
        channel: u8,
    ) -> Result<MpeVoiceState, MpeZoneError> {
        let state = self.zone_mut(zone);
        if !state.member_set.contains(&channel) {
            return Err(MpeZoneError::ChannelNotInZone { zone, channel });
        }
        state.released_channels.remove(&channel);
        state
            .voices
            .remove(&channel)
            .ok_or(MpeZoneError::VoiceNotFound { zone, channel })
    }

    pub fn update_expression(
        &mut self,
        zone: MpeZone,
        channel: u8,
        semitone_offset: f64,
        slide_cc74: u8,
        pressure: u8,
    ) -> Result<u16, MpeZoneError> {
        let state = self.zone_mut(zone);
        if !state.member_set.contains(&channel) {
            return Err(MpeZoneError::ChannelNotInZone { zone, channel });
        }
        let Some(voice) = state.voices.get_mut(&channel) else {
            return Err(MpeZoneError::VoiceNotFound { zone, channel });
        };
        let encoded = encode_pitch_bend_14bit(semitone_offset, voice.pitch_bend_range_semitones)?;
        voice.pitch_bend_14bit = encoded;
        voice.slide_cc74 = slide_cc74.min(MAX_MIDI_DATA);
        voice.pressure = pressure.min(MAX_MIDI_DATA);
        Ok(encoded)
    }

    pub fn sync_pitch_bend_range(
        &mut self,
        zone: MpeZone,
        member_semitones: u8,
        master_semitones: u8,
    ) -> Result<PitchBendRangeReport, MpeZoneError> {
        if member_semitones > MAX_PITCH_BEND_RANGE_SEMITONES {
            return Err(MpeZoneError::PitchBendRangeOutOfRange {
                semitones: member_semitones,
            });
        }
        if master_semitones > MAX_PITCH_BEND_RANGE_SEMITONES {
            return Err(MpeZoneError::PitchBendRangeOutOfRange {
                semitones: master_semitones,
            });
        }
        let state = self.zone_mut(zone);
        if state.member_channels.is_empty() {
            return Err(MpeZoneError::ZoneDisabled { zone });
        }
        state.pitch_bend_range_semitones = member_semitones;
        state.sync_revision = state.sync_revision.saturating_add(1);
        for voice in state.voices.values_mut() {
            voice.pitch_bend_range_semitones = member_semitones;
        }
        let mut messages = Vec::with_capacity((state.member_channels.len() + 1) * 6);
        append_rpn0_messages(&mut messages, zone.master_channel(), master_semitones);
        for &ch in &state.member_channels {
            append_rpn0_messages(&mut messages, ch, member_semitones);
        }
        match zone {
            MpeZone::Lower => self.config.lower_pitch_bend_range_semitones = member_semitones,
            MpeZone::Upper => self.config.upper_pitch_bend_range_semitones = member_semitones,
        }
        self.config.master_pitch_bend_range_semitones = master_semitones;
        Ok(PitchBendRangeReport {
            zone,
            master_semitones,
            member_semitones,
            messages,
        })
    }

    pub fn reconfigure(
        &mut self,
        new_config: MpeZoneConfig,
    ) -> Result<Vec<MpeVoiceState>, MpeZoneError> {
        new_config.validate()?;
        let mut evicted = Vec::new();
        apply_zone_reconfigure(
            &mut self.lower,
            new_config.member_channels(MpeZone::Lower),
            new_config.lower_pitch_bend_range_semitones,
            &mut evicted,
        );
        apply_zone_reconfigure(
            &mut self.upper,
            new_config.member_channels(MpeZone::Upper),
            new_config.upper_pitch_bend_range_semitones,
            &mut evicted,
        );
        self.config = new_config;
        Ok(evicted)
    }

    fn zone_ref(&self, zone: MpeZone) -> &ZoneState {
        match zone {
            MpeZone::Lower => &self.lower,
            MpeZone::Upper => &self.upper,
        }
    }

    fn zone_mut(&mut self, zone: MpeZone) -> &mut ZoneState {
        match zone {
            MpeZone::Lower => &mut self.lower,
            MpeZone::Upper => &mut self.upper,
        }
    }
}

fn apply_zone_reconfigure(
    state: &mut ZoneState,
    new_members: Vec<u8>,
    new_bend_range: u8,
    evicted: &mut Vec<MpeVoiceState>,
) {
    let new_set: BTreeSet<u8> = new_members.iter().copied().collect();
    let removed_channels: Vec<u8> = state
        .voices
        .keys()
        .copied()
        .filter(|ch| !new_set.contains(ch))
        .collect();
    for ch in removed_channels {
        state.released_channels.remove(&ch);
        if let Some(voice) = state.voices.remove(&ch) {
            evicted.push(voice);
        }
    }
    state.member_channels = new_members;
    state.member_set = new_set;
    if state.member_channels.is_empty() {
        state.round_robin_cursor = 0;
    } else {
        state.round_robin_cursor %= state.member_channels.len();
    }
    state.pitch_bend_range_semitones = new_bend_range;
    for voice in state.voices.values_mut() {
        voice.pitch_bend_range_semitones = new_bend_range;
    }
    state.sync_revision = state.sync_revision.saturating_add(1);
}

fn append_rpn0_messages(out: &mut Vec<PitchBendSyncMessage>, channel: u8, semitones: u8) {
    out.push(PitchBendSyncMessage {
        channel,
        controller: CC_RPN_MSB,
        value: 0,
    });
    out.push(PitchBendSyncMessage {
        channel,
        controller: CC_RPN_LSB,
        value: 0,
    });
    out.push(PitchBendSyncMessage {
        channel,
        controller: CC_DATA_ENTRY_MSB,
        value: semitones,
    });
    out.push(PitchBendSyncMessage {
        channel,
        controller: CC_DATA_ENTRY_LSB,
        value: 0,
    });
    out.push(PitchBendSyncMessage {
        channel,
        controller: CC_RPN_MSB,
        value: RPN_NULL_VALUE,
    });
    out.push(PitchBendSyncMessage {
        channel,
        controller: CC_RPN_LSB,
        value: RPN_NULL_VALUE,
    });
}

pub fn encode_pitch_bend_14bit(
    semitone_offset: f64,
    range_semitones: u8,
) -> Result<u16, MpeZoneError> {
    if range_semitones > MAX_PITCH_BEND_RANGE_SEMITONES {
        return Err(MpeZoneError::PitchBendRangeOutOfRange {
            semitones: range_semitones,
        });
    }
    if range_semitones == 0 || !semitone_offset.is_finite() {
        return Ok(PITCH_BEND_CENTER as u16);
    }
    let normalized = (semitone_offset / f64::from(range_semitones)).clamp(-1.0, 1.0);
    let raw = (normalized * f64::from(PITCH_BEND_CENTER)).round() as i32 + PITCH_BEND_CENTER;
    Ok(raw.clamp(PITCH_BEND_MIN, PITCH_BEND_MAX) as u16)
}

#[cfg(test)]
mod tests;
