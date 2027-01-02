use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MIDI_NOTE_MAX: u8 = 127;
const MIDI_CHANNEL_MIN: u8 = 1;
const MIDI_CHANNEL_MAX: u8 = 16;
const DEFAULT_DRUM_CHANNEL: u8 = 10;
const GM_PERCUSSION_NOTE_MIN: u8 = 35;
const GM_PERCUSSION_NOTE_MAX: u8 = 81;
const MAX_DRUM_MAP_ENTRIES: usize = 128;
const MAX_NAME_BYTES: usize = 64;
const MAX_CHOKE_GROUP: u8 = 16;
const VELOCITY_MAX: u8 = 127;
const MAX_TRANSPOSE_SEMITONES: i16 = 127;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrumMapError {
    InvalidInputNote {
        note: u8,
    },
    InvalidOutputNote {
        note: u8,
    },
    InvalidDisplayNote {
        note: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidVelocityRange {
        min: u8,
        max: u8,
    },
    InvalidChokeGroup {
        group: u8,
    },
    EmptyEntryName {
        input_note: u8,
    },
    EntryNameTooLong {
        input_note: u8,
        len: usize,
        max: usize,
    },
    EntryNameControlChar {
        input_note: u8,
    },
    DuplicateInputNote {
        input_note: u8,
    },
    UnmappedInputNote {
        input_note: u8,
    },
    MapCapacityExceeded {
        count: usize,
        max: usize,
    },
    InvalidTransposeSemitones {
        semitones: i16,
    },
    OutputNoteOverflow {
        input_note: u8,
        base_output: u8,
        transpose: i16,
    },
    NonGmNote {
        note: u8,
    },
}

impl fmt::Display for DrumMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInputNote { note } => {
                write!(f, "输入音高超出 MIDI 范围 0..=127：实际为 {note}")
            }
            Self::InvalidOutputNote { note } => {
                write!(f, "输出音高超出 MIDI 范围 0..=127：实际为 {note}")
            }
            Self::InvalidDisplayNote { note } => {
                write!(f, "显示音高超出 MIDI 范围 0..=127：实际为 {note}")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道超出有效范围 1..=16：实际为 {channel}")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度超出 MIDI 范围 0..=127：实际为 {velocity}")
            }
            Self::InvalidVelocityRange { min, max } => {
                write!(f, "力度区间无效：最小值 {min} 大于最大值 {max}")
            }
            Self::InvalidChokeGroup { group } => {
                write!(f, "闭音组编号超出范围 0..=16：实际为 {group}")
            }
            Self::EmptyEntryName { input_note } => {
                write!(f, "输入音高 {input_note} 的鼓件名称不能为空")
            }
            Self::EntryNameTooLong {
                input_note,
                len,
                max,
            } => {
                write!(
                    f,
                    "输入音高 {input_note} 的鼓件名称过长：{len} 字节（上限 {max} 字节）"
                )
            }
            Self::EntryNameControlChar { input_note } => {
                write!(f, "输入音高 {input_note} 的鼓件名称包含非法控制字符")
            }
            Self::DuplicateInputNote { input_note } => {
                write!(f, "鼓组映射表中已存在重复的输入音高 {input_note}")
            }
            Self::UnmappedInputNote { input_note } => {
                write!(f, "鼓组映射表中未找到输入音高 {input_note} 的映射条目")
            }
            Self::MapCapacityExceeded { count, max } => {
                write!(f, "鼓组映射表条目数超限：{count}（上限 {max}）")
            }
            Self::InvalidTransposeSemitones { semitones } => {
                write!(f, "移调半音数超出范围 -127..=127：实际为 {semitones}")
            }
            Self::OutputNoteOverflow {
                input_note,
                base_output,
                transpose,
            } => {
                write!(
                    f,
                    "输入音高 {input_note} 的输出音高 {base_output} 移调 {transpose} 半音后越界"
                )
            }
            Self::NonGmNote { note } => {
                write!(f, "音高 {note} 不在标准 GM1 打击乐范围 35..=81 内")
            }
        }
    }
}

