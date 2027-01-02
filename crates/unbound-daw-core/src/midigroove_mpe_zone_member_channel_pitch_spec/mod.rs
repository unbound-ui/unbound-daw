use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const LOWER_MASTER_CHANNEL: u8 = 0;
const UPPER_MASTER_CHANNEL: u8 = 15;
const MAX_SINGLE_ZONE_MEMBERS: u8 = 15;
const MAX_DUAL_ZONE_MEMBERS: u8 = 14;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_DATA_BYTE: u8 = 127;
const PITCH_BEND_MIN: u16 = 0;
const PITCH_BEND_CENTER: u16 = 8192;
const PITCH_BEND_MAX: u16 = 16383;
const DEFAULT_MEMBER_BEND_SEMITONES: u8 = 48;
const DEFAULT_MASTER_BEND_SEMITONES: u8 = 2;
const MAX_BEND_SEMITONES: u8 = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

impl MpeZoneKind {
    pub fn master_channel(self) -> u8 {
        match self {
            Self::Lower => LOWER_MASTER_CHANNEL,
            Self::Upper => UPPER_MASTER_CHANNEL,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Lower => "低区",
            Self::Upper => "高区",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MpeSpecError {
    MemberCountExceedsSingleLimit {
        zone: MpeZoneKind,
        requested: u8,
        limit: u8,
    },
    ZonesOverlap {
        lower_members: u8,
        upper_members: u8,
        limit: u8,
    },
    ZoneDisabled {
        zone: MpeZoneKind,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidNote {
        note: u8,
    },
    InvalidDataByte {
        value: u8,
    },
    InvalidPitchBendRange {
        semitones: u8,
        limit: u8,
    },
    InvalidPitchBendValue {
        raw: u16,
        max: u16,
    },
    NonFiniteSemitones,
    SemitonesOutOfRange {
        requested_milli: i64,
        limit_semitones: u8,
    },
    DuplicateVoiceKey {
        note: u8,
        note_id: u64,
    },
    VoiceNotFound {
        note: u8,
        note_id: u64,
    },
}

impl fmt::Display for MpeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MemberCountExceedsSingleLimit {
                zone,
                requested,
                limit,
            } => write!(
                f,
                "{}成员通道数量 {} 超出单区上限 {}",
                zone.display_name(),
                requested,
                limit
            ),
            Self::ZonesOverlap {
                lower_members,
                upper_members,
                limit,
            } => write!(
                f,
                "低区成员数 {} 与高区成员数 {} 之和超出双区上限 {}，通道发生重叠",
                lower_members, upper_members, limit
            ),
            Self::ZoneDisabled { zone } => {
                write!(f, "{}尚未启用，无法分配成员通道", zone.display_name())
            }
            Self::InvalidChannel { channel } => {
                write!(f, "无效的通道编号 {}，有效范围为 0 至 15", channel)
            }
            Self::InvalidNote { note } => {
                write!(f, "无效的音符编号 {}，有效范围为 0 至 127", note)
            }
            Self::InvalidDataByte { value } => {
                write!(f, "无效的数据字节 {}，有效范围为 0 至 127", value)
            }
            Self::InvalidPitchBendRange { semitones, limit } => {
                write!(
                    f,
                    "无效的弯音范围 {} 半音，上限为 {} 半音",
                    semitones, limit
                )
            }
            Self::InvalidPitchBendValue { raw, max } => {
                write!(f, "无效的弯音数值 {}，有效范围为 0 至 {}", raw, max)
            }
            Self::NonFiniteSemitones => write!(f, "半音偏移量必须是有限数值"),
            Self::SemitonesOutOfRange {
                requested_milli,
                limit_semitones,
            } => write!(
                f,
                "半音偏移量 {}.{:03} 超出允许范围正负 {} 半音",
                requested_milli / 1000,
                (requested_milli % 1000).abs(),
                limit_semitones
            ),
            Self::DuplicateVoiceKey { note, note_id } => {
                write!(f, "声部标识重复（音符 {}，编号 {}）", note, note_id)
            }
            Self::VoiceNotFound { note, note_id } => {
                write!(f, "未找到对应声部（音符 {}，编号 {}）", note, note_id)
            }
        }
    }
}

impl std::error::Error for MpeSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchBendRangeSpec {
    pub master_semitones: u8,
    pub member_semitones: u8,
}

impl PitchBendRangeSpec {
    pub fn default_spec() -> Self {
        Self {
            master_semitones: DEFAULT_MASTER_BEND_SEMITONES,
            member_semitones: DEFAULT_MEMBER_BEND_SEMITONES,
        }
    }

