use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_MIDI_VALUE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const DEFAULT_DRUM_CHANNEL: u8 = 9;
const MAX_CHOKE_GROUP: u8 = 64;
const VELOCITY_SCALE_UNITY_BPS: u16 = 10_000;
const VELOCITY_SCALE_MAX_BPS: u16 = 40_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DrumMapStandard {
    Gm,
    Xg,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChokeMode {
    HardCut,
    QuickReleaseMs(u16),
    CrossfadeMs(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnmappedPolicy {
    PassThrough,
    Drop,
    RemapTo(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteOffReason {
    SourceOff,
    ChokeCut,
    ManualPanic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemapError {
    InvalidChannel(u8),
    InvalidNote(u8),
    InvalidVelocity(u8),
    InvalidChokeGroup(u8),
    InvalidVelocityScale(u16),
    EmptyRuleName,
    UnmappedSourceNote(u8),
    RouteRuleNotFound(u8),
}

impl fmt::Display for RemapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "通道索引无效：{ch}，必须在 0 到 15 范围内")
            }
            Self::InvalidNote(note) => {
                write!(f, "音高值无效：{note}，必须在 0 到 127 范围内")
            }
            Self::InvalidVelocity(vel) => {
                write!(f, "力度值无效：{vel}，必须在 0 到 127 范围内")
            }
            Self::InvalidChokeGroup(group) => {
                write!(f, "止音组编号无效：{group}，必须在 1 到 64 范围内")
            }
            Self::InvalidVelocityScale(bps) => {
                write!(f, "力度缩放比例无效：{bps}，必须在 0 到 40000 基点范围内")
            }
            Self::EmptyRuleName => write!(f, "映射规则或配置名称不能为空"),
            Self::UnmappedSourceNote(note) => {
                write!(f, "未找到源音高 {note} 对应的鼓图重映射规则")
            }
            Self::RouteRuleNotFound(ch) => {
                write!(f, "未找到源通道 {ch} 对应的通道转发规则")
            }
        }
    }
}

impl std::error::Error for RemapError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteMappingRule {
    pub source_note: u8,
    pub target_note: u8,
    pub label: String,
    pub choke_group: Option<u8>,
    pub choke_mode: ChokeMode,
    pub velocity_scale_bps: u16,
    pub velocity_offset: i16,
    pub output_channel: Option<u8>,
    pub muted: bool,
}

impl NoteMappingRule {
    pub fn simple(source_note: u8, target_note: u8, label: &str) -> Self {
        Self {
            source_note,
            target_note,
            label: label.to_owned(),
            choke_group: None,
            choke_mode: ChokeMode::HardCut,
            velocity_scale_bps: VELOCITY_SCALE_UNITY_BPS,
            velocity_offset: 0,
            output_channel: None,
            muted: false,
        }
    }

    pub fn with_choke(
        source_note: u8,
        target_note: u8,
        label: &str,
        choke_group: u8,
        choke_mode: ChokeMode,
    ) -> Self {
        Self {
            source_note,
            target_note,
            label: label.to_owned(),
            choke_group: Some(choke_group),
            choke_mode,
            velocity_scale_bps: VELOCITY_SCALE_UNITY_BPS,
            velocity_offset: 0,
            output_channel: None,
            muted: false,
        }
    }

    pub fn validate(&self) -> Result<(), RemapError> {
        validate_note(self.source_note)?;
        validate_note(self.target_note)?;
        if self.label.trim().is_empty() {
            return Err(RemapError::EmptyRuleName);
        }
        if let Some(group) = self.choke_group {
            validate_choke_group(group)?;
        }
        if self.velocity_scale_bps > VELOCITY_SCALE_MAX_BPS {
            return Err(RemapError::InvalidVelocityScale(self.velocity_scale_bps));
        }
        if let Some(ch) = self.output_channel {
            validate_channel(ch)?;
        }
        Ok(())
    }

    pub fn scale_velocity(&self, input: u8) -> Result<u8, RemapError> {
        validate_velocity(input)?;
        if input == 0 {
            return Ok(0);
        }
        let scaled = (u32::from(input) * u32::from(self.velocity_scale_bps))
            / u32::from(VELOCITY_SCALE_UNITY_BPS);
        let scaled_i32 = match i32::try_from(scaled) {
            Ok(v) => v,
            Err(_) => i32::from(MAX_MIDI_VALUE),
        };
        let shifted = scaled_i32 + i32::from(self.velocity_offset);
        let clamped = shifted.clamp(1, i32::from(MAX_MIDI_VALUE));
        Ok(clamped as u8)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelForwardRule {
    pub source_channel: u8,
    pub target_channel: u8,
    pub preserve_non_drum: bool,
    pub active: bool,
}

impl ChannelForwardRule {
    pub fn validate(&self) -> Result<(), RemapError> {
        validate_channel(self.source_channel)?;
        validate_channel(self.target_channel)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumMapProfile {
    pub name: String,
    pub standard: DrumMapStandard,
    pub default_drum_channel: u8,
    pub fallback_unmapped: UnmappedPolicy,
    pub rules: BTreeMap<u8, NoteMappingRule>,
    pub channel_forwards: BTreeMap<u8, ChannelForwardRule>,
}

impl DrumMapProfile {
    pub fn validate(&self) -> Result<(), RemapError> {
        if self.name.trim().is_empty() {
            return Err(RemapError::EmptyRuleName);
        }
        validate_channel(self.default_drum_channel)?;
        if let UnmappedPolicy::RemapTo(note) = self.fallback_unmapped {
            validate_note(note)?;
        }
        for (key, rule) in &self.rules {
            validate_note(*key)?;
            rule.validate()?;
            if *key != rule.source_note {
                return Err(RemapError::UnmappedSourceNote(*key));
            }
        }
        for (key, forward) in &self.channel_forwards {
            validate_channel(*key)?;
            forward.validate()?;
            if *key != forward.source_channel {
                return Err(RemapError::RouteRuleNotFound(*key));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub tick: u64,
    pub is_note_on: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemapAction {
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
        tick: u64,
        source_note: u8,
        choke_group: Option<u8>,
    },
    NoteOff {
        channel: u8,
        note: u8,
        tick: u64,
        reason: NoteOffReason,
    },
    Choked {
        channel: u8,
        note: u8,
        tick: u64,
        choke_group: u8,
        triggered_by: u8,
        mode: ChokeMode,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveVoice {
    pub channel: u8,
    pub note: u8,
    pub choke_group: Option<u8>,
    pub started_tick: u64,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RemapStats {
    pub events_processed: u64,
    pub notes_remapped: u64,
    pub notes_passed_through: u64,
    pub notes_dropped: u64,
    pub notes_muted: u64,
    pub choke_cuts: u64,
    pub channel_forwards: u64,
}

#[derive(Debug, Clone)]
pub struct DrumMapRemapper {
    profile: DrumMapProfile,
    active_by_choke: BTreeMap<u8, BTreeSet<(u8, u8)>>,
    active_voices: BTreeMap<(u8, u8), ActiveVoice>,
    stats: RemapStats,
}

impl DrumMapRemapper {
    pub fn new(profile: DrumMapProfile) -> Result<Self, RemapError> {
        profile.validate()?;
        Ok(Self {
            profile,
            active_by_choke: BTreeMap::new(),
            active_voices: BTreeMap::new(),
            stats: RemapStats::default(),
        })
    }

    pub fn profile(&self) -> &DrumMapProfile {
        &self.profile
    }

    pub fn stats(&self) -> &RemapStats {
        &self.stats
    }

    pub fn active_voice_count(&self) -> usize {
        self.active_voices.len()
    }

    pub fn active_in_choke_group(&self, group: u8) -> Vec<(u8, u8)> {
        match self.active_by_choke.get(&group) {
            Some(set) => set.iter().copied().collect(),
            None => Vec::new(),
        }
    }

    pub fn set_rule(&mut self, rule: NoteMappingRule) -> Result<(), RemapError> {
        rule.validate()?;
        self.profile.rules.insert(rule.source_note, rule);
        Ok(())
    }

    pub fn remove_rule(&mut self, source_note: u8) -> Option<NoteMappingRule> {
        self.profile.rules.remove(&source_note)
    }

    pub fn set_channel_forward(&mut self, rule: ChannelForwardRule) -> Result<(), RemapError> {
        rule.validate()?;
        self.profile
            .channel_forwards
            .insert(rule.source_channel, rule);
        Ok(())
    }

    pub fn resolve_channel(&self, source_channel: u8, has_rule_override: Option<u8>) -> u8 {
        if let Some(ch) = has_rule_override {
            return ch;
        }
        if let Some(fwd) = self.profile.channel_forwards.get(&source_channel)
            && fwd.active
        {
            return fwd.target_channel;
        }
        source_channel
    }

    pub fn process_event(&mut self, event: MidiNoteEvent) -> Result<Vec<RemapAction>, RemapError> {
        validate_channel(event.channel)?;
        validate_note(event.note)?;
        validate_velocity(event.velocity)?;

        self.stats.events_processed += 1;
        let effective_on = event.is_note_on && event.velocity > 0;
        let rule_opt = self.profile.rules.get(&event.note).cloned();

        let (target_note, out_channel, choke_group, choke_mode, target_velocity, is_muted) =
            match rule_opt {
                Some(ref rule) => {
                    if rule.muted && effective_on {
                        self.stats.notes_muted += 1;
                        return Ok(Vec::new());
                    }
                    let ch = self.resolve_channel(event.channel, rule.output_channel);
                    if ch != event.channel {
                        self.stats.channel_forwards += 1;
                    }
                    let vel = if effective_on {
                        rule.scale_velocity(event.velocity)?
                    } else {
                        0
                    };
                    (
                        rule.target_note,
                        ch,
                        rule.choke_group,
                        rule.choke_mode,
                        vel,
                        false,
                    )
                }
                None => match self.profile.fallback_unmapped {
                    UnmappedPolicy::Drop => {
                        self.stats.notes_dropped += 1;
                        return Ok(Vec::new());
                    }
                    UnmappedPolicy::PassThrough => {
                        let ch = self.resolve_channel(event.channel, None);
                        if ch != event.channel {
                            self.stats.channel_forwards += 1;
                        }
                        self.stats.notes_passed_through += 1;
                        (
                            event.note,
                            ch,
                            None,
                            ChokeMode::HardCut,
                            event.velocity,
                            false,
                        )
                    }
                    UnmappedPolicy::RemapTo(fallback_note) => {
                        let ch = self.resolve_channel(event.channel, None);
                        if ch != event.channel {
                            self.stats.channel_forwards += 1;
                        }
                        self.stats.notes_remapped += 1;
                        (
                            fallback_note,
                            ch,
                            None,
                            ChokeMode::HardCut,
                            event.velocity,
                            false,
                        )
                    }
                },
            };

        if is_muted {
            return Ok(Vec::new());
        }

        let mut actions = Vec::new();
        let voice_key = (out_channel, target_note);

        if !effective_on {
            if let Some(prev) = self.active_voices.remove(&voice_key)
                && let Some(group) = prev.choke_group
                && let Some(set) = self.active_by_choke.get_mut(&group)
            {
                set.remove(&voice_key);
                if set.is_empty() {
                    self.active_by_choke.remove(&group);
                }
            }
            actions.push(RemapAction::NoteOff {
                channel: out_channel,
                note: target_note,
                tick: event.tick,
                reason: NoteOffReason::SourceOff,
            });
            return Ok(actions);
        }

        if let Some(group) = choke_group {
            let victims: Vec<(u8, u8)> = match self.active_by_choke.get(&group) {
                Some(set) => set
                    .iter()
                    .copied()
                    .filter(|key| *key != voice_key)
                    .collect(),
                None => Vec::new(),
            };

            for victim in victims {
                self.active_voices.remove(&victim);
                if let Some(set) = self.active_by_choke.get_mut(&group) {
                    set.remove(&victim);
                }
                self.stats.choke_cuts += 1;
                actions.push(RemapAction::Choked {
                    channel: victim.0,
                    note: victim.1,
                    tick: event.tick,
                    choke_group: group,
                    triggered_by: target_note,
                    mode: choke_mode,
                });
                actions.push(RemapAction::NoteOff {
                    channel: victim.0,
                    note: victim.1,
                    tick: event.tick,
                    reason: NoteOffReason::ChokeCut,
                });
            }

            self.active_by_choke
                .entry(group)
                .or_default()
                .insert(voice_key);
        }

        self.active_voices.insert(
            voice_key,
            ActiveVoice {
                channel: out_channel,
                note: target_note,
                choke_group,
                started_tick: event.tick,
            },
        );
        self.stats.notes_remapped += 1;

        actions.push(RemapAction::NoteOn {
            channel: out_channel,
            note: target_note,
            velocity: target_velocity,
            tick: event.tick,
            source_note: event.note,
            choke_group,
        });

        Ok(actions)
    }

    pub fn process_batch(
        &mut self,
        events: &[MidiNoteEvent],
    ) -> Result<Vec<RemapAction>, RemapError> {
        let mut all_actions = Vec::new();
        for event in events {
            let mut produced = self.process_event(*event)?;
            all_actions.append(&mut produced);
        }
        Ok(all_actions)
    }

    pub fn panic_all_notes_off(&mut self, tick: u64) -> Vec<RemapAction> {
        let keys: Vec<(u8, u8)> = self.active_voices.keys().copied().collect();
        self.active_voices.clear();
        self.active_by_choke.clear();
        keys.into_iter()
            .map(|(channel, note)| RemapAction::NoteOff {
                channel,
                note,
                tick,
                reason: NoteOffReason::ManualPanic,
            })
            .collect()
    }

    pub fn export_note_map(&self) -> BTreeMap<u8, u8> {
        self.profile
            .rules
            .iter()
            .map(|(src, rule)| (*src, rule.target_note))
            .collect()
    }

    pub fn export_choke_groups(&self) -> BTreeMap<u8, BTreeSet<u8>> {
        let mut groups: BTreeMap<u8, BTreeSet<u8>> = BTreeMap::new();
        for rule in self.profile.rules.values() {
            if let Some(group) = rule.choke_group {
                groups.entry(group).or_default().insert(rule.target_note);
            }
        }
        groups
    }
}

pub fn build_gm_drum_profile() -> DrumMapProfile {
    let mut rules = BTreeMap::new();
    let entries: &[(u8, u8, &str, Option<u8>, ChokeMode)] = &[
        (35, 35, "原声底鼓", None, ChokeMode::HardCut),
        (36, 36, "标准底鼓", None, ChokeMode::HardCut),
        (37, 37, "边击", None, ChokeMode::HardCut),
        (38, 38, "原声军鼓", None, ChokeMode::HardCut),
        (39, 39, "拍手", None, ChokeMode::HardCut),
        (40, 40, "电子军鼓", None, ChokeMode::HardCut),
        (41, 41, "低落地通鼓", None, ChokeMode::HardCut),
        (42, 42, "闭镲", Some(1), ChokeMode::HardCut),
        (43, 43, "高落地通鼓", None, ChokeMode::HardCut),
        (44, 44, "踏板踩镲", Some(1), ChokeMode::QuickReleaseMs(12)),
        (45, 45, "低通鼓", None, ChokeMode::HardCut),
        (46, 46, "开镲", Some(1), ChokeMode::QuickReleaseMs(18)),
        (47, 47, "中低通鼓", None, ChokeMode::HardCut),
        (48, 48, "中高通鼓", None, ChokeMode::HardCut),
        (49, 49, "吊镲1", None, ChokeMode::HardCut),
        (50, 50, "高通鼓", None, ChokeMode::HardCut),
        (51, 51, "叮叮镲1", None, ChokeMode::HardCut),
        (71, 71, "短哨", Some(2), ChokeMode::HardCut),
        (72, 72, "长哨", Some(2), ChokeMode::HardCut),
        (73, 73, "短刮葫芦", Some(3), ChokeMode::HardCut),
        (74, 74, "长刮葫芦", Some(3), ChokeMode::HardCut),
        (78, 78, "闷音库伊卡", Some(4), ChokeMode::HardCut),
        (79, 79, "开音库伊卡", Some(4), ChokeMode::HardCut),
    ];

    for (src, dst, label, choke, mode) in entries {
        let rule = match choke {
            Some(group) => NoteMappingRule::with_choke(*src, *dst, label, *group, *mode),
            None => NoteMappingRule::simple(*src, *dst, label),
        };
        rules.insert(*src, rule);
    }

    DrumMapProfile {
        name: "GM标准鼓图".to_owned(),
        standard: DrumMapStandard::Gm,
        default_drum_channel: DEFAULT_DRUM_CHANNEL,
        fallback_unmapped: UnmappedPolicy::PassThrough,
        rules,
        channel_forwards: BTreeMap::new(),
    }
}

pub fn build_xg_drum_profile() -> DrumMapProfile {
    let mut profile = build_gm_drum_profile();
    profile.name = "XG扩展鼓图".to_owned();
    profile.standard = DrumMapStandard::Xg;

    let xg_extras: &[(u8, u8, &str, Option<u8>, ChokeMode)] = &[
        (13, 13, "高音刷军鼓", None, ChokeMode::HardCut),
        (27, 27, "高音Q声", None, ChokeMode::HardCut),
        (28, 28, "拍击声", None, ChokeMode::HardCut),
        (33, 33, "节拍器敲击", None, ChokeMode::HardCut),
        (34, 34, "节拍器铃声", None, ChokeMode::HardCut),
        (80, 80, "闷音三角铁", Some(5), ChokeMode::HardCut),
        (81, 81, "开音三角铁", Some(5), ChokeMode::HardCut),
        (82, 82, "沙锤", None, ChokeMode::HardCut),
        (83, 83, "铃铛串", None, ChokeMode::HardCut),
        (84, 84, "风铃树", None, ChokeMode::HardCut),
        (85, 85, "响板", None, ChokeMode::HardCut),
        (86, 86, "闷音苏多鼓", Some(6), ChokeMode::QuickReleaseMs(15)),
        (87, 87, "开音苏多鼓", Some(6), ChokeMode::QuickReleaseMs(15)),
    ];

    for (src, dst, label, choke, mode) in xg_extras {
        let rule = match choke {
            Some(group) => NoteMappingRule::with_choke(*src, *dst, label, *group, *mode),
            None => NoteMappingRule::simple(*src, *dst, label),
        };
        profile.rules.insert(*src, rule);
    }

    profile
}

pub fn build_custom_profile(
    name: &str,
    default_drum_channel: u8,
    fallback_unmapped: UnmappedPolicy,
) -> Result<DrumMapProfile, RemapError> {
    if name.trim().is_empty() {
        return Err(RemapError::EmptyRuleName);
    }
    validate_channel(default_drum_channel)?;
    if let UnmappedPolicy::RemapTo(note) = fallback_unmapped {
        validate_note(note)?;
    }
    Ok(DrumMapProfile {
        name: name.to_owned(),
        standard: DrumMapStandard::Custom,
        default_drum_channel,
        fallback_unmapped,
        rules: BTreeMap::new(),
        channel_forwards: BTreeMap::new(),
    })
}

fn validate_channel(ch: u8) -> Result<(), RemapError> {
    if ch > MAX_MIDI_CHANNEL {
        return Err(RemapError::InvalidChannel(ch));
    }
    Ok(())
}

fn validate_note(note: u8) -> Result<(), RemapError> {
    if note > MAX_MIDI_VALUE {
        return Err(RemapError::InvalidNote(note));
    }
    Ok(())
}

fn validate_velocity(vel: u8) -> Result<(), RemapError> {
    if vel > MAX_MIDI_VALUE {
        return Err(RemapError::InvalidVelocity(vel));
    }
    Ok(())
}

fn validate_choke_group(group: u8) -> Result<(), RemapError> {
    if group == 0 || group > MAX_CHOKE_GROUP {
        return Err(RemapError::InvalidChokeGroup(group));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