impl Error for DrumMapError {}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DrumCategory {
    Kick,
    Snare,
    HiHat,
    Tom,
    Cymbal,
    Percussion,
    Effect,
}

impl DrumCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Kick => "底鼓",
            Self::Snare => "军鼓",
            Self::HiHat => "踩镲",
            Self::Tom => "桶鼓",
            Self::Cymbal => "吊镲",
            Self::Percussion => "打击乐",
            Self::Effect => "音效",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct GmDrumSpec {
    pub note: u8,
    pub name_en: &'static str,
    pub name_zh: &'static str,
    pub category: DrumCategory,
    pub default_choke_group: u8,
}

pub fn gm_standard_range() -> (u8, u8) {
    (GM_PERCUSSION_NOTE_MIN, GM_PERCUSSION_NOTE_MAX)
}

pub fn default_drum_channel() -> u8 {
    DEFAULT_DRUM_CHANNEL
}

pub fn gm_drum_spec(note: u8) -> Option<GmDrumSpec> {
    let (name_en, name_zh, category, default_choke_group) = match note {
        35 => ("Acoustic Bass Drum", "原声大鼓", DrumCategory::Kick, 0),
        36 => ("Bass Drum 1", "底鼓 1", DrumCategory::Kick, 0),
        37 => ("Side Stick", "边击", DrumCategory::Snare, 0),
        38 => ("Acoustic Snare", "原声军鼓", DrumCategory::Snare, 0),
        39 => ("Hand Clap", "拍手", DrumCategory::Percussion, 0),
        40 => ("Electric Snare", "电军鼓", DrumCategory::Snare, 0),
        41 => ("Low Floor Tom", "低落地桶鼓", DrumCategory::Tom, 0),
        42 => ("Closed Hi-Hat", "闭踩镲", DrumCategory::HiHat, 1),
        43 => ("High Floor Tom", "高落地桶鼓", DrumCategory::Tom, 0),
        44 => ("Pedal Hi-Hat", "脚踩镲", DrumCategory::HiHat, 1),
        45 => ("Low Tom", "低桶鼓", DrumCategory::Tom, 0),
        46 => ("Open Hi-Hat", "开踩镲", DrumCategory::HiHat, 1),
        47 => ("Low-Mid Tom", "中低桶鼓", DrumCategory::Tom, 0),
        48 => ("Hi-Mid Tom", "中高桶鼓", DrumCategory::Tom, 0),
        49 => ("Crash Cymbal 1", "碎音镲 1", DrumCategory::Cymbal, 0),
        50 => ("High Tom", "高桶鼓", DrumCategory::Tom, 0),
        51 => ("Ride Cymbal 1", "叮叮镲 1", DrumCategory::Cymbal, 0),
        52 => ("Chinese Cymbal", "中国镲", DrumCategory::Cymbal, 0),
        53 => ("Ride Bell", "叮叮镲帽", DrumCategory::Cymbal, 0),
        54 => ("Tambourine", "铃鼓", DrumCategory::Percussion, 0),
        55 => ("Splash Cymbal", "水花镲", DrumCategory::Cymbal, 0),
        56 => ("Cowbell", "牛铃", DrumCategory::Percussion, 0),
        57 => ("Crash Cymbal 2", "碎音镲 2", DrumCategory::Cymbal, 0),
        58 => ("Vibraslap", "颤音器", DrumCategory::Effect, 0),
        59 => ("Ride Cymbal 2", "叮叮镲 2", DrumCategory::Cymbal, 0),
        60 => ("Hi Bongo", "高邦戈鼓", DrumCategory::Percussion, 0),
        61 => ("Low Bongo", "低邦戈鼓", DrumCategory::Percussion, 0),
        62 => ("Mute Hi Conga", "闷音高康加鼓", DrumCategory::Percussion, 0),
        63 => ("Open Hi Conga", "开放高康加鼓", DrumCategory::Percussion, 0),
        64 => ("Low Conga", "低康加鼓", DrumCategory::Percussion, 0),
        65 => ("High Timbale", "高定音边鼓", DrumCategory::Percussion, 0),
        66 => ("Low Timbale", "低定音边鼓", DrumCategory::Percussion, 0),
        67 => ("High Agogo", "高阿戈戈铃", DrumCategory::Percussion, 0),
        68 => ("Low Agogo", "低阿戈戈铃", DrumCategory::Percussion, 0),
        69 => ("Cabasa", "卡巴萨沙锤", DrumCategory::Percussion, 0),
        70 => ("Maracas", "沙槌", DrumCategory::Percussion, 0),
        71 => ("Short Whistle", "短哨", DrumCategory::Effect, 2),
        72 => ("Long Whistle", "长哨", DrumCategory::Effect, 2),
        73 => ("Short Guiro", "短瓜刮", DrumCategory::Percussion, 3),
        74 => ("Long Guiro", "长瓜刮", DrumCategory::Percussion, 3),
        75 => ("Claves", "响棒", DrumCategory::Percussion, 0),
        76 => ("Hi Wood Block", "高木鱼", DrumCategory::Percussion, 0),
        77 => ("Low Wood Block", "低木鱼", DrumCategory::Percussion, 0),
        78 => ("Mute Cuica", "闷音奎卡鼓", DrumCategory::Effect, 4),
        79 => ("Open Cuica", "开放奎卡鼓", DrumCategory::Effect, 4),
        80 => ("Mute Triangle", "闷音三角铁", DrumCategory::Percussion, 5),
        81 => ("Open Triangle", "开放三角铁", DrumCategory::Percussion, 5),
        _ => return None,
    };
    Some(GmDrumSpec {
        note,
        name_en,
        name_zh,
        category,
        default_choke_group,
    })
}