    pub fn new(master_semitones: u8, member_semitones: u8) -> Result<Self, MpeSpecError> {
        if master_semitones > MAX_BEND_SEMITONES {
            return Err(MpeSpecError::InvalidPitchBendRange {
                semitones: master_semitones,
                limit: MAX_BEND_SEMITONES,
            });
        }
        if member_semitones > MAX_BEND_SEMITONES {
            return Err(MpeSpecError::InvalidPitchBendRange {
                semitones: member_semitones,
                limit: MAX_BEND_SEMITONES,
            });
        }
        Ok(Self {
            master_semitones,
            member_semitones,
        })
    }

    pub fn semitones_to_raw(self, is_master: bool, semitones: f64) -> Result<u16, MpeSpecError> {
        let range = if is_master {
            self.master_semitones
        } else {
            self.member_semitones
        };
        semitones_to_pitch_bend_14bit(semitones, range)
    }

    pub fn raw_to_semitones(self, is_master: bool, raw: u16) -> Result<f64, MpeSpecError> {
        let range = if is_master {
            self.master_semitones
        } else {
            self.member_semitones
        };
        pitch_bend_14bit_to_semitones(raw, range)
    }
}

pub fn default_member_bend_semitones() -> u8 {
    DEFAULT_MEMBER_BEND_SEMITONES
}

pub fn default_master_bend_semitones() -> u8 {
    DEFAULT_MASTER_BEND_SEMITONES
}

pub fn pitch_bend_center_value() -> u16 {
    PITCH_BEND_CENTER
}

pub fn semitones_to_pitch_bend_14bit(
    semitones: f64,
    range_semitones: u8,
) -> Result<u16, MpeSpecError> {
    if !semitones.is_finite() {
        return Err(MpeSpecError::NonFiniteSemitones);
    }
    if range_semitones > MAX_BEND_SEMITONES {
        return Err(MpeSpecError::InvalidPitchBendRange {
            semitones: range_semitones,
            limit: MAX_BEND_SEMITONES,
        });
    }
    let range_f = f64::from(range_semitones);
    if semitones < -range_f || semitones > range_f {
        return Err(MpeSpecError::SemitonesOutOfRange {
            requested_milli: (semitones * 1000.0).round() as i64,
            limit_semitones: range_semitones,
        });
    }
    if range_semitones == 0 {
        return Ok(PITCH_BEND_CENTER);
    }
    let normalized = semitones / range_f;
    let scaled = if normalized >= 0.0 {
        f64::from(PITCH_BEND_CENTER) + normalized * f64::from(PITCH_BEND_MAX - PITCH_BEND_CENTER)
    } else {
        f64::from(PITCH_BEND_CENTER) + normalized * f64::from(PITCH_BEND_CENTER - PITCH_BEND_MIN)
    };
    let rounded = scaled.round();
    let clamped = rounded.clamp(f64::from(PITCH_BEND_MIN), f64::from(PITCH_BEND_MAX));
    Ok(clamped as u16)
}

pub fn pitch_bend_14bit_to_semitones(raw: u16, range_semitones: u8) -> Result<f64, MpeSpecError> {
    if raw > PITCH_BEND_MAX {
        return Err(MpeSpecError::InvalidPitchBendValue {
            raw,
            max: PITCH_BEND_MAX,
        });
    }
    if range_semitones > MAX_BEND_SEMITONES {
        return Err(MpeSpecError::InvalidPitchBendRange {
            semitones: range_semitones,
            limit: MAX_BEND_SEMITONES,
        });
    }
    if raw == PITCH_BEND_CENTER || range_semitones == 0 {
        return Ok(0.0);
    }
    let range_f = f64::from(range_semitones);
    if raw > PITCH_BEND_CENTER {
        let delta = f64::from(raw - PITCH_BEND_CENTER);
        let span = f64::from(PITCH_BEND_MAX - PITCH_BEND_CENTER);
        Ok((delta / span) * range_f)
    } else {
        let delta = f64::from(PITCH_BEND_CENTER - raw);
        let span = f64::from(PITCH_BEND_CENTER - PITCH_BEND_MIN);
        Ok(-(delta / span) * range_f)
    }
}

pub fn split_pitch_bend_lsb_msb(raw: u16) -> Result<(u8, u8), MpeSpecError> {
    if raw > PITCH_BEND_MAX {
        return Err(MpeSpecError::InvalidPitchBendValue {
            raw,
            max: PITCH_BEND_MAX,
        });
    }
    let lsb = (raw & 0x7F) as u8;
    let msb = ((raw >> 7) & 0x7F) as u8;
    Ok((lsb, msb))
}

pub fn combine_pitch_bend_lsb_msb(lsb: u8, msb: u8) -> Result<u16, MpeSpecError> {
    if lsb > MAX_DATA_BYTE {
        return Err(MpeSpecError::InvalidDataByte { value: lsb });
    }
    if msb > MAX_DATA_BYTE {
        return Err(MpeSpecError::InvalidDataByte { value: msb });
    }
    Ok(u16::from(lsb) | (u16::from(msb) << 7))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeZoneConfig {
    lower_members: u8,
    upper_members: u8,
    bend_range: PitchBendRangeSpec,
}

impl MpeZoneConfig {
    pub fn new(
        lower_members: u8,
        upper_members: u8,
        bend_range: PitchBendRangeSpec,
    ) -> Result<Self, MpeSpecError> {
        if lower_members > MAX_SINGLE_ZONE_MEMBERS {
            return Err(MpeSpecError::MemberCountExceedsSingleLimit {
                zone: MpeZoneKind::Lower,
                requested: lower_members,
                limit: MAX_SINGLE_ZONE_MEMBERS,
            });
        }
        if upper_members > MAX_SINGLE_ZONE_MEMBERS {
            return Err(MpeSpecError::MemberCountExceedsSingleLimit {
                zone: MpeZoneKind::Upper,
                requested: upper_members,
                limit: MAX_SINGLE_ZONE_MEMBERS,
            });
        }
        if lower_members > 0 && upper_members > 0 {
            let total = u16::from(lower_members) + u16::from(upper_members);
            if total > u16::from(MAX_DUAL_ZONE_MEMBERS) {
                return Err(MpeSpecError::ZonesOverlap {
                    lower_members,
                    upper_members,
                    limit: MAX_DUAL_ZONE_MEMBERS,
                });
            }
        }
        Ok(Self {
            lower_members,
            upper_members,
            bend_range,
        })
    }

    pub fn single_lower(member_count: u8) -> Result<Self, MpeSpecError> {
        Self::new(member_count, 0, PitchBendRangeSpec::default_spec())
    }

    pub fn single_upper(member_count: u8) -> Result<Self, MpeSpecError> {
        Self::new(0, member_count, PitchBendRangeSpec::default_spec())
    }

    pub fn member_count(&self, zone: MpeZoneKind) -> u8 {
        match zone {
            MpeZoneKind::Lower => self.lower_members,
            MpeZoneKind::Upper => self.upper_members,
        }
    }

    pub fn is_zone_enabled(&self, zone: MpeZoneKind) -> bool {
        self.member_count(zone) > 0
    }

    pub fn bend_range(&self) -> PitchBendRangeSpec {
        self.bend_range
    }

    pub fn member_channels(&self, zone: MpeZoneKind) -> Vec<u8> {
        match zone {
            MpeZoneKind::Lower => {
                if self.lower_members == 0 {
                    Vec::new()
                } else {
                    (1..=self.lower_members).collect()
                }
            }
            MpeZoneKind::Upper => {
                if self.upper_members == 0 {
                    Vec::new()
                } else {
                    let start = UPPER_MASTER_CHANNEL - self.upper_members;
                    (start..UPPER_MASTER_CHANNEL).rev().collect()
                }
            }
        }
    }

    pub fn is_master_channel(&self, channel: u8) -> Result<Option<MpeZoneKind>, MpeSpecError> {
        if channel > UPPER_MASTER_CHANNEL {
            return Err(MpeSpecError::InvalidChannel { channel });
        }
        if channel == LOWER_MASTER_CHANNEL && self.lower_members > 0 {
            Ok(Some(MpeZoneKind::Lower))
        } else if channel == UPPER_MASTER_CHANNEL && self.upper_members > 0 {
            Ok(Some(MpeZoneKind::Upper))
        } else {
            Ok(None)
        }
    }

    pub fn member_zone_of_channel(&self, channel: u8) -> Result<Option<MpeZoneKind>, MpeSpecError> {
        if channel > UPPER_MASTER_CHANNEL {
            return Err(MpeSpecError::InvalidChannel { channel });
        }
        if self.lower_members > 0 && channel >= 1 && channel <= self.lower_members {
            return Ok(Some(MpeZoneKind::Lower));
        }
        if self.upper_members > 0
            && channel >= UPPER_MASTER_CHANNEL - self.upper_members
            && channel < UPPER_MASTER_CHANNEL
        {
            return Ok(Some(MpeZoneKind::Upper));
        }
        Ok(None)
    }

    pub fn unassigned_channels(&self) -> BTreeSet<u8> {
        let mut free: BTreeSet<u8> = (0..=UPPER_MASTER_CHANNEL).collect();
        if self.lower_members > 0 {
            free.remove(&LOWER_MASTER_CHANNEL);
            for ch in self.member_channels(MpeZoneKind::Lower) {
                free.remove(&ch);
            }
        }
        if self.upper_members > 0 {
            free.remove(&UPPER_MASTER_CHANNEL);
            for ch in self.member_channels(MpeZoneKind::Upper) {
                free.remove(&ch);
            }
        }
        free
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VoiceKey {
    pub note: u8,
    pub note_id: u64,
}

impl VoiceKey {
    pub fn new(note: u8, note_id: u64) -> Result<Self, MpeSpecError> {
        if note > MAX_MIDI_NOTE {
            return Err(MpeSpecError::InvalidNote { note });
        }
        Ok(Self { note, note_id })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllocatedVoice {
    pub key: VoiceKey,
    pub zone: MpeZoneKind,
    pub channel: u8,
    pub reused_busy_channel: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ZoneCursorState {
    channels: Vec<u8>,
    next_index: usize,
    active_by_channel: BTreeMap<u8, BTreeSet<VoiceKey>>,
}

impl ZoneCursorState {
    fn new(channels: Vec<u8>) -> Self {
        let mut active_by_channel = BTreeMap::new();
        for ch in &channels {
            active_by_channel.insert(*ch, BTreeSet::new());
        }
        Self {
            channels,
            next_index: 0,
            active_by_channel,
        }
    }

    fn channel_load(&self, channel: u8) -> usize {
        match self.active_by_channel.get(&channel) {
            Some(set) => set.len(),
            None => 0,
        }
    }

    fn pick_channel(&mut self) -> Option<(u8, bool)> {
        let count = self.channels.len();
        if count == 0 {
            return None;
        }
        for offset in 0..count {
            let idx = (self.next_index + offset) % count;
            let ch = self.channels[idx];
            if self.channel_load(ch) == 0 {
                self.next_index = (idx + 1) % count;
                return Some((ch, false));
            }
        }
        let mut best_idx = self.next_index;
        let mut best_load = self.channel_load(self.channels[best_idx]);
        for offset in 1..count {
            let idx = (self.next_index + offset) % count;
            let load = self.channel_load(self.channels[idx]);
            if load < best_load {
                best_load = load;
                best_idx = idx;
            }
        }
        let chosen = self.channels[best_idx];
        self.next_index = (best_idx + 1) % count;
        Some((chosen, true))
    }

    fn record(&mut self, channel: u8, key: VoiceKey) {
        self.active_by_channel
            .entry(channel)
            .or_default()
            .insert(key);
    }

    fn remove(&mut self, channel: u8, key: &VoiceKey) {
        if let Some(set) = self.active_by_channel.get_mut(&channel) {
            set.remove(key);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpeVoiceAllocator {
    config: MpeZoneConfig,
    zones: BTreeMap<MpeZoneKind, ZoneCursorState>,
    active_voices: BTreeMap<VoiceKey, AllocatedVoice>,
}

impl MpeVoiceAllocator {
    pub fn new(config: MpeZoneConfig) -> Self {
        let mut zones = BTreeMap::new();
        if config.is_zone_enabled(MpeZoneKind::Lower) {
            zones.insert(
                MpeZoneKind::Lower,
                ZoneCursorState::new(config.member_channels(MpeZoneKind::Lower)),
            );
        }
        if config.is_zone_enabled(MpeZoneKind::Upper) {
            zones.insert(
                MpeZoneKind::Upper,
                ZoneCursorState::new(config.member_channels(MpeZoneKind::Upper)),
            );
        }
        Self {
            config,
            zones,
            active_voices: BTreeMap::new(),
        }
    }

    pub fn config(&self) -> &MpeZoneConfig {
        &self.config
    }

    pub fn allocate(
        &mut self,
        zone: MpeZoneKind,
        key: VoiceKey,
    ) -> Result<AllocatedVoice, MpeSpecError> {
        if self.active_voices.contains_key(&key) {
            return Err(MpeSpecError::DuplicateVoiceKey {
                note: key.note,
                note_id: key.note_id,
            });
        }
        let state = match self.zones.get_mut(&zone) {
            Some(s) => s,
            None => return Err(MpeSpecError::ZoneDisabled { zone }),
        };
        let (channel, reused_busy_channel) = match state.pick_channel() {
            Some(pair) => pair,
            None => return Err(MpeSpecError::ZoneDisabled { zone }),
        };
        state.record(channel, key);
        let allocated = AllocatedVoice {
            key,
            zone,
            channel,
            reused_busy_channel,
        };
        self.active_voices.insert(key, allocated);
        Ok(allocated)
    }

    pub fn release(&mut self, key: VoiceKey) -> Result<AllocatedVoice, MpeSpecError> {
        let removed = match self.active_voices.remove(&key) {
            Some(voice) => voice,
            None => {
                return Err(MpeSpecError::VoiceNotFound {
                    note: key.note,
                    note_id: key.note_id,
                });
            }
        };
        if let Some(state) = self.zones.get_mut(&removed.zone) {
            state.remove(removed.channel, &key);
        }
        Ok(removed)
    }

    pub fn active_count(&self) -> usize {
        self.active_voices.len()
    }

    pub fn active_count_on_channel(&self, zone: MpeZoneKind, channel: u8) -> usize {
        match self.zones.get(&zone) {
            Some(state) => state.channel_load(channel),
            None => 0,
        }
    }

    pub fn active_voices_in_zone(&self, zone: MpeZoneKind) -> Vec<AllocatedVoice> {
        self.active_voices
            .values()
            .filter(|voice| voice.zone == zone)
            .copied()
            .collect()
    }
}

#[cfg(test)]
mod tests;
