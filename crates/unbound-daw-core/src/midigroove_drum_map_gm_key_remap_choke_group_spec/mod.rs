use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_KEY: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_VELOCITY_SCALE_BPS: u16 = 40_000;
const DEFAULT_GM_DRUM_CHANNEL: u8 = 9;
const DEFAULT_VELOCITY_SCALE_BPS: u16 = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrumMapError {
    InvalidMidiKey {
        key: u8,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidVelocityRange {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidVelocityScale {
        scale_bps: u16,
    },
    EmptyEntryName {
        input_key: u8,
    },
    DuplicateInputKey {
        input_key: u8,
    },
    UnmappedInputKey {
        input_key: u8,
    },
    InvalidChokeGroup {
        group_id: u16,
    },
    ZeroMaxVoices,
    InvalidTimestamp {
        current_tick: u64,
        previous_tick: u64,
    },
}

impl fmt::Display for DrumMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiKey { key } => {
                write!(f, "无效的 MIDI 键位：{}，允许范围为 0..=127", key)
            }
            Self::InvalidMidiChannel { channel } => {
                write!(f, "无效的 MIDI 通道：{}，允许范围为 0..=15", channel)
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "无效的力度值：{}，允许范围为 0..=127", velocity)
            }
            Self::InvalidVelocityRange {
                min_velocity,
                max_velocity,
            } => write!(
                f,
                "无效的力度范围：{}..={}，需满足 1 <= 最小 <= 最大 <= 127",
                min_velocity, max_velocity
            ),
            Self::InvalidVelocityScale { scale_bps } => {
                write!(
                    f,
                    "无效的力度缩放倍率：{} bps，允许范围为 0..=40000",
                    scale_bps
                )
            }
            Self::EmptyEntryName { input_key } => {
                write!(f, "输入键位 {} 的鼓组映射名称不能为空", input_key)
            }
            Self::DuplicateInputKey { input_key } => {
                write!(f, "重复的输入键位映射：{}", input_key)
            }
            Self::UnmappedInputKey { input_key } => {
                write!(f, "未找到输入键位 {} 的鼓组映射", input_key)
            }
            Self::InvalidChokeGroup { group_id } => {
                write!(f, "无效的止音组编号：{}，止音组编号必须大于 0", group_id)
            }
            Self::ZeroMaxVoices => write!(f, "最大并发发声数必须大于 0"),
            Self::InvalidTimestamp {
                current_tick,
                previous_tick,
            } => write!(
                f,
                "时间戳不能倒退：当前 tick {} 小于上次 tick {}",
                current_tick, previous_tick
            ),
        }
    }
}

