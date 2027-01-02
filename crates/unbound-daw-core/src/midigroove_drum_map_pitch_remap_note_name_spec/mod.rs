use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_MIDI_VALUE: u8 = 127;
const MIN_MIDI_CHANNEL: u8 = 1;
const MAX_MIDI_CHANNEL: u8 = 16;
const MAX_DRUM_NAME_LEN: usize = 64;
const MAX_SHORT_NAME_LEN: usize = 16;
const MAX_MAP_ENTRIES: usize = 128;
const MAX_CHOKE_GROUP: u8 = 16;
const DEFAULT_VELOCITY_SCALE_BPS: u16 = 10_000;
const MIN_VELOCITY_SCALE_BPS: u16 = 1;
const MAX_VELOCITY_SCALE_BPS: u16 = 40_000;

const SHARP_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

const FLAT_NAMES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrumMapError {
    InvalidInputPitch(u8),
    InvalidOutputPitch(u8),
    InvalidChannel(u8),
    InvalidVelocity(u8),
    InvalidVelocityScaleBps(u16),
    InvalidChokeGroup(u8),
    EmptyMapName,
    EmptyDrumName,
    NameTooLong {
        len: usize,
        max: usize,
    },
    DuplicateInputPitch(u8),
    MissingMapping(u8),
    InvalidNoteName(String),
    InvalidEntryLimit {
        count: usize,
        max: usize,
    },
    OutputCollision {
        output_pitch: u8,
        first: u8,
        second: u8,
    },
}

impl fmt::Display for DrumMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInputPitch(p) => write!(f, "无效的输入音高：{p}（有效范围为 0..=127）"),
            Self::InvalidOutputPitch(p) => write!(f, "无效的输出音高：{p}（有效范围为 0..=127）"),
            Self::InvalidChannel(c) => write!(f, "无效的通道编号：{c}（有效范围为 1..=16）"),
            Self::InvalidVelocity(v) => write!(f, "无效的力度值：{v}（有效范围为 0..=127）"),
            Self::InvalidVelocityScaleBps(bps) => {
                write!(f, "无效的力度缩放基点：{bps}（有效范围为 1..=40000）")
            }
            Self::InvalidChokeGroup(g) => write!(f, "无效的制音组编号：{g}（有效范围为 1..=16）"),
            Self::EmptyMapName => write!(f, "鼓组映射表名称不能为空"),
            Self::EmptyDrumName => write!(f, "鼓件名称不能为空"),
            Self::NameTooLong { len, max } => {
                write!(f, "名称长度超出限制：当前 {len} 字符，最大允许 {max} 字符")
            }
            Self::DuplicateInputPitch(p) => write!(f, "存在重复的输入音高映射：{p}"),
            Self::MissingMapping(p) => write!(f, "未找到输入音高 {p} 对应的鼓件映射"),
            Self::InvalidNoteName(name) => write!(f, "无法解析音高名称：{name}"),
            Self::InvalidEntryLimit { count, max } => {
                write!(
                    f,
                    "映射表条目数超出上限：当前 {count} 条，最大允许 {max} 条"
                )
            }
            Self::OutputCollision {
                output_pitch,
                first,
                second,
            } => write!(
                f,
                "输出音高 {output_pitch} 存在冲突：输入音高 {first} 与 {second} 映射到同一输出"
            ),
        }
    }
}

