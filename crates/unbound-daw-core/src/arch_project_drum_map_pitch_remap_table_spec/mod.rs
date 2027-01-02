use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SCHEMA_VERSION: u32 = 1;
const MAX_MIDI_PITCH: u8 = 127;
const MIN_MIDI_CHANNEL: u8 = 1;
const MAX_MIDI_CHANNEL: u8 = 16;
const MAX_CHOKE_GROUP: u8 = 16;
const MAX_ENTRIES: usize = 128;
const MAX_TEXT_CHARS: usize = 64;
const MAX_VELOCITY: u8 = 127;
const MAX_VELOCITY_SCALE_PERCENT: u16 = 400;
const DEFAULT_DRUM_CHANNEL: u8 = 10;

pub fn schema_version() -> u32 {
    SCHEMA_VERSION
}

pub fn default_drum_channel() -> u8 {
    DEFAULT_DRUM_CHANNEL
}

pub fn max_entries() -> usize {
    MAX_ENTRIES
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrumMapError {
    EmptyIdentifier {
        field: &'static str,
    },
    IdentifierTooLong {
        field: &'static str,
        max: usize,
        actual: usize,
    },
    InvalidControlChar {
        field: &'static str,
    },
    PitchOutOfRange {
        role: &'static str,
        pitch: u8,
    },
    ChannelOutOfRange {
        channel: u8,
    },
    VelocityOutOfRange {
        velocity: u8,
    },
    VelocityScaleOutOfRange {
        scale_percent: u16,
    },
    ChokeGroupOutOfRange {
        group: u8,
    },
    DuplicateInputPitch {
        input_pitch: u8,
    },
    EntryNotFound {
        input_pitch: u8,
    },
    TooManyEntries {
        max: usize,
        actual: usize,
    },
    UnsupportedSchemaVersion {
        version: u32,
    },
    MissingField {
        field: &'static str,
    },
    InvalidNumericValue {
        field: &'static str,
        value: String,
    },
    InvalidBooleanValue {
        field: &'static str,
        value: String,
    },
    InvalidPolicyToken {
        field: &'static str,
        value: String,
    },
    ParseError {
        line: usize,
        reason: String,
    },
}

impl fmt::Display for DrumMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段「{field}」不能为空")
            }
            Self::IdentifierTooLong { field, max, actual } => {
                write!(
                    f,
                    "字段「{field}」长度超出上限：最大 {max} 字符，实际 {actual} 字符"
                )
            }
            Self::InvalidControlChar { field } => {
                write!(f, "字段「{field}」包含非法控制字符")
            }
            Self::PitchOutOfRange { role, pitch } => {
                write!(f, "{role}超出 MIDI 音高范围（0..=127）：{pitch}")
            }
            Self::ChannelOutOfRange { channel } => {
                write!(f, "MIDI 通道超出范围（1..=16）：{channel}")
            }
            Self::VelocityOutOfRange { velocity } => {
                write!(f, "力度超出 MIDI 范围（0..=127）：{velocity}")
            }
            Self::VelocityScaleOutOfRange { scale_percent } => {
                write!(f, "力度缩放百分比超出范围（0..=400）：{scale_percent}")
            }
            Self::ChokeGroupOutOfRange { group } => {
                write!(f, "止音组超出范围（1..=16）：{group}")
            }
            Self::DuplicateInputPitch { input_pitch } => {
                write!(f, "输入音高 {input_pitch} 已存在重复映射")
            }
            Self::EntryNotFound { input_pitch } => {
                write!(f, "未找到输入音高 {input_pitch} 对应的鼓组映射条目")
            }
            Self::TooManyEntries { max, actual } => {
                write!(f, "鼓组映射条目数超出上限：最大 {max} 条，实际 {actual} 条")
            }
            Self::UnsupportedSchemaVersion { version } => {
                write!(
                    f,
                    "不支持的鼓组映射规范版本：{version}，当前仅支持 {SCHEMA_VERSION}"
                )
            }
            Self::MissingField { field } => {
                write!(f, "持久化数据缺少必需字段「{field}」")
            }
            Self::InvalidNumericValue { field, value } => {
                write!(f, "字段「{field}」数值格式无效：「{value}」")
            }
            Self::InvalidBooleanValue { field, value } => {
                write!(f, "字段「{field}」布尔值格式无效：「{value}」")
            }
            Self::InvalidPolicyToken { field, value } => {
                write!(f, "字段「{field}」策略标识无效：「{value}」")
            }
            Self::ParseError { line, reason } => {
                write!(f, "第 {line} 行解析失败：{reason}")
            }
        }
    }
}