impl Error for DrumMapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VelocityCurve {
    #[default]
    Linear,
    Soft,
    Hard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UnmappedKeyPolicy {
    #[default]
    Drop,
    PassThrough,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChokeScope {
    #[default]
    Global,
    PerChannel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocityScaleSpec {
    pub scale_bps: u16,
    pub offset: i16,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub curve: VelocityCurve,
}

impl VelocityScaleSpec {
    pub fn identity() -> Self {
        Self {
            scale_bps: DEFAULT_VELOCITY_SCALE_BPS,
            offset: 0,
            min_velocity: 1,
            max_velocity: MAX_MIDI_VELOCITY,
            curve: VelocityCurve::Linear,
        }
    }

    pub fn new(
        scale_bps: u16,
        offset: i16,
        min_velocity: u8,
        max_velocity: u8,
        curve: VelocityCurve,
    ) -> Result<Self, DrumMapError> {
        let spec = Self {
            scale_bps,
            offset,
            min_velocity,
            max_velocity,
            curve,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), DrumMapError> {
        if self.scale_bps > MAX_VELOCITY_SCALE_BPS {
            return Err(DrumMapError::InvalidVelocityScale {
                scale_bps: self.scale_bps,
            });
        }
        if self.min_velocity == 0
            || self.max_velocity > MAX_MIDI_VELOCITY
            || self.min_velocity > self.max_velocity
        {
            return Err(DrumMapError::InvalidVelocityRange {
                min_velocity: self.min_velocity,
                max_velocity: self.max_velocity,
            });
        }
        Ok(())
    }

    pub fn apply(&self, input_velocity: u8) -> Result<u8, DrumMapError> {
        self.validate()?;
        if input_velocity > MAX_MIDI_VELOCITY {
            return Err(DrumMapError::InvalidVelocity {
                velocity: input_velocity,
            });
        }
        if input_velocity == 0 {
            return Ok(0);
        }
        let x = u32::from(input_velocity);
        let curved = match self.curve {
            VelocityCurve::Linear => x,
            VelocityCurve::Soft => (x * (254 - x)) / 127,
            VelocityCurve::Hard => (x * x) / 127,
        };
        let scaled =
            (u64::from(curved) * u64::from(self.scale_bps)) / u64::from(DEFAULT_VELOCITY_SCALE_BPS);
        let scaled_i64 = match i64::try_from(scaled) {
            Ok(value) => value,
            Err(_) => i64::from(MAX_MIDI_VELOCITY),
        };
        let shifted = scaled_i64.saturating_add(i64::from(self.offset));
        let clamped = shifted.clamp(i64::from(self.min_velocity), i64::from(self.max_velocity));
        Ok(clamped as u8)
    }
}

impl Default for VelocityScaleSpec {
    fn default() -> Self {
        Self::identity()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumMapEntry {
    pub input_key: u8,
    pub output_key: u8,
    pub name: String,
    pub output_channel: Option<u8>,
    pub choke_group: Option<u16>,
    pub velocity_scale: VelocityScaleSpec,
    pub enabled: bool,
}

impl DrumMapEntry {
    pub fn new(
        input_key: u8,
        output_key: u8,
        name: impl Into<String>,
        output_channel: Option<u8>,
        choke_group: Option<u16>,
        velocity_scale: VelocityScaleSpec,
    ) -> Result<Self, DrumMapError> {
        let entry = Self {
            input_key,
            output_key,
            name: name.into(),
            output_channel,
            choke_group,
            velocity_scale,
            enabled: true,
        };
        entry.validate()?;
        Ok(entry)
    }

    pub fn validate(&self) -> Result<(), DrumMapError> {
        if self.input_key > MAX_MIDI_KEY {
            return Err(DrumMapError::InvalidMidiKey {
                key: self.input_key,
            });
        }
        if self.output_key > MAX_MIDI_KEY {
            return Err(DrumMapError::InvalidMidiKey {
                key: self.output_key,
            });
        }
        if self.name.trim().is_empty() {
            return Err(DrumMapError::EmptyEntryName {
                input_key: self.input_key,
            });
        }
        if let Some(channel) = self.output_channel
            && channel > MAX_MIDI_CHANNEL
        {
            return Err(DrumMapError::InvalidMidiChannel { channel });
        }
        if let Some(group_id) = self.choke_group
            && group_id == 0
        {
            return Err(DrumMapError::InvalidChokeGroup { group_id });
        }
        self.velocity_scale.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumMapConfig {
    pub default_output_channel: u8,
    pub unmapped_policy: UnmappedKeyPolicy,
    pub choke_scope: ChokeScope,
    pub max_active_voices: usize,
    pub allow_same_key_retrigger_choke: bool,
}

impl DrumMapConfig {
    pub fn default_gm_config() -> Self {
        Self {
            default_output_channel: DEFAULT_GM_DRUM_CHANNEL,
            unmapped_policy: UnmappedKeyPolicy::Drop,
            choke_scope: ChokeScope::Global,
            max_active_voices: 32,
            allow_same_key_retrigger_choke: true,
        }
    }

    pub fn validate(&self) -> Result<(), DrumMapError> {
        if self.default_output_channel > MAX_MIDI_CHANNEL {
            return Err(DrumMapError::InvalidMidiChannel {
                channel: self.default_output_channel,
            });
        }
        if self.max_active_voices == 0 {
            return Err(DrumMapError::ZeroMaxVoices);
        }
        Ok(())
    }
}

impl Default for DrumMapConfig {
    fn default() -> Self {
        Self::default_gm_config()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumMapSpec {
    config: DrumMapConfig,
    entries: BTreeMap<u8, DrumMapEntry>,
}

impl DrumMapSpec {
    pub fn new(config: DrumMapConfig) -> Result<Self, DrumMapError> {
        config.validate()?;
        Ok(Self {
            config,
            entries: BTreeMap::new(),
        })
    }

    pub fn standard_gm_kit() -> Result<Self, DrumMapError> {
        let mut spec = Self::new(DrumMapConfig::default_gm_config())?;
        let presets: &[(u8, u8, &str, Option<u16>)] = &[
            (36, 36, "底鼓", None),
            (38, 38, "军鼓", None),
            (42, 42, "闭镲", Some(1)),
            (44, 44, "踩镲", Some(1)),
            (46, 46, "开镲", Some(1)),
            (45, 45, "低桶鼓", None),
            (47, 47, "中桶鼓", None),
            (49, 49, "碎音镲", None),
            (50, 50, "高桶鼓", None),
            (51, 51, "叮叮镲", None),
            (71, 71, "短哨", Some(2)),
            (72, 72, "长哨", Some(2)),
            (80, 80, "闷音三角铁", Some(3)),
            (81, 81, "开音三角铁", Some(3)),
        ];
        for (input_key, output_key, name, choke_group) in presets {
            let entry = DrumMapEntry::new(
                *input_key,
                *output_key,
                *name,
                None,
                *choke_group,
                VelocityScaleSpec::identity(),
            )?;
            spec.insert_entry(entry)?;
        }
        Ok(spec)
    }

    pub fn insert_entry(&mut self, entry: DrumMapEntry) -> Result<(), DrumMapError> {
        entry.validate()?;
        if self.entries.contains_key(&entry.input_key) {
            return Err(DrumMapError::DuplicateInputKey {
                input_key: entry.input_key,
            });
        }
        self.entries.insert(entry.input_key, entry);
        Ok(())
    }

    pub fn upsert_entry(
        &mut self,
        entry: DrumMapEntry,
    ) -> Result<Option<DrumMapEntry>, DrumMapError> {
        entry.validate()?;
        Ok(self.entries.insert(entry.input_key, entry))
    }

    pub fn remove_entry(&mut self, input_key: u8) -> Option<DrumMapEntry> {
        self.entries.remove(&input_key)
    }

    pub fn get_entry(&self, input_key: u8) -> Option<&DrumMapEntry> {
        self.entries.get(&input_key)
    }

    pub fn entries(&self) -> &BTreeMap<u8, DrumMapEntry> {
        &self.entries
    }

    pub fn config(&self) -> &DrumMapConfig {
        &self.config
    }

    pub fn choke_group_members(&self, group_id: u16) -> BTreeSet<u8> {
        self.entries
            .values()
            .filter(|entry| entry.enabled && entry.choke_group == Some(group_id))
            .map(|entry| entry.input_key)
            .collect()
    }

    pub fn active_choke_groups(&self) -> BTreeSet<u16> {
        self.entries
            .values()
            .filter(|entry| entry.enabled)
            .filter_map(|entry| entry.choke_group)
            .collect()
    }

    pub fn remap_key(&self, input_key: u8) -> Result<Option<(u8, u8)>, DrumMapError> {
        if input_key > MAX_MIDI_KEY {
            return Err(DrumMapError::InvalidMidiKey { key: input_key });
        }
        match self.entries.get(&input_key) {
            Some(entry) if entry.enabled => {
                let channel = match entry.output_channel {
                    Some(ch) => ch,
                    None => self.config.default_output_channel,
                };
                Ok(Some((entry.output_key, channel)))
            }
            Some(_) => Ok(None),
            None => match self.config.unmapped_policy {
                UnmappedKeyPolicy::Drop => Ok(None),
                UnmappedKeyPolicy::PassThrough => {
                    Ok(Some((input_key, self.config.default_output_channel)))
                }
                UnmappedKeyPolicy::Error => Err(DrumMapError::UnmappedInputKey { input_key }),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumInputEvent {
    pub tick: u64,
    pub key: u8,
    pub velocity: u8,
    pub channel: u8,
    pub is_note_on: bool,
}

impl DrumInputEvent {
    pub fn note_on(tick: u64, key: u8, velocity: u8, channel: u8) -> Self {
        Self {
            tick,
            key,
            velocity,
            channel,
            is_note_on: true,
        }
    }

    pub fn note_off(tick: u64, key: u8, channel: u8) -> Self {
        Self {
            tick,
            key,
            velocity: 0,
            channel,
            is_note_on: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrumEventKind {
    NoteOn {
        key: u8,
        velocity: u8,
        channel: u8,
        choke_group: Option<u16>,
        source_key: u8,
    },
    NoteOff {
        key: u8,
        channel: u8,
        source_key: Option<u8>,
    },
    ChokeNoteOff {
        key: u8,
        channel: u8,
        choke_group: u16,
        triggered_by_key: u8,
        triggered_by_channel: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumScheduledEvent {
    pub tick: u64,
    pub kind: DrumEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveVoice {
    pub output_key: u8,
    pub output_channel: u8,
    pub source_key: u8,
    pub choke_group: Option<u16>,
    pub started_tick: u64,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DrumScheduleSummary {
    pub input_events: usize,
    pub emitted_note_on: usize,
    pub emitted_note_off: usize,
    pub choked_voices: usize,
    pub dropped_events: usize,
    pub peak_active_voices: usize,
    pub channel_usage: BTreeMap<u8, usize>,
}

#[derive(Debug, Clone)]
pub struct DrumVoiceScheduler {
    spec: DrumMapSpec,
    active_voices: BTreeMap<(u8, u8), ActiveVoice>,
    choke_index: BTreeMap<(u16, Option<u8>), BTreeSet<(u8, u8)>>,
    last_tick: Option<u64>,
    summary: DrumScheduleSummary,
}

impl DrumVoiceScheduler {
    pub fn new(spec: DrumMapSpec) -> Self {
        Self {
            spec,
            active_voices: BTreeMap::new(),
            choke_index: BTreeMap::new(),
            last_tick: None,
            summary: DrumScheduleSummary::default(),
        }
    }

    pub fn spec(&self) -> &DrumMapSpec {
        &self.spec
    }

    pub fn active_voices(&self) -> &BTreeMap<(u8, u8), ActiveVoice> {
        &self.active_voices
    }

    pub fn summary(&self) -> &DrumScheduleSummary {
        &self.summary
    }

    pub fn last_tick(&self) -> Option<u64> {
        self.last_tick
    }

    fn choke_bucket_key(&self, group_id: u16, channel: u8) -> (u16, Option<u8>) {
        match self.spec.config.choke_scope {
            ChokeScope::Global => (group_id, None),
            ChokeScope::PerChannel => (group_id, Some(channel)),
        }
    }

    fn advance_tick(&mut self, tick: u64) -> Result<(), DrumMapError> {
        if let Some(previous_tick) = self.last_tick
            && tick < previous_tick
        {
            return Err(DrumMapError::InvalidTimestamp {
                current_tick: tick,
                previous_tick,
            });
        }
        self.last_tick = Some(tick);
        Ok(())
    }

    fn validate_input_event(&self, event: &DrumInputEvent) -> Result<(), DrumMapError> {
        if event.key > MAX_MIDI_KEY {
            return Err(DrumMapError::InvalidMidiKey { key: event.key });
        }
        if event.channel > MAX_MIDI_CHANNEL {
            return Err(DrumMapError::InvalidMidiChannel {
                channel: event.channel,
            });
        }
        if event.velocity > MAX_MIDI_VELOCITY {
            return Err(DrumMapError::InvalidVelocity {
                velocity: event.velocity,
            });
        }
        Ok(())
    }

    fn remove_from_choke_index(&mut self, group_id: u16, channel: u8, voice_id: (u8, u8)) {
        let bucket_key = self.choke_bucket_key(group_id, channel);
        let mut remove_bucket = false;
        if let Some(members) = self.choke_index.get_mut(&bucket_key) {
            members.remove(&voice_id);
            remove_bucket = members.is_empty();
        }
        if remove_bucket {
            self.choke_index.remove(&bucket_key);
        }
    }

    fn resolve_entry_route(
        &self,
        event: &DrumInputEvent,
    ) -> Result<Option<(u8, u8, Option<u16>, VelocityScaleSpec)>, DrumMapError> {
        match self.spec.entries.get(&event.key) {
            Some(entry) if entry.enabled => {
                let output_channel = match entry.output_channel {
                    Some(ch) => ch,
                    None => self.spec.config.default_output_channel,
                };
                Ok(Some((
                    entry.output_key,
                    output_channel,
                    entry.choke_group,
                    entry.velocity_scale.clone(),
                )))
            }
            Some(_) => Ok(None),
            None => match self.spec.config.unmapped_policy {
                UnmappedKeyPolicy::Drop => Ok(None),
                UnmappedKeyPolicy::PassThrough => Ok(Some((
                    event.key,
                    self.spec.config.default_output_channel,
                    None,
                    VelocityScaleSpec::identity(),
                ))),
                UnmappedKeyPolicy::Error => Err(DrumMapError::UnmappedInputKey {
                    input_key: event.key,
                }),
            },
        }
    }

    fn evict_oldest_voice_if_full(
        &mut self,
        tick: u64,
        incoming_voice_id: (u8, u8),
        out: &mut Vec<DrumScheduledEvent>,
    ) {
        if self.active_voices.contains_key(&incoming_voice_id) {
            return;
        }
        if self.active_voices.len() < self.spec.config.max_active_voices {
            return;
        }
        let oldest_id = self
            .active_voices
            .iter()
            .min_by_key(|(voice_id, voice)| (voice.started_tick, **voice_id))
            .map(|(voice_id, _)| *voice_id);
        if let Some(voice_id) = oldest_id
            && let Some(removed) = self.active_voices.remove(&voice_id)
        {
            if let Some(group_id) = removed.choke_group {
                self.remove_from_choke_index(group_id, removed.output_channel, voice_id);
            }
            out.push(DrumScheduledEvent {
                tick,
                kind: DrumEventKind::NoteOff {
                    key: removed.output_key,
                    channel: removed.output_channel,
                    source_key: Some(removed.source_key),
                },
            });
            self.summary.emitted_note_off = self.summary.emitted_note_off.saturating_add(1);
        }
    }

    pub fn process_event(
        &mut self,
        event: &DrumInputEvent,
    ) -> Result<Vec<DrumScheduledEvent>, DrumMapError> {
        self.validate_input_event(event)?;
        self.advance_tick(event.tick)?;
        self.summary.input_events = self.summary.input_events.saturating_add(1);

        let route = self.resolve_entry_route(event)?;
        let Some((output_key, output_channel, choke_group, velocity_scale)) = route else {
            self.summary.dropped_events = self.summary.dropped_events.saturating_add(1);
            return Ok(Vec::new());
        };

        let mut out = Vec::new();
        let voice_id = (output_channel, output_key);
        let is_effective_note_on = event.is_note_on && event.velocity > 0;

        if !is_effective_note_on {
            if let Some(removed) = self.active_voices.remove(&voice_id) {
                if let Some(group_id) = removed.choke_group {
                    self.remove_from_choke_index(group_id, removed.output_channel, voice_id);
                }
                out.push(DrumScheduledEvent {
                    tick: event.tick,
                    kind: DrumEventKind::NoteOff {
                        key: output_key,
                        channel: output_channel,
                        source_key: Some(event.key),
                    },
                });
                self.summary.emitted_note_off = self.summary.emitted_note_off.saturating_add(1);
            } else {
                self.summary.dropped_events = self.summary.dropped_events.saturating_add(1);
            }
            return Ok(out);
        }

        let scaled_velocity = velocity_scale.apply(event.velocity)?;

        if let Some(group_id) = choke_group {
            let bucket_key = self.choke_bucket_key(group_id, output_channel);
            let existing_ids: Vec<(u8, u8)> = match self.choke_index.get(&bucket_key) {
                Some(members) => members.iter().copied().collect(),
                None => Vec::new(),
            };
            for existing_id in existing_ids {
                if existing_id == voice_id && !self.spec.config.allow_same_key_retrigger_choke {
                    continue;
                }
                if let Some(choked) = self.active_voices.remove(&existing_id) {
                    self.remove_from_choke_index(group_id, choked.output_channel, existing_id);
                    out.push(DrumScheduledEvent {
                        tick: event.tick,
                        kind: DrumEventKind::ChokeNoteOff {
                            key: choked.output_key,
                            channel: choked.output_channel,
                            choke_group: group_id,
                            triggered_by_key: output_key,
                            triggered_by_channel: output_channel,
                        },
                    });
                    self.summary.choked_voices = self.summary.choked_voices.saturating_add(1);
                    self.summary.emitted_note_off = self.summary.emitted_note_off.saturating_add(1);
                }
            }
        } else if self.spec.config.allow_same_key_retrigger_choke
            && let Some(prev) = self.active_voices.remove(&voice_id)
        {
            if let Some(prev_group) = prev.choke_group {
                self.remove_from_choke_index(prev_group, prev.output_channel, voice_id);
            }
            out.push(DrumScheduledEvent {
                tick: event.tick,
                kind: DrumEventKind::NoteOff {
                    key: prev.output_key,
                    channel: prev.output_channel,
                    source_key: Some(prev.source_key),
                },
            });
            self.summary.emitted_note_off = self.summary.emitted_note_off.saturating_add(1);
        }

        self.evict_oldest_voice_if_full(event.tick, voice_id, &mut out);

        let voice = ActiveVoice {
            output_key,
            output_channel,
            source_key: event.key,
            choke_group,
            started_tick: event.tick,
            velocity: scaled_velocity,
        };
        self.active_voices.insert(voice_id, voice);
        if let Some(group_id) = choke_group {
            let bucket_key = self.choke_bucket_key(group_id, output_channel);
            self.choke_index
                .entry(bucket_key)
                .or_default()
                .insert(voice_id);
        }

        let current_count = self.active_voices.len();
        if current_count > self.summary.peak_active_voices {
            self.summary.peak_active_voices = current_count;
        }
        *self
            .summary
            .channel_usage
            .entry(output_channel)
            .or_insert(0) += 1;
        self.summary.emitted_note_on = self.summary.emitted_note_on.saturating_add(1);

        out.push(DrumScheduledEvent {
            tick: event.tick,
            kind: DrumEventKind::NoteOn {
                key: output_key,
                velocity: scaled_velocity,
                channel: output_channel,
                choke_group,
                source_key: event.key,
            },
        });
        Ok(out)
    }

    pub fn process_batch(
        &mut self,
        events: &[DrumInputEvent],
    ) -> Result<Vec<DrumScheduledEvent>, DrumMapError> {
        let mut scheduled = Vec::new();
        for event in events {
            scheduled.extend(self.process_event(event)?);
        }
        Ok(scheduled)
    }

    pub fn choke_group_now(
        &mut self,
        tick: u64,
        group_id: u16,
        channel_filter: Option<u8>,
    ) -> Result<Vec<DrumScheduledEvent>, DrumMapError> {
        if group_id == 0 {
            return Err(DrumMapError::InvalidChokeGroup { group_id });
        }
        if let Some(channel) = channel_filter
            && channel > MAX_MIDI_CHANNEL
        {
            return Err(DrumMapError::InvalidMidiChannel { channel });
        }
        self.advance_tick(tick)?;

        let targets: Vec<(u8, u8)> = self
            .active_voices
            .iter()
            .filter(|(_, voice)| {
                voice.choke_group == Some(group_id)
                    && channel_filter.is_none_or(|ch| ch == voice.output_channel)
            })
            .map(|(voice_id, _)| *voice_id)
            .collect();

        let mut out = Vec::new();
        for voice_id in targets {
            if let Some(choked) = self.active_voices.remove(&voice_id) {
                self.remove_from_choke_index(group_id, choked.output_channel, voice_id);
                out.push(DrumScheduledEvent {
                    tick,
                    kind: DrumEventKind::ChokeNoteOff {
                        key: choked.output_key,
                        channel: choked.output_channel,
                        choke_group: group_id,
                        triggered_by_key: choked.output_key,
                        triggered_by_channel: choked.output_channel,
                    },
                });
                self.summary.choked_voices = self.summary.choked_voices.saturating_add(1);
                self.summary.emitted_note_off = self.summary.emitted_note_off.saturating_add(1);
            }
        }
        Ok(out)
    }

    pub fn all_notes_off(&mut self, tick: u64) -> Result<Vec<DrumScheduledEvent>, DrumMapError> {
        self.advance_tick(tick)?;
        let voice_ids: Vec<(u8, u8)> = self.active_voices.keys().copied().collect();
        let mut out = Vec::new();
        for voice_id in voice_ids {
            if let Some(removed) = self.active_voices.remove(&voice_id) {
                out.push(DrumScheduledEvent {
                    tick,
                    kind: DrumEventKind::NoteOff {
                        key: removed.output_key,
                        channel: removed.output_channel,
                        source_key: Some(removed.source_key),
                    },
                });
                self.summary.emitted_note_off = self.summary.emitted_note_off.saturating_add(1);
            }
        }
        self.choke_index.clear();
        Ok(out)
    }

    pub fn reset(&mut self) {
        self.active_voices.clear();
        self.choke_index.clear();
        self.last_tick = None;
        self.summary = DrumScheduleSummary::default();
    }
}

#[cfg(test)]
mod tests;