impl std::error::Error for DrumMapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteNameStyle {
    Sharp,
    Flat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OctaveConvention {
    MiddleC3,
    MiddleC4,
}

impl OctaveConvention {
    fn base_offset(self) -> i32 {
        match self {
            Self::MiddleC3 => 2,
            Self::MiddleC4 => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrumCategory {
    Kick,
    Snare,
    HiHat,
    Tom,
    Cymbal,
    Percussion,
    Effect,
    Other,
}

impl DrumCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Kick => "底鼓",
            Self::Snare => "军鼓",
            Self::HiHat => "踩镲",
            Self::Tom => "通鼓",
            Self::Cymbal => "吊镲",
            Self::Percussion => "打击乐",
            Self::Effect => "音效",
            Self::Other => "其他",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelOverride {
    Preserve,
    MapDefault,
    Fixed(u8),
}

impl ChannelOverride {
    pub fn validate(self) -> Result<Self, DrumMapError> {
        match self {
            Self::Fixed(ch) => {
                validate_channel(ch)?;
                Ok(Self::Fixed(ch))
            }
            Self::Preserve => Ok(Self::Preserve),
            Self::MapDefault => Ok(Self::MapDefault),
        }
    }

    pub fn resolve(
        self,
        incoming_channel: u8,
        map_default: Option<u8>,
    ) -> Result<u8, DrumMapError> {
        validate_channel(incoming_channel)?;
        match self {
            Self::Preserve => Ok(incoming_channel),
            Self::MapDefault => match map_default {
                Some(ch) => {
                    validate_channel(ch)?;
                    Ok(ch)
                }
                None => Ok(incoming_channel),
            },
            Self::Fixed(ch) => {
                validate_channel(ch)?;
                Ok(ch)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnmappedPolicy {
    PassThrough,
    Drop,
    FallbackPitch {
        pitch: u8,
        channel_override: ChannelOverride,
    },
}

impl UnmappedPolicy {
    pub fn validate(self) -> Result<Self, DrumMapError> {
        match self {
            Self::PassThrough | Self::Drop => Ok(self),
            Self::FallbackPitch {
                pitch,
                channel_override,
            } => {
                validate_output_pitch(pitch)?;
                channel_override.validate()?;
                Ok(Self::FallbackPitch {
                    pitch,
                    channel_override,
                })
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumNoteEvent {
    pub pitch: u8,
    pub channel: u8,
    pub velocity: u8,
}

impl DrumNoteEvent {
    pub fn new(pitch: u8, channel: u8, velocity: u8) -> Result<Self, DrumMapError> {
        validate_input_pitch(pitch)?;
        validate_channel(channel)?;
        validate_velocity(velocity)?;
        Ok(Self {
            pitch,
            channel,
            velocity,
        })
    }

    pub fn validate(self) -> Result<Self, DrumMapError> {
        Self::new(self.pitch, self.channel, self.velocity)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumMapEntry {
    pub input_pitch: u8,
    pub output_pitch: u8,
    pub channel_override: ChannelOverride,
    pub drum_name: String,
    pub short_name: String,
    pub category: DrumCategory,
    pub choke_group: Option<u8>,
    pub velocity_scale_bps: u16,
    pub velocity_offset: i8,
    pub muted: bool,
    pub solo: bool,
    pub articulation: Option<String>,
}

impl DrumMapEntry {
    pub fn new(
        input_pitch: u8,
        output_pitch: u8,
        drum_name: &str,
        short_name: &str,
        category: DrumCategory,
    ) -> Result<Self, DrumMapError> {
        validate_input_pitch(input_pitch)?;
        validate_output_pitch(output_pitch)?;
        let normalized_name = validate_name(drum_name, MAX_DRUM_NAME_LEN)?;
        let normalized_short = validate_name(short_name, MAX_SHORT_NAME_LEN)?;
        Ok(Self {
            input_pitch,
            output_pitch,
            channel_override: ChannelOverride::Preserve,
            drum_name: normalized_name,
            short_name: normalized_short,
            category,
            choke_group: None,
            velocity_scale_bps: DEFAULT_VELOCITY_SCALE_BPS,
            velocity_offset: 0,
            muted: false,
            solo: false,
            articulation: None,
        })
    }

    pub fn with_channel_override(
        mut self,
        channel_override: ChannelOverride,
    ) -> Result<Self, DrumMapError> {
        self.channel_override = channel_override.validate()?;
        Ok(self)
    }

    pub fn with_choke_group(mut self, group: Option<u8>) -> Result<Self, DrumMapError> {
        if let Some(g) = group {
            validate_choke_group(g)?;
        }
        self.choke_group = group;
        Ok(self)
    }

    pub fn with_velocity_transform(
        mut self,
        scale_bps: u16,
        offset: i8,
    ) -> Result<Self, DrumMapError> {
        validate_velocity_scale(scale_bps)?;
        self.velocity_scale_bps = scale_bps;
        self.velocity_offset = offset;
        Ok(self)
    }

    pub fn with_mute(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    pub fn with_solo(mut self, solo: bool) -> Self {
        self.solo = solo;
        self
    }

    pub fn with_articulation(mut self, articulation: Option<&str>) -> Result<Self, DrumMapError> {
        self.articulation = match articulation {
            Some(text) => Some(validate_name(text, MAX_DRUM_NAME_LEN)?),
            None => None,
        };
        Ok(self)
    }

    pub fn validate(&self) -> Result<(), DrumMapError> {
        validate_input_pitch(self.input_pitch)?;
        validate_output_pitch(self.output_pitch)?;
        self.channel_override.validate()?;
        validate_name(&self.drum_name, MAX_DRUM_NAME_LEN)?;
        validate_name(&self.short_name, MAX_SHORT_NAME_LEN)?;
        if let Some(g) = self.choke_group {
            validate_choke_group(g)?;
        }
        validate_velocity_scale(self.velocity_scale_bps)?;
        if let Some(art) = &self.articulation {
            validate_name(art, MAX_DRUM_NAME_LEN)?;
        }
        Ok(())
    }

    pub fn transform_velocity(&self, incoming: u8) -> Result<u8, DrumMapError> {
        validate_velocity(incoming)?;
        if incoming == 0 {
            return Ok(0);
        }
        let scaled = (i64::from(incoming) * i64::from(self.velocity_scale_bps) + 5_000) / 10_000;
        let shifted = scaled + i64::from(self.velocity_offset);
        let clamped = shifted.clamp(1, i64::from(MAX_MIDI_VALUE));
        Ok(clamped as u8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropReason {
    Muted,
    NotSoloed,
    Unmapped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemapOutcome {
    Mapped {
        event: DrumNoteEvent,
        drum_name: String,
        choke_group: Option<u8>,
        category: DrumCategory,
    },
    PassedThrough {
        event: DrumNoteEvent,
    },
    Dropped {
        input_pitch: u8,
        reason: DropReason,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumMapSummary {
    pub name: String,
    pub total_entries: usize,
    pub muted_count: usize,
    pub solo_count: usize,
    pub collision_count: usize,
    pub cycle_count: usize,
    pub category_counts: BTreeMap<DrumCategory, usize>,
    pub fixed_channels: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumMap {
    pub name: String,
    pub default_channel: Option<u8>,
    pub octave_convention: OctaveConvention,
    pub unmapped_policy: UnmappedPolicy,
    entries: BTreeMap<u8, DrumMapEntry>,
}

impl DrumMap {
    pub fn new(
        name: &str,
        default_channel: Option<u8>,
        octave_convention: OctaveConvention,
        unmapped_policy: UnmappedPolicy,
    ) -> Result<Self, DrumMapError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(DrumMapError::EmptyMapName);
        }
        let char_len = trimmed.chars().count();
        if char_len > MAX_DRUM_NAME_LEN {
            return Err(DrumMapError::NameTooLong {
                len: char_len,
                max: MAX_DRUM_NAME_LEN,
            });
        }
        if let Some(ch) = default_channel {
            validate_channel(ch)?;
        }
        unmapped_policy.validate()?;
        Ok(Self {
            name: trimmed.to_owned(),
            default_channel,
            octave_convention,
            unmapped_policy,
            entries: BTreeMap::new(),
        })
    }

    pub fn insert_entry(
        &mut self,
        entry: DrumMapEntry,
    ) -> Result<Option<DrumMapEntry>, DrumMapError> {
        entry.validate()?;
        let is_new = !self.entries.contains_key(&entry.input_pitch);
        if is_new && self.entries.len() >= MAX_MAP_ENTRIES {
            return Err(DrumMapError::InvalidEntryLimit {
                count: self.entries.len() + 1,
                max: MAX_MAP_ENTRIES,
            });
        }
        Ok(self.entries.insert(entry.input_pitch, entry))
    }

    pub fn insert_unique(&mut self, entry: DrumMapEntry) -> Result<(), DrumMapError> {
        entry.validate()?;
        if self.entries.contains_key(&entry.input_pitch) {
            return Err(DrumMapError::DuplicateInputPitch(entry.input_pitch));
        }
        if self.entries.len() >= MAX_MAP_ENTRIES {
            return Err(DrumMapError::InvalidEntryLimit {
                count: self.entries.len() + 1,
                max: MAX_MAP_ENTRIES,
            });
        }
        self.entries.insert(entry.input_pitch, entry);
        Ok(())
    }

    pub fn remove_entry(&mut self, input_pitch: u8) -> Option<DrumMapEntry> {
        self.entries.remove(&input_pitch)
    }

    pub fn get_entry(&self, input_pitch: u8) -> Option<&DrumMapEntry> {
        self.entries.get(&input_pitch)
    }

    pub fn entries(&self) -> &BTreeMap<u8, DrumMapEntry> {
        &self.entries
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn resolve_name(
        &self,
        input_pitch: u8,
        fallback_style: NoteNameStyle,
    ) -> Result<String, DrumMapError> {
        validate_input_pitch(input_pitch)?;
        if let Some(entry) = self.entries.get(&input_pitch) {
            return Ok(entry.drum_name.clone());
        }
        format_note_name(input_pitch, fallback_style, self.octave_convention)
    }

    pub fn find_by_name(&self, query: &str) -> Vec<&DrumMapEntry> {
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        self.entries
            .values()
            .filter(|e| {
                e.drum_name.to_lowercase().contains(&needle)
                    || e.short_name.to_lowercase().contains(&needle)
            })
            .collect()
    }

    pub fn find_by_category(&self, category: DrumCategory) -> Vec<&DrumMapEntry> {
        self.entries
            .values()
            .filter(|e| e.category == category)
            .collect()
    }

    pub fn find_choke_group(&self, group: u8) -> Result<Vec<&DrumMapEntry>, DrumMapError> {
        validate_choke_group(group)?;
        Ok(self
            .entries
            .values()
            .filter(|e| e.choke_group == Some(group))
            .collect())
    }

    pub fn output_collisions(&self) -> BTreeMap<u8, Vec<u8>> {
        let mut reverse: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
        for (input, entry) in &self.entries {
            reverse.entry(entry.output_pitch).or_default().push(*input);
        }
        reverse.retain(|_, inputs| inputs.len() > 1);
        reverse
    }

    pub fn detect_remap_cycles(&self) -> Vec<Vec<u8>> {
        let mut visited: BTreeSet<u8> = BTreeSet::new();
        let mut cycles: Vec<Vec<u8>> = Vec::new();
        for &start in self.entries.keys() {
            if visited.contains(&start) {
                continue;
            }
            let mut path: Vec<u8> = Vec::new();
            let mut path_index: BTreeMap<u8, usize> = BTreeMap::new();
            let mut current = start;
            loop {
                if let Some(&idx) = path_index.get(&current) {
                    if path.len() - idx > 1 {
                        cycles.push(path[idx..].to_vec());
                    }
                    break;
                }
                if visited.contains(&current) {
                    break;
                }
                path_index.insert(current, path.len());
                path.push(current);
                if let Some(entry) = self.entries.get(&current) {
                    if entry.output_pitch == current {
                        break;
                    }
                    current = entry.output_pitch;
                } else {
                    break;
                }
            }
            for node in path {
                visited.insert(node);
            }
        }
        cycles
    }

    pub fn has_any_solo(&self) -> bool {
        self.entries.values().any(|e| e.solo)
    }

    pub fn is_entry_audible(&self, entry: &DrumMapEntry) -> bool {
        if entry.muted {
            return false;
        }
        if self.has_any_solo() {
            entry.solo
        } else {
            true
        }
    }

    pub fn remap_note(&self, event: DrumNoteEvent) -> Result<RemapOutcome, DrumMapError> {
        let valid = event.validate()?;
        if let Some(entry) = self.entries.get(&valid.pitch) {
            if entry.muted {
                return Ok(RemapOutcome::Dropped {
                    input_pitch: valid.pitch,
                    reason: DropReason::Muted,
                });
            }
            if self.has_any_solo() && !entry.solo {
                return Ok(RemapOutcome::Dropped {
                    input_pitch: valid.pitch,
                    reason: DropReason::NotSoloed,
                });
            }
            let out_channel = entry
                .channel_override
                .resolve(valid.channel, self.default_channel)?;
            let out_velocity = entry.transform_velocity(valid.velocity)?;
            let out_event = DrumNoteEvent::new(entry.output_pitch, out_channel, out_velocity)?;
            return Ok(RemapOutcome::Mapped {
                event: out_event,
                drum_name: entry.drum_name.clone(),
                choke_group: entry.choke_group,
                category: entry.category,
            });
        }
        match self.unmapped_policy {
            UnmappedPolicy::PassThrough => Ok(RemapOutcome::PassedThrough { event: valid }),
            UnmappedPolicy::Drop => Ok(RemapOutcome::Dropped {
                input_pitch: valid.pitch,
                reason: DropReason::Unmapped,
            }),
            UnmappedPolicy::FallbackPitch {
                pitch,
                channel_override,
            } => {
                let out_channel = channel_override.resolve(valid.channel, self.default_channel)?;
                let out_event = DrumNoteEvent::new(pitch, out_channel, valid.velocity)?;
                Ok(RemapOutcome::Mapped {
                    event: out_event,
                    drum_name: format_note_name(
                        pitch,
                        NoteNameStyle::Sharp,
                        self.octave_convention,
                    )?,
                    choke_group: None,
                    category: DrumCategory::Other,
                })
            }
        }
    }

    pub fn remap_batch(
        &self,
        events: &[DrumNoteEvent],
    ) -> Result<Vec<DrumNoteEvent>, DrumMapError> {
        let mut out = Vec::new();
        for &event in events {
            match self.remap_note(event)? {
                RemapOutcome::Mapped { event, .. } | RemapOutcome::PassedThrough { event } => {
                    out.push(event);
                }
                RemapOutcome::Dropped { .. } => {}
            }
        }
        Ok(out)
    }

    pub fn invert(&self) -> Result<Self, DrumMapError> {
        let mut inv = Self::new(
            &format!("{} (反向)", self.name),
            self.default_channel,
            self.octave_convention,
            self.unmapped_policy,
        )?;
        for entry in self.entries.values() {
            if let Some(existing) = inv.entries.get(&entry.output_pitch) {
                return Err(DrumMapError::OutputCollision {
                    output_pitch: entry.output_pitch,
                    first: existing.output_pitch,
                    second: entry.input_pitch,
                });
            }
            let inverted_entry = DrumMapEntry {
                input_pitch: entry.output_pitch,
                output_pitch: entry.input_pitch,
                channel_override: entry.channel_override,
                drum_name: entry.drum_name.clone(),
                short_name: entry.short_name.clone(),
                category: entry.category,
                choke_group: entry.choke_group,
                velocity_scale_bps: DEFAULT_VELOCITY_SCALE_BPS,
                velocity_offset: 0,
                muted: entry.muted,
                solo: entry.solo,
                articulation: entry.articulation.clone(),
            };
            inv.insert_unique(inverted_entry)?;
        }
        Ok(inv)
    }

    pub fn compose(&self, next: &Self) -> Result<Self, DrumMapError> {
        let mut composed = Self::new(
            &format!("{} -> {}", self.name, next.name),
            next.default_channel.or(self.default_channel),
            self.octave_convention,
            next.unmapped_policy,
        )?;
        for entry in self.entries.values() {
            if let Some(second) = next.entries.get(&entry.output_pitch) {
                let merged_channel = match second.channel_override {
                    ChannelOverride::Preserve => entry.channel_override,
                    ChannelOverride::MapDefault => match next.default_channel {
                        Some(ch) => ChannelOverride::Fixed(ch),
                        None => entry.channel_override,
                    },
                    ChannelOverride::Fixed(ch) => ChannelOverride::Fixed(ch),
                };
                let scale_raw = (u32::from(entry.velocity_scale_bps)
                    * u32::from(second.velocity_scale_bps)
                    + 5_000)
                    / 10_000;
                let merged_scale = scale_raw.clamp(
                    u32::from(MIN_VELOCITY_SCALE_BPS),
                    u32::from(MAX_VELOCITY_SCALE_BPS),
                ) as u16;
                let merged_offset = (i16::from(entry.velocity_offset)
                    + i16::from(second.velocity_offset))
                .clamp(-127, 127) as i8;
                let merged = DrumMapEntry {
                    input_pitch: entry.input_pitch,
                    output_pitch: second.output_pitch,
                    channel_override: merged_channel,
                    drum_name: second.drum_name.clone(),
                    short_name: second.short_name.clone(),
                    category: second.category,
                    choke_group: second.choke_group.or(entry.choke_group),
                    velocity_scale_bps: merged_scale,
                    velocity_offset: merged_offset,
                    muted: entry.muted || second.muted,
                    solo: entry.solo || second.solo,
                    articulation: second
                        .articulation
                        .clone()
                        .or_else(|| entry.articulation.clone()),
                };
                composed.insert_unique(merged)?;
            } else {
                composed.insert_unique(entry.clone())?;
            }
        }
        Ok(composed)
    }

    pub fn summary(&self) -> DrumMapSummary {
        let mut muted_count = 0usize;
        let mut solo_count = 0usize;
        let mut category_counts: BTreeMap<DrumCategory, usize> = BTreeMap::new();
        let mut fixed_channels: BTreeSet<u8> = BTreeSet::new();
        for entry in self.entries.values() {
            if entry.muted {
                muted_count += 1;
            }
            if entry.solo {
                solo_count += 1;
            }
            *category_counts.entry(entry.category).or_insert(0) += 1;
            if let ChannelOverride::Fixed(ch) = entry.channel_override {
                fixed_channels.insert(ch);
            }
        }
        DrumMapSummary {
            name: self.name.clone(),
            total_entries: self.entries.len(),
            muted_count,
            solo_count,
            collision_count: self.output_collisions().len(),
            cycle_count: self.detect_remap_cycles().len(),
            category_counts,
            fixed_channels,
        }
    }

    pub fn gm_standard() -> Result<Self, DrumMapError> {
        let mut map = Self::new(
            "GM 标准鼓组",
            Some(10),
            OctaveConvention::MiddleC3,
            UnmappedPolicy::PassThrough,
        )?;
        let specs: &[(u8, &str, &str, DrumCategory, Option<u8>)] = &[
            (35, "原声底鼓", "BD1", DrumCategory::Kick, None),
            (36, "低音底鼓", "BD2", DrumCategory::Kick, None),
            (37, "鼓边敲击", "RS", DrumCategory::Snare, None),
            (38, "原声军鼓", "SD1", DrumCategory::Snare, None),
            (39, "拍手", "CP", DrumCategory::Percussion, None),
            (40, "电声军鼓", "SD2", DrumCategory::Snare, None),
            (41, "低频落地通鼓", "LT2", DrumCategory::Tom, None),
            (42, "闭合踩镲", "CHH", DrumCategory::HiHat, Some(1)),
            (43, "高频落地通鼓", "LT1", DrumCategory::Tom, None),
            (44, "踏板踩镲", "PHH", DrumCategory::HiHat, Some(1)),
            (45, "低音通鼓", "MT2", DrumCategory::Tom, None),
            (46, "开放踩镲", "OHH", DrumCategory::HiHat, Some(1)),
            (47, "中低通鼓", "MT1", DrumCategory::Tom, None),
            (48, "中高通鼓", "HT2", DrumCategory::Tom, None),
            (49, "吊镲 1", "CR1", DrumCategory::Cymbal, None),
            (50, "高音通鼓", "HT1", DrumCategory::Tom, None),
            (51, "叮叮镲 1", "RD1", DrumCategory::Cymbal, None),
            (52, "中国镲", "CH", DrumCategory::Cymbal, None),
            (53, "叮叮镲碗", "RDB", DrumCategory::Cymbal, None),
            (54, "铃鼓", "TB", DrumCategory::Percussion, None),
            (55, "水镲", "SP", DrumCategory::Cymbal, None),
            (56, "牛铃", "CB", DrumCategory::Percussion, None),
            (57, "吊镲 2", "CR2", DrumCategory::Cymbal, None),
            (59, "叮叮镲 2", "RD2", DrumCategory::Cymbal, None),
        ];
        for &(pitch, name, short, category, choke) in specs {
            let entry = DrumMapEntry::new(pitch, pitch, name, short, category)?
                .with_channel_override(ChannelOverride::MapDefault)?
                .with_choke_group(choke)?;
            map.insert_unique(entry)?;
        }
        Ok(map)
    }
}

pub fn format_note_name(
    pitch: u8,
    style: NoteNameStyle,
    convention: OctaveConvention,
) -> Result<String, DrumMapError> {
    validate_input_pitch(pitch)?;
    let semitone = usize::from(pitch % 12);
    let octave = i32::from(pitch / 12) - convention.base_offset();
    let table = match style {
        NoteNameStyle::Sharp => &SHARP_NAMES,
        NoteNameStyle::Flat => &FLAT_NAMES,
    };
    Ok(format!("{}{octave}", table[semitone]))
}

pub fn parse_note_name(input: &str, convention: OctaveConvention) -> Result<u8, DrumMapError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(DrumMapError::InvalidNoteName(input.to_owned()));
    }
    let mut chars = trimmed.chars();
    let letter = match chars.next() {
        Some(c) => c.to_ascii_uppercase(),
        None => return Err(DrumMapError::InvalidNoteName(input.to_owned())),
    };
    let base_semitone: i32 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return Err(DrumMapError::InvalidNoteName(input.to_owned())),
    };
    let rest = chars.as_str();
    let (accidental, octave_str) = if let Some(after) = rest.strip_prefix('#') {
        (1, after)
    } else if let Some(after) = rest.strip_prefix('s') {
        (1, after)
    } else if let Some(after) = rest.strip_prefix('S') {
        (1, after)
    } else if let Some(after) = rest.strip_prefix('b') {
        (-1, after)
    } else {
        (0, rest)
    };
    if octave_str.is_empty() {
        return Err(DrumMapError::InvalidNoteName(input.to_owned()));
    }
    let octave: i32 = octave_str
        .parse()
        .map_err(|_| DrumMapError::InvalidNoteName(input.to_owned()))?;
    let midi = (octave + convention.base_offset()) * 12 + base_semitone + accidental;
    if !(0..=i32::from(MAX_MIDI_VALUE)).contains(&midi) {
        return Err(DrumMapError::InvalidNoteName(input.to_owned()));
    }
    Ok(midi as u8)
}

fn validate_input_pitch(pitch: u8) -> Result<(), DrumMapError> {
    if pitch > MAX_MIDI_VALUE {
        return Err(DrumMapError::InvalidInputPitch(pitch));
    }
    Ok(())
}

fn validate_output_pitch(pitch: u8) -> Result<(), DrumMapError> {
    if pitch > MAX_MIDI_VALUE {
        return Err(DrumMapError::InvalidOutputPitch(pitch));
    }
    Ok(())
}

fn validate_channel(channel: u8) -> Result<(), DrumMapError> {
    if !(MIN_MIDI_CHANNEL..=MAX_MIDI_CHANNEL).contains(&channel) {
        return Err(DrumMapError::InvalidChannel(channel));
    }
    Ok(())
}

fn validate_velocity(velocity: u8) -> Result<(), DrumMapError> {
    if velocity > MAX_MIDI_VALUE {
        return Err(DrumMapError::InvalidVelocity(velocity));
    }
    Ok(())
}

fn validate_velocity_scale(scale_bps: u16) -> Result<(), DrumMapError> {
    if !(MIN_VELOCITY_SCALE_BPS..=MAX_VELOCITY_SCALE_BPS).contains(&scale_bps) {
        return Err(DrumMapError::InvalidVelocityScaleBps(scale_bps));
    }
    Ok(())
}

fn validate_choke_group(group: u8) -> Result<(), DrumMapError> {
    if !(1..=MAX_CHOKE_GROUP).contains(&group) {
        return Err(DrumMapError::InvalidChokeGroup(group));
    }
    Ok(())
}

fn validate_name(name: &str, max: usize) -> Result<String, DrumMapError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(DrumMapError::EmptyDrumName);
    }
    let len = trimmed.chars().count();
    if len > max {
        return Err(DrumMapError::NameTooLong { len, max });
    }
    Ok(trimmed.to_owned())
}

#[cfg(test)]
mod tests;