pub fn gm_drum_name_zh(note: u8) -> Option<&'static str> {
    gm_drum_spec(note).map(|spec| spec.name_zh)
}

pub fn gm_drum_name_en(note: u8) -> Option<&'static str> {
    gm_drum_spec(note).map(|spec| spec.name_en)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MuteRoutePolicy {
    Drop,
    PassThrough,
    RedirectToChannel(u8),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MuteReason {
    EntryMuted,
    OtherEntrySoloed,
    ZeroVelocity,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DrumMidiEvent {
    pub input_note: u8,
    pub input_channel: u8,
    pub velocity: u8,
    pub tick: u64,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DrumRouteDecision {
    Emit {
        output_note: u8,
        output_channel: u8,
        velocity: u8,
        choke_group: u8,
        tick: u64,
    },
    Muted {
        input_note: u8,
        reason: MuteReason,
    },
    ChannelFiltered {
        input_note: u8,
        input_channel: u8,
        expected_channel: u8,
    },
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ChokeTrigger {
    pub tick: u64,
    pub choke_group: u8,
    pub new_note: u8,
    pub choked_note: u8,
    pub channel: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrumBatchReport {
    pub emitted: Vec<DrumRouteDecision>,
    pub muted_count: usize,
    pub filtered_count: usize,
    pub choke_triggers: Vec<ChokeTrigger>,
    pub used_channels: BTreeSet<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrumMapEntry {
    pub input_note: u8,
    pub output_note: u8,
    pub display_note: u8,
    pub channel: u8,
    pub name: String,
    pub category: DrumCategory,
    pub muted: bool,
    pub solo: bool,
    pub choke_group: u8,
    pub velocity_offset: i8,
    pub velocity_min: u8,
    pub velocity_max: u8,
}

impl DrumMapEntry {
    pub fn from_gm(note: u8) -> Result<Self, DrumMapError> {
        let spec = gm_drum_spec(note).ok_or(DrumMapError::NonGmNote { note })?;
        Ok(Self {
            input_note: spec.note,
            output_note: spec.note,
            display_note: spec.note,
            channel: DEFAULT_DRUM_CHANNEL,
            name: String::from(spec.name_zh),
            category: spec.category,
            muted: false,
            solo: false,
            choke_group: spec.default_choke_group,
            velocity_offset: 0,
            velocity_min: 1,
            velocity_max: VELOCITY_MAX,
        })
    }

    pub fn validate(&self) -> Result<(), DrumMapError> {
        validate_midi_note_input(self.input_note)?;
        validate_midi_note_output(self.output_note)?;
        validate_midi_note_display(self.display_note)?;
        validate_midi_channel(self.channel)?;
        validate_choke_group(self.choke_group)?;
        validate_velocity(self.velocity_min)?;
        validate_velocity(self.velocity_max)?;
        if self.velocity_min > self.velocity_max {
            return Err(DrumMapError::InvalidVelocityRange {
                min: self.velocity_min,
                max: self.velocity_max,
            });
        }
        validate_entry_name(self.input_note, &self.name)?;
        Ok(())
    }

    pub fn apply_velocity(&self, velocity: u8) -> Result<u8, DrumMapError> {
        validate_velocity(velocity)?;
        if velocity == 0 {
            return Ok(0);
        }
        let shifted = i16::from(velocity) + i16::from(self.velocity_offset);
        let low = i16::from(self.velocity_min);
        let high = i16::from(self.velocity_max);
        Ok(shifted.clamp(low, high) as u8)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrumMap {
    entries: BTreeMap<u8, DrumMapEntry>,
    default_channel: u8,
    strict_channel_lock: bool,
    mute_policy: MuteRoutePolicy,
}

impl DrumMap {
    pub fn new(default_channel: u8) -> Result<Self, DrumMapError> {
        validate_midi_channel(default_channel)?;
        Ok(Self {
            entries: BTreeMap::new(),
            default_channel,
            strict_channel_lock: false,
            mute_policy: MuteRoutePolicy::Drop,
        })
    }

    pub fn standard_gm() -> Result<Self, DrumMapError> {
        let mut map = Self::new(DEFAULT_DRUM_CHANNEL)?;
        for note in GM_PERCUSSION_NOTE_MIN..=GM_PERCUSSION_NOTE_MAX {
            let entry = DrumMapEntry::from_gm(note)?;
            map.insert(entry)?;
        }
        Ok(map)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn default_channel(&self) -> u8 {
        self.default_channel
    }

    pub fn strict_channel_lock(&self) -> bool {
        self.strict_channel_lock
    }

    pub fn mute_policy(&self) -> MuteRoutePolicy {
        self.mute_policy
    }

    pub fn set_strict_channel_lock(&mut self, locked: bool) {
        self.strict_channel_lock = locked;
    }

    pub fn set_mute_policy(&mut self, policy: MuteRoutePolicy) -> Result<(), DrumMapError> {
        if let MuteRoutePolicy::RedirectToChannel(channel) = policy {
            validate_midi_channel(channel)?;
        }
        self.mute_policy = policy;
        Ok(())
    }

    pub fn insert(&mut self, entry: DrumMapEntry) -> Result<(), DrumMapError> {
        entry.validate()?;
        if self.entries.contains_key(&entry.input_note) {
            return Err(DrumMapError::DuplicateInputNote {
                input_note: entry.input_note,
            });
        }
        if self.entries.len() >= MAX_DRUM_MAP_ENTRIES {
            return Err(DrumMapError::MapCapacityExceeded {
                count: self.entries.len().saturating_add(1),
                max: MAX_DRUM_MAP_ENTRIES,
            });
        }
        self.entries.insert(entry.input_note, entry);
        Ok(())
    }

    pub fn upsert(&mut self, entry: DrumMapEntry) -> Result<Option<DrumMapEntry>, DrumMapError> {
        entry.validate()?;
        if !self.entries.contains_key(&entry.input_note)
            && self.entries.len() >= MAX_DRUM_MAP_ENTRIES
        {
            return Err(DrumMapError::MapCapacityExceeded {
                count: self.entries.len().saturating_add(1),
                max: MAX_DRUM_MAP_ENTRIES,
            });
        }
        Ok(self.entries.insert(entry.input_note, entry))
    }

    pub fn remove(&mut self, input_note: u8) -> Option<DrumMapEntry> {
        self.entries.remove(&input_note)
    }

    pub fn get(&self, input_note: u8) -> Option<&DrumMapEntry> {
        self.entries.get(&input_note)
    }

    pub fn set_mute(&mut self, input_note: u8, muted: bool) -> Result<(), DrumMapError> {
        let entry = self
            .entries
            .get_mut(&input_note)
            .ok_or(DrumMapError::UnmappedInputNote { input_note })?;
        entry.muted = muted;
        Ok(())
    }

    pub fn set_solo(&mut self, input_note: u8, solo: bool) -> Result<(), DrumMapError> {
        let entry = self
            .entries
            .get_mut(&input_note)
            .ok_or(DrumMapError::UnmappedInputNote { input_note })?;
        entry.solo = solo;
        Ok(())
    }

    pub fn has_any_solo(&self) -> bool {
        self.entries.values().any(|entry| entry.solo)
    }

    pub fn set_channel(&mut self, input_note: u8, channel: u8) -> Result<(), DrumMapError> {
        validate_midi_channel(channel)?;
        let entry = self
            .entries
            .get_mut(&input_note)
            .ok_or(DrumMapError::UnmappedInputNote { input_note })?;
        entry.channel = channel;
        Ok(())
    }

    pub fn set_output_note(&mut self, input_note: u8, output_note: u8) -> Result<(), DrumMapError> {
        validate_midi_note_output(output_note)?;
        let entry = self
            .entries
            .get_mut(&input_note)
            .ok_or(DrumMapError::UnmappedInputNote { input_note })?;
        entry.output_note = output_note;
        Ok(())
    }

    pub fn set_display_note(
        &mut self,
        input_note: u8,
        display_note: u8,
    ) -> Result<(), DrumMapError> {
        validate_midi_note_display(display_note)?;
        let entry = self
            .entries
            .get_mut(&input_note)
            .ok_or(DrumMapError::UnmappedInputNote { input_note })?;
        entry.display_note = display_note;
        Ok(())
    }

    pub fn validate_all(&self) -> Result<(), DrumMapError> {
        validate_midi_channel(self.default_channel)?;
        if let MuteRoutePolicy::RedirectToChannel(channel) = self.mute_policy {
            validate_midi_channel(channel)?;
        }
        if self.entries.len() > MAX_DRUM_MAP_ENTRIES {
            return Err(DrumMapError::MapCapacityExceeded {
                count: self.entries.len(),
                max: MAX_DRUM_MAP_ENTRIES,
            });
        }
        for entry in self.entries.values() {
            entry.validate()?;
        }
        Ok(())
    }

    pub fn reverse_lookup_inputs(&self, output_note: u8) -> Vec<u8> {
        self.entries
            .values()
            .filter(|entry| entry.output_note == output_note)
            .map(|entry| entry.input_note)
            .collect()
    }

    pub fn output_note_collisions(&self) -> BTreeMap<u8, Vec<u8>> {
        let mut grouped: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
        for entry in self.entries.values() {
            grouped
                .entry(entry.output_note)
                .or_default()
                .push(entry.input_note);
        }
        grouped
            .into_iter()
            .filter(|(_, inputs)| inputs.len() > 1)
            .collect()
    }

    pub fn active_channels(&self) -> BTreeSet<u8> {
        let any_solo = self.has_any_solo();
        self.entries
            .values()
            .filter(|entry| {
                if any_solo {
                    entry.solo && !entry.muted
                } else {
                    !entry.muted
                }
            })
            .map(|entry| entry.channel)
            .collect()
    }

    pub fn choke_group_members(&self, group: u8) -> Vec<u8> {
        if group == 0 {
            return Vec::new();
        }
        self.entries
            .values()
            .filter(|entry| entry.choke_group == group)
            .map(|entry| entry.input_note)
            .collect()
    }

    pub fn remap_input_note_table(&self) -> BTreeMap<u8, u8> {
        self.entries
            .iter()
            .map(|(&input_note, entry)| (input_note, entry.output_note))
            .collect()
    }

    pub fn unmapped_gm_notes(&self) -> BTreeSet<u8> {
        let mut missing = BTreeSet::new();
        for note in GM_PERCUSSION_NOTE_MIN..=GM_PERCUSSION_NOTE_MAX {
            if !self.entries.contains_key(&note) {
                missing.insert(note);
            }
        }
        missing
    }

    pub fn transpose_output_all(&mut self, semitones: i16) -> Result<(), DrumMapError> {
        if !(-MAX_TRANSPOSE_SEMITONES..=MAX_TRANSPOSE_SEMITONES).contains(&semitones) {
            return Err(DrumMapError::InvalidTransposeSemitones { semitones });
        }
        let mut updated = BTreeMap::new();
        for (&input_note, entry) in &self.entries {
            let shifted = i16::from(entry.output_note) + semitones;
            if !(0..=i16::from(MIDI_NOTE_MAX)).contains(&shifted) {
                return Err(DrumMapError::OutputNoteOverflow {
                    input_note,
                    base_output: entry.output_note,
                    transpose: semitones,
                });
            }
            updated.insert(input_note, shifted as u8);
        }
        for (&input_note, &new_output) in &updated {
            if let Some(entry) = self.entries.get_mut(&input_note) {
                entry.output_note = new_output;
            }
        }
        Ok(())
    }

    pub fn route_event(&self, event: DrumMidiEvent) -> Result<DrumRouteDecision, DrumMapError> {
        validate_midi_note_input(event.input_note)?;
        validate_midi_channel(event.input_channel)?;
        validate_velocity(event.velocity)?;

        if self.strict_channel_lock && event.input_channel != self.default_channel {
            return Ok(DrumRouteDecision::ChannelFiltered {
                input_note: event.input_note,
                input_channel: event.input_channel,
                expected_channel: self.default_channel,
            });
        }

        let entry = self
            .entries
            .get(&event.input_note)
            .ok_or(DrumMapError::UnmappedInputNote {
                input_note: event.input_note,
            })?;

        if event.velocity == 0 {
            return Ok(DrumRouteDecision::Muted {
                input_note: event.input_note,
                reason: MuteReason::ZeroVelocity,
            });
        }

        let mute_reason = if entry.muted {
            Some(MuteReason::EntryMuted)
        } else if self.has_any_solo() && !entry.solo {
            Some(MuteReason::OtherEntrySoloed)
        } else {
            None
        };

        if let Some(reason) = mute_reason {
            return match self.mute_policy {
                MuteRoutePolicy::Drop => Ok(DrumRouteDecision::Muted {
                    input_note: event.input_note,
                    reason,
                }),
                MuteRoutePolicy::PassThrough => Ok(DrumRouteDecision::Emit {
                    output_note: entry.output_note,
                    output_channel: entry.channel,
                    velocity: entry.apply_velocity(event.velocity)?,
                    choke_group: entry.choke_group,
                    tick: event.tick,
                }),
                MuteRoutePolicy::RedirectToChannel(channel) => {
                    validate_midi_channel(channel)?;
                    Ok(DrumRouteDecision::Emit {
                        output_note: entry.output_note,
                        output_channel: channel,
                        velocity: entry.apply_velocity(event.velocity)?,
                        choke_group: entry.choke_group,
                        tick: event.tick,
                    })
                }
            };
        }

        let out_velocity = entry.apply_velocity(event.velocity)?;
        Ok(DrumRouteDecision::Emit {
            output_note: entry.output_note,
            output_channel: entry.channel,
            velocity: out_velocity,
            choke_group: entry.choke_group,
            tick: event.tick,
        })
    }

    pub fn route_batch(&self, events: &[DrumMidiEvent]) -> Result<DrumBatchReport, DrumMapError> {
        let mut emitted = Vec::new();
        let mut muted_count = 0usize;
        let mut filtered_count = 0usize;
        let mut choke_triggers = Vec::new();
        let mut used_channels = BTreeSet::new();
        let mut active_by_choke: BTreeMap<(u8, u8), u8> = BTreeMap::new();

        for &event in events {
            let decision = self.route_event(event)?;
            match decision {
                DrumRouteDecision::Emit {
                    output_note,
                    output_channel,
                    choke_group,
                    tick,
                    ..
                } => {
                    used_channels.insert(output_channel);
                    if choke_group > 0 {
                        let key = (output_channel, choke_group);
                        if let Some(&prev_note) = active_by_choke.get(&key)
                            && prev_note != output_note
                        {
                            choke_triggers.push(ChokeTrigger {
                                tick,
                                choke_group,
                                new_note: output_note,
                                choked_note: prev_note,
                                channel: output_channel,
                            });
                        }
                        active_by_choke.insert(key, output_note);
                    }
                    emitted.push(decision);
                }
                DrumRouteDecision::Muted { .. } => {
                    muted_count = muted_count.saturating_add(1);
                }
                DrumRouteDecision::ChannelFiltered { .. } => {
                    filtered_count = filtered_count.saturating_add(1);
                }
            }
        }

        Ok(DrumBatchReport {
            emitted,
            muted_count,
            filtered_count,
            choke_triggers,
            used_channels,
        })
    }
}

fn validate_midi_note_input(note: u8) -> Result<(), DrumMapError> {
    if note > MIDI_NOTE_MAX {
        return Err(DrumMapError::InvalidInputNote { note });
    }
    Ok(())
}

fn validate_midi_note_output(note: u8) -> Result<(), DrumMapError> {
    if note > MIDI_NOTE_MAX {
        return Err(DrumMapError::InvalidOutputNote { note });
    }
    Ok(())
}

fn validate_midi_note_display(note: u8) -> Result<(), DrumMapError> {
    if note > MIDI_NOTE_MAX {
        return Err(DrumMapError::InvalidDisplayNote { note });
    }
    Ok(())
}

fn validate_midi_channel(channel: u8) -> Result<(), DrumMapError> {
    if !(MIDI_CHANNEL_MIN..=MIDI_CHANNEL_MAX).contains(&channel) {
        return Err(DrumMapError::InvalidChannel { channel });
    }
    Ok(())
}

fn validate_velocity(velocity: u8) -> Result<(), DrumMapError> {
    if velocity > VELOCITY_MAX {
        return Err(DrumMapError::InvalidVelocity { velocity });
    }
    Ok(())
}

fn validate_choke_group(group: u8) -> Result<(), DrumMapError> {
    if group > MAX_CHOKE_GROUP {
        return Err(DrumMapError::InvalidChokeGroup { group });
    }
    Ok(())
}

fn validate_entry_name(input_note: u8, name: &str) -> Result<(), DrumMapError> {
    if name.trim().is_empty() {
        return Err(DrumMapError::EmptyEntryName { input_note });
    }
    if name.len() > MAX_NAME_BYTES {
        return Err(DrumMapError::EntryNameTooLong {
            input_note,
            len: name.len(),
            max: MAX_NAME_BYTES,
        });
    }
    if name.chars().any(char::is_control) {
        return Err(DrumMapError::EntryNameControlChar { input_note });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