impl Error for DrumMapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PitchRedirectPolicy {
    PassThrough,
    Redirect { output_pitch: u8 },
    Drop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelRewritePolicy {
    PreserveInput,
    Force { output_channel: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VelocityCurveMode {
    Linear,
    Fixed(u8),
    ScalePercent(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumMapEntry {
    pub input_pitch: u8,
    pub redirect_policy: PitchRedirectPolicy,
    pub channel_policy: ChannelRewritePolicy,
    pub voice_name: String,
    pub category: String,
    pub display_order: u16,
    pub choke_group: Option<u8>,
    pub muted: bool,
    pub solo: bool,
    pub velocity_mode: VelocityCurveMode,
}

impl DrumMapEntry {
    pub fn new(
        input_pitch: u8,
        output_pitch: u8,
        channel_policy: ChannelRewritePolicy,
        voice_name: impl Into<String>,
    ) -> Result<Self, DrumMapError> {
        let redirect_policy = if output_pitch == input_pitch {
            PitchRedirectPolicy::PassThrough
        } else {
            PitchRedirectPolicy::Redirect { output_pitch }
        };
        let entry = Self {
            input_pitch,
            redirect_policy,
            channel_policy,
            voice_name: voice_name.into(),
            category: String::from("通用"),
            display_order: u16::from(input_pitch),
            choke_group: None,
            muted: false,
            solo: false,
            velocity_mode: VelocityCurveMode::Linear,
        };
        entry.validate()?;
        Ok(entry)
    }

    pub fn effective_output_pitch(&self) -> Option<u8> {
        match self.redirect_policy {
            PitchRedirectPolicy::PassThrough => Some(self.input_pitch),
            PitchRedirectPolicy::Redirect { output_pitch } => Some(output_pitch),
            PitchRedirectPolicy::Drop => None,
        }
    }

    pub fn validate(&self) -> Result<(), DrumMapError> {
        validate_pitch("输入音高", self.input_pitch)?;
        if let PitchRedirectPolicy::Redirect { output_pitch } = self.redirect_policy {
            validate_pitch("输出音高", output_pitch)?;
        }
        if let ChannelRewritePolicy::Force { output_channel } = self.channel_policy {
            validate_channel(output_channel)?;
        }
        validate_text("声部名称", &self.voice_name, false)?;
        validate_text("声部分类", &self.category, true)?;
        if let Some(group) = self.choke_group {
            if !(1..=MAX_CHOKE_GROUP).contains(&group) {
                return Err(DrumMapError::ChokeGroupOutOfRange { group });
            }
        }
        match self.velocity_mode {
            VelocityCurveMode::Linear => {}
            VelocityCurveMode::Fixed(v) => validate_velocity(v)?,
            VelocityCurveMode::ScalePercent(pct) => {
                if pct > MAX_VELOCITY_SCALE_PERCENT {
                    return Err(DrumMapError::VelocityScaleOutOfRange { scale_percent: pct });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumMapRemapEvent {
    pub input_pitch: u8,
    pub input_channel: u8,
    pub velocity: u8,
}

impl DrumMapRemapEvent {
    pub fn validate(&self) -> Result<(), DrumMapError> {
        validate_pitch("输入音高", self.input_pitch)?;
        validate_channel(self.input_channel)?;
        validate_velocity(self.velocity)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropReason {
    PolicyDrop,
    Muted,
    SoloFiltered,
    UnmappedDropped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrumMapRemapOutcome {
    Mapped {
        output_pitch: u8,
        output_channel: u8,
        output_velocity: u8,
        voice_name: String,
        choke_group: Option<u8>,
    },
    PassedThrough {
        output_pitch: u8,
        output_channel: u8,
        output_velocity: u8,
    },
    Dropped {
        reason: DropReason,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumMapConflict {
    pub output_pitch: u8,
    pub output_channel: Option<u8>,
    pub input_pitches: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumMapTable {
    schema_version: u32,
    map_id: String,
    map_name: String,
    default_output_channel: u8,
    fallback_unmapped: bool,
    entries: BTreeMap<u8, DrumMapEntry>,
}

impl DrumMapTable {
    pub fn new(
        map_id: impl Into<String>,
        map_name: impl Into<String>,
        default_output_channel: u8,
        fallback_unmapped: bool,
    ) -> Result<Self, DrumMapError> {
        let table = Self {
            schema_version: SCHEMA_VERSION,
            map_id: map_id.into(),
            map_name: map_name.into(),
            default_output_channel,
            fallback_unmapped,
            entries: BTreeMap::new(),
        };
        table.validate()?;
        Ok(table)
    }

    pub fn preset_gm_standard(
        map_id: impl Into<String>,
        map_name: impl Into<String>,
    ) -> Result<Self, DrumMapError> {
        let mut table = Self::new(map_id, map_name, DEFAULT_DRUM_CHANNEL, true)?;
        let items: [(u8, &str, &str, u16, Option<u8>); 10] = [
            (36, "底鼓", "底鼓", 1, None),
            (38, "军鼓", "军鼓", 2, None),
            (42, "闭镲", "踩镲", 3, Some(1)),
            (44, "踏镲", "踩镲", 4, Some(1)),
            (46, "开镲", "踩镲", 5, Some(1)),
            (41, "低地鼓", "通鼓", 6, None),
            (45, "中通鼓", "通鼓", 7, None),
            (48, "高通鼓", "通鼓", 8, None),
            (49, "碎音镲", "吊镲", 9, None),
            (51, "叮叮镲", "吊镲", 10, None),
        ];
        for (pitch, name, category, order, choke) in items {
            let mut entry = DrumMapEntry::new(
                pitch,
                pitch,
                ChannelRewritePolicy::Force {
                    output_channel: DEFAULT_DRUM_CHANNEL,
                },
                name,
            )?;
            entry.category = String::from(category);
            entry.display_order = order;
            entry.choke_group = choke;
            table.upsert_entry(entry)?;
        }
        Ok(table)
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn map_id(&self) -> &str {
        &self.map_id
    }

    pub fn map_name(&self) -> &str {
        &self.map_name
    }

    pub fn default_output_channel(&self) -> u8 {
        self.default_output_channel
    }

    pub fn fallback_unmapped(&self) -> bool {
        self.fallback_unmapped
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn upsert_entry(
        &mut self,
        entry: DrumMapEntry,
    ) -> Result<Option<DrumMapEntry>, DrumMapError> {
        entry.validate()?;
        if !self.entries.contains_key(&entry.input_pitch) && self.entries.len() >= MAX_ENTRIES {
            return Err(DrumMapError::TooManyEntries {
                max: MAX_ENTRIES,
                actual: self.entries.len() + 1,
            });
        }
        Ok(self.entries.insert(entry.input_pitch, entry))
    }

    pub fn remove_entry(&mut self, input_pitch: u8) -> Result<DrumMapEntry, DrumMapError> {
        validate_pitch("输入音高", input_pitch)?;
        self.entries
            .remove(&input_pitch)
            .ok_or(DrumMapError::EntryNotFound { input_pitch })
    }

    pub fn get_entry(&self, input_pitch: u8) -> Option<&DrumMapEntry> {
        self.entries.get(&input_pitch)
    }

    pub fn rename_voice(
        &mut self,
        input_pitch: u8,
        new_name: impl Into<String>,
    ) -> Result<(), DrumMapError> {
        let name = new_name.into();
        validate_text("声部名称", &name, false)?;
        let entry = self
            .entries
            .get_mut(&input_pitch)
            .ok_or(DrumMapError::EntryNotFound { input_pitch })?;
        entry.voice_name = name;
        Ok(())
    }

    pub fn set_pitch_redirect(
        &mut self,
        input_pitch: u8,
        policy: PitchRedirectPolicy,
    ) -> Result<(), DrumMapError> {
        if let PitchRedirectPolicy::Redirect { output_pitch } = policy {
            validate_pitch("输出音高", output_pitch)?;
        }
        let entry = self
            .entries
            .get_mut(&input_pitch)
            .ok_or(DrumMapError::EntryNotFound { input_pitch })?;
        entry.redirect_policy = policy;
        Ok(())
    }

    pub fn set_channel_rewrite(
        &mut self,
        input_pitch: u8,
        policy: ChannelRewritePolicy,
    ) -> Result<(), DrumMapError> {
        if let ChannelRewritePolicy::Force { output_channel } = policy {
            validate_channel(output_channel)?;
        }
        let entry = self
            .entries
            .get_mut(&input_pitch)
            .ok_or(DrumMapError::EntryNotFound { input_pitch })?;
        entry.channel_policy = policy;
        Ok(())
    }

    pub fn has_any_solo(&self) -> bool {
        self.entries.values().any(|entry| entry.solo)
    }

    pub fn remap_event(
        &self,
        event: DrumMapRemapEvent,
    ) -> Result<DrumMapRemapOutcome, DrumMapError> {
        event.validate()?;
        let any_solo = self.has_any_solo();
        let Some(entry) = self.entries.get(&event.input_pitch) else {
            if any_solo {
                return Ok(DrumMapRemapOutcome::Dropped {
                    reason: DropReason::SoloFiltered,
                });
            }
            if self.fallback_unmapped {
                return Ok(DrumMapRemapOutcome::PassedThrough {
                    output_pitch: event.input_pitch,
                    output_channel: self.default_output_channel,
                    output_velocity: event.velocity,
                });
            }
            return Ok(DrumMapRemapOutcome::Dropped {
                reason: DropReason::UnmappedDropped,
            });
        };

        if any_solo && !entry.solo {
            return Ok(DrumMapRemapOutcome::Dropped {
                reason: DropReason::SoloFiltered,
            });
        }
        if entry.muted {
            return Ok(DrumMapRemapOutcome::Dropped {
                reason: DropReason::Muted,
            });
        }

        let Some(output_pitch) = entry.effective_output_pitch() else {
            return Ok(DrumMapRemapOutcome::Dropped {
                reason: DropReason::PolicyDrop,
            });
        };

        let output_channel = match entry.channel_policy {
            ChannelRewritePolicy::PreserveInput => event.input_channel,
            ChannelRewritePolicy::Force { output_channel } => output_channel,
        };

        let output_velocity = apply_velocity_mode(event.velocity, entry.velocity_mode);

        Ok(DrumMapRemapOutcome::Mapped {
            output_pitch,
            output_channel,
            output_velocity,
            voice_name: entry.voice_name.clone(),
            choke_group: entry.choke_group,
        })
    }

    pub fn remap_batch(
        &self,
        events: &[DrumMapRemapEvent],
    ) -> Result<Vec<DrumMapRemapOutcome>, DrumMapError> {
        let mut results = Vec::with_capacity(events.len());
        for event in events {
            results.push(self.remap_event(*event)?);
        }
        Ok(results)
    }

    pub fn detect_output_conflicts(&self) -> Vec<DrumMapConflict> {
        let mut buckets: BTreeMap<(u8, Option<u8>), Vec<u8>> = BTreeMap::new();
        for entry in self.entries.values() {
            if entry.muted {
                continue;
            }
            let Some(output_pitch) = entry.effective_output_pitch() else {
                continue;
            };
            let channel_key = match entry.channel_policy {
                ChannelRewritePolicy::PreserveInput => None,
                ChannelRewritePolicy::Force { output_channel } => Some(output_channel),
            };
            buckets
                .entry((output_pitch, channel_key))
                .or_default()
                .push(entry.input_pitch);
        }

        let mut conflicts = Vec::new();
        for ((output_pitch, output_channel), input_pitches) in buckets {
            if input_pitches.len() > 1 {
                conflicts.push(DrumMapConflict {
                    output_pitch,
                    output_channel,
                    input_pitches,
                });
            }
        }
        conflicts
    }

    pub fn voice_names_by_pitch(&self) -> BTreeMap<u8, String> {
        let mut names = BTreeMap::new();
        for (pitch, entry) in &self.entries {
            names.insert(*pitch, entry.voice_name.clone());
        }
        names
    }

    pub fn used_output_channels(&self) -> BTreeSet<u8> {
        let mut channels = BTreeSet::new();
        for entry in self.entries.values() {
            if let ChannelRewritePolicy::Force { output_channel } = entry.channel_policy {
                channels.insert(output_channel);
            }
        }
        channels
    }

    pub fn used_choke_groups(&self) -> BTreeSet<u8> {
        let mut groups = BTreeSet::new();
        for entry in self.entries.values() {
            if let Some(group) = entry.choke_group {
                groups.insert(group);
            }
        }
        groups
    }

    pub fn entries_in_display_order(&self) -> Vec<&DrumMapEntry> {
        let mut list: Vec<&DrumMapEntry> = self.entries.values().collect();
        list.sort_by_key(|entry| (entry.display_order, entry.input_pitch));
        list
    }

    pub fn invert_pitch_map(&self) -> BTreeMap<u8, Vec<u8>> {
        let mut inverted: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
        for entry in self.entries.values() {
            if let Some(output_pitch) = entry.effective_output_pitch() {
                inverted
                    .entry(output_pitch)
                    .or_default()
                    .push(entry.input_pitch);
            }
        }
        inverted
    }

    pub fn validate(&self) -> Result<(), DrumMapError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(DrumMapError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        validate_text("映射表标识", &self.map_id, false)?;
        validate_text("映射表名称", &self.map_name, false)?;
        validate_channel(self.default_output_channel)?;
        if self.entries.len() > MAX_ENTRIES {
            return Err(DrumMapError::TooManyEntries {
                max: MAX_ENTRIES,
                actual: self.entries.len(),
            });
        }
        for (key_pitch, entry) in &self.entries {
            if *key_pitch != entry.input_pitch {
                return Err(DrumMapError::DuplicateInputPitch {
                    input_pitch: entry.input_pitch,
                });
            }
            entry.validate()?;
        }
        Ok(())
    }

    pub fn encode_canonical(&self) -> String {
        let mut out = String::new();
        out.push_str("format=unbound-drum-map\n");
        out.push_str(&format!("version={}\n", self.schema_version));
        out.push_str(&format!("map_id={}\n", escape_field(&self.map_id)));
        out.push_str(&format!("map_name={}\n", escape_field(&self.map_name)));
        out.push_str(&format!(
            "default_channel={}\n",
            self.default_output_channel
        ));
        out.push_str(&format!("fallback_unmapped={}\n", self.fallback_unmapped));
        for entry in self.entries.values() {
            let redirect_token = match entry.redirect_policy {
                PitchRedirectPolicy::PassThrough => String::from("pass"),
                PitchRedirectPolicy::Redirect { output_pitch } => format!("to:{output_pitch}"),
                PitchRedirectPolicy::Drop => String::from("drop"),
            };
            let channel_token = match entry.channel_policy {
                ChannelRewritePolicy::PreserveInput => String::from("keep"),
                ChannelRewritePolicy::Force { output_channel } => format!("ch:{output_channel}"),
            };
            let choke_token = match entry.choke_group {
                Some(group) => group.to_string(),
                None => String::from("none"),
            };
            let velocity_token = match entry.velocity_mode {
                VelocityCurveMode::Linear => String::from("linear"),
                VelocityCurveMode::Fixed(v) => format!("fixed:{v}"),
                VelocityCurveMode::ScalePercent(pct) => format!("scale:{pct}"),
            };
            out.push_str(&format!(
                "entry={}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
                entry.input_pitch,
                redirect_token,
                channel_token,
                escape_field(&entry.voice_name),
                escape_field(&entry.category),
                entry.display_order,
                choke_token,
                entry.muted,
                entry.solo,
                velocity_token
            ));
        }
        out
    }

    pub fn decode_canonical(raw: &str) -> Result<Self, DrumMapError> {
        let mut format_ok = false;
        let mut version: Option<u32> = None;
        let mut map_id: Option<String> = None;
        let mut map_name: Option<String> = None;
        let mut default_channel: Option<u8> = None;
        let mut fallback_unmapped: Option<bool> = None;
        let mut entries: BTreeMap<u8, DrumMapEntry> = BTreeMap::new();

        for (idx, line) in raw.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Some((key, value)) = trimmed.split_once('=') else {
                return Err(DrumMapError::ParseError {
                    line: line_no,
                    reason: String::from("缺少等号分隔符"),
                });
            };
            match key {
                "format" => {
                    if value != "unbound-drum-map" {
                        return Err(DrumMapError::ParseError {
                            line: line_no,
                            reason: format!("未知格式标识：「{value}」"),
                        });
                    }
                    format_ok = true;
                }
                "version" => {
                    let parsed =
                        value
                            .parse::<u32>()
                            .map_err(|_| DrumMapError::InvalidNumericValue {
                                field: "version",
                                value: value.to_string(),
                            })?;
                    if parsed != SCHEMA_VERSION {
                        return Err(DrumMapError::UnsupportedSchemaVersion { version: parsed });
                    }
                    version = Some(parsed);
                }
                "map_id" => {
                    map_id = Some(unescape_field(value, line_no)?);
                }
                "map_name" => {
                    map_name = Some(unescape_field(value, line_no)?);
                }
                "default_channel" => {
                    let ch =
                        value
                            .parse::<u8>()
                            .map_err(|_| DrumMapError::InvalidNumericValue {
                                field: "default_channel",
                                value: value.to_string(),
                            })?;
                    validate_channel(ch)?;
                    default_channel = Some(ch);
                }
                "fallback_unmapped" => {
                    fallback_unmapped = Some(parse_bool("fallback_unmapped", value)?);
                }
                "entry" => {
                    let entry = parse_entry_line(value, line_no)?;
                    if entries.contains_key(&entry.input_pitch) {
                        return Err(DrumMapError::DuplicateInputPitch {
                            input_pitch: entry.input_pitch,
                        });
                    }
                    if entries.len() >= MAX_ENTRIES {
                        return Err(DrumMapError::TooManyEntries {
                            max: MAX_ENTRIES,
                            actual: entries.len() + 1,
                        });
                    }
                    entries.insert(entry.input_pitch, entry);
                }
                other => {
                    return Err(DrumMapError::ParseError {
                        line: line_no,
                        reason: format!("未知字段名：「{other}」"),
                    });
                }
            }
        }

        if !format_ok {
            return Err(DrumMapError::MissingField { field: "format" });
        }
        let version = version.ok_or(DrumMapError::MissingField { field: "version" })?;
        let map_id = map_id.ok_or(DrumMapError::MissingField { field: "map_id" })?;
        let map_name = map_name.ok_or(DrumMapError::MissingField { field: "map_name" })?;
        let default_output_channel = default_channel.ok_or(DrumMapError::MissingField {
            field: "default_channel",
        })?;
        let fallback_unmapped = fallback_unmapped.ok_or(DrumMapError::MissingField {
            field: "fallback_unmapped",
        })?;

        let table = Self {
            schema_version: version,
            map_id,
            map_name,
            default_output_channel,
            fallback_unmapped,
            entries,
        };
        table.validate()?;
        Ok(table)
    }

    pub fn canonical_fingerprint(&self) -> u64 {
        let encoded = self.encode_canonical();
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for byte in encoded.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        hash
    }
}

fn validate_pitch(role: &'static str, pitch: u8) -> Result<(), DrumMapError> {
    if pitch > MAX_MIDI_PITCH {
        return Err(DrumMapError::PitchOutOfRange { role, pitch });
    }
    Ok(())
}

fn validate_channel(channel: u8) -> Result<(), DrumMapError> {
    if !(MIN_MIDI_CHANNEL..=MAX_MIDI_CHANNEL).contains(&channel) {
        return Err(DrumMapError::ChannelOutOfRange { channel });
    }
    Ok(())
}

fn validate_velocity(velocity: u8) -> Result<(), DrumMapError> {
    if velocity > MAX_VELOCITY {
        return Err(DrumMapError::VelocityOutOfRange { velocity });
    }
    Ok(())
}

fn validate_text(field: &'static str, value: &str, allow_empty: bool) -> Result<(), DrumMapError> {
    if !allow_empty && value.trim().is_empty() {
        return Err(DrumMapError::EmptyIdentifier { field });
    }
    let char_count = value.chars().count();
    if char_count > MAX_TEXT_CHARS {
        return Err(DrumMapError::IdentifierTooLong {
            field,
            max: MAX_TEXT_CHARS,
            actual: char_count,
        });
    }
    if value.chars().any(|ch| ch.is_control()) {
        return Err(DrumMapError::InvalidControlChar { field });
    }
    Ok(())
}

fn apply_velocity_mode(velocity: u8, mode: VelocityCurveMode) -> u8 {
    match mode {
        VelocityCurveMode::Linear => velocity,
        VelocityCurveMode::Fixed(fixed) => fixed.min(MAX_VELOCITY),
        VelocityCurveMode::ScalePercent(pct) => {
            let scaled = (u32::from(velocity) * u32::from(pct) + 50) / 100;
            scaled.min(u32::from(MAX_VELOCITY)) as u8
        }
    }
}

fn escape_field(raw: &str) -> String {
    let mut escaped = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '|' => escaped.push_str("\\p"),
            '=' => escaped.push_str("\\e"),
            other => escaped.push(other),
        }
    }
    escaped
}

fn unescape_field(raw: &str, line: usize) -> Result<String, DrumMapError> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let Some(next) = chars.next() else {
                return Err(DrumMapError::ParseError {
                    line,
                    reason: String::from("转义符位于行尾不完整"),
                });
            };
            match next {
                '\\' => out.push('\\'),
                'p' => out.push('|'),
                'e' => out.push('='),
                other => {
                    return Err(DrumMapError::ParseError {
                        line,
                        reason: format!("未知转义序列：\\{other}"),
                    });
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn parse_bool(field: &'static str, raw: &str) -> Result<bool, DrumMapError> {
    match raw {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(DrumMapError::InvalidBooleanValue {
            field,
            value: raw.to_string(),
        }),
    }
}

fn parse_entry_line(raw: &str, line_no: usize) -> Result<DrumMapEntry, DrumMapError> {
    let parts: Vec<&str> = raw.split('|').collect();
    if parts.len() != 10 {
        return Err(DrumMapError::ParseError {
            line: line_no,
            reason: format!("映射条目字段数应为 10，实际为 {}", parts.len()),
        });
    }

    let input_pitch = parts[0]
        .parse::<u8>()
        .map_err(|_| DrumMapError::InvalidNumericValue {
            field: "input_pitch",
            value: parts[0].to_string(),
        })?;
    let redirect_policy = parse_redirect_policy(parts[1])?;
    let channel_policy = parse_channel_policy(parts[2])?;
    let voice_name = unescape_field(parts[3], line_no)?;
    let category = unescape_field(parts[4], line_no)?;
    let display_order = parts[5]
        .parse::<u16>()
        .map_err(|_| DrumMapError::InvalidNumericValue {
            field: "display_order",
            value: parts[5].to_string(),
        })?;
    let choke_group = if parts[6] == "none" {
        None
    } else {
        let group = parts[6]
            .parse::<u8>()
            .map_err(|_| DrumMapError::InvalidNumericValue {
                field: "choke_group",
                value: parts[6].to_string(),
            })?;
        Some(group)
    };
    let muted = parse_bool("muted", parts[7])?;
    let solo = parse_bool("solo", parts[8])?;
    let velocity_mode = parse_velocity_mode(parts[9])?;

    let entry = DrumMapEntry {
        input_pitch,
        redirect_policy,
        channel_policy,
        voice_name,
        category,
        display_order,
        choke_group,
        muted,
        solo,
        velocity_mode,
    };
    entry.validate()?;
    Ok(entry)
}

fn parse_redirect_policy(raw: &str) -> Result<PitchRedirectPolicy, DrumMapError> {
    if raw == "pass" {
        return Ok(PitchRedirectPolicy::PassThrough);
    }
    if raw == "drop" {
        return Ok(PitchRedirectPolicy::Drop);
    }
    if let Some(rest) = raw.strip_prefix("to:") {
        let output_pitch = rest
            .parse::<u8>()
            .map_err(|_| DrumMapError::InvalidNumericValue {
                field: "output_pitch",
                value: rest.to_string(),
            })?;
        validate_pitch("输出音高", output_pitch)?;
        return Ok(PitchRedirectPolicy::Redirect { output_pitch });
    }
    Err(DrumMapError::InvalidPolicyToken {
        field: "redirect_policy",
        value: raw.to_string(),
    })
}

fn parse_channel_policy(raw: &str) -> Result<ChannelRewritePolicy, DrumMapError> {
    if raw == "keep" {
        return Ok(ChannelRewritePolicy::PreserveInput);
    }
    if let Some(rest) = raw.strip_prefix("ch:") {
        let output_channel = rest
            .parse::<u8>()
            .map_err(|_| DrumMapError::InvalidNumericValue {
                field: "output_channel",
                value: rest.to_string(),
            })?;
        validate_channel(output_channel)?;
        return Ok(ChannelRewritePolicy::Force { output_channel });
    }
    Err(DrumMapError::InvalidPolicyToken {
        field: "channel_policy",
        value: raw.to_string(),
    })
}

fn parse_velocity_mode(raw: &str) -> Result<VelocityCurveMode, DrumMapError> {
    if raw == "linear" {
        return Ok(VelocityCurveMode::Linear);
    }
    if let Some(rest) = raw.strip_prefix("fixed:") {
        let velocity = rest
            .parse::<u8>()
            .map_err(|_| DrumMapError::InvalidNumericValue {
                field: "velocity_fixed",
                value: rest.to_string(),
            })?;
        validate_velocity(velocity)?;
        return Ok(VelocityCurveMode::Fixed(velocity));
    }
    if let Some(rest) = raw.strip_prefix("scale:") {
        let scale_percent = rest
            .parse::<u16>()
            .map_err(|_| DrumMapError::InvalidNumericValue {
                field: "velocity_scale",
                value: rest.to_string(),
            })?;
        if scale_percent > MAX_VELOCITY_SCALE_PERCENT {
            return Err(DrumMapError::VelocityScaleOutOfRange { scale_percent });
        }
        return Ok(VelocityCurveMode::ScalePercent(scale_percent));
    }
    Err(DrumMapError::InvalidPolicyToken {
        field: "velocity_mode",
        value: raw.to_string(),
    })
}

#[cfg(test)]
mod tests;
