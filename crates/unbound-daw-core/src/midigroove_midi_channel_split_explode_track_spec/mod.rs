use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn new(value: u8) -> Result<Self, SplitError> {
        if !(1..=16).contains(&value) {
            return Err(SplitError::InvalidChannel(value));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u8 {
        self.0
    }

    pub fn zero_based(self) -> u8 {
        self.0 - 1
    }

    pub fn is_drum_channel(self) -> bool {
        self.0 == 10
    }

    pub fn all_channels() -> Vec<Self> {
        (1..=16).map(Self).collect()
    }
}

impl fmt::Display for MidiChannel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SplitMode {
    ByChannel,
    ByPitch,
    ByChannelThenPitch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommonCcPolicy {
    CopyToAllTracks,
    KeepOnSourceTrack,
    RouteToDedicatedBus,
    Drop,
    CopyToMatchingChannelOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SplitTargetKey {
    Channel(MidiChannel),
    Pitch(u8),
    ChannelPitch { channel: MidiChannel, pitch: u8 },
    CommonControlBus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiEventKind {
    NoteOn { pitch: u8, velocity: u8 },
    NoteOff { pitch: u8, velocity: u8 },
    ControlChange { controller: u8, value: u8 },
    ProgramChange { program: u8 },
    PitchBend { value: i16 },
    ChannelPressure { pressure: u8 },
    PolyAftertouch { pitch: u8, pressure: u8 },
    SystemCommonCc { controller: u8, value: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiEvent {
    pub tick: u64,
    pub channel: MidiChannel,
    pub sequence: u32,
    pub kind: MidiEventKind,
}

impl MidiEvent {
    pub fn validate(&self) -> Result<(), SplitError> {
        match self.kind {
            MidiEventKind::NoteOn { pitch, velocity }
            | MidiEventKind::NoteOff { pitch, velocity } => {
                validate_pitch(pitch)?;
                validate_midi_7bit("力度", velocity)?;
            }
            MidiEventKind::ControlChange { controller, value }
            | MidiEventKind::SystemCommonCc { controller, value } => {
                validate_midi_7bit("控制器编号", controller)?;
                validate_midi_7bit("控制器值", value)?;
            }
            MidiEventKind::ProgramChange { program } => {
                validate_midi_7bit("音色编号", program)?;
            }
            MidiEventKind::PitchBend { value } => {
                if !(-8192..=8191).contains(&value) {
                    return Err(SplitError::InvalidPitchBend(value));
                }
            }
            MidiEventKind::ChannelPressure { pressure } => {
                validate_midi_7bit("通道触后压力", pressure)?;
            }
            MidiEventKind::PolyAftertouch { pitch, pressure } => {
                validate_pitch(pitch)?;
                validate_midi_7bit("复音触后压力", pressure)?;
            }
        }
        Ok(())
    }

    pub fn pitch(&self) -> Option<u8> {
        match self.kind {
            MidiEventKind::NoteOn { pitch, .. }
            | MidiEventKind::NoteOff { pitch, .. }
            | MidiEventKind::PolyAftertouch { pitch, .. } => Some(pitch),
            MidiEventKind::ControlChange { .. }
            | MidiEventKind::ProgramChange { .. }
            | MidiEventKind::PitchBend { .. }
            | MidiEventKind::ChannelPressure { .. }
            | MidiEventKind::SystemCommonCc { .. } => None,
        }
    }

    pub fn controller_number(&self) -> Option<u8> {
        match self.kind {
            MidiEventKind::ControlChange { controller, .. }
            | MidiEventKind::SystemCommonCc { controller, .. } => Some(controller),
            MidiEventKind::NoteOn { .. }
            | MidiEventKind::NoteOff { .. }
            | MidiEventKind::ProgramChange { .. }
            | MidiEventKind::PitchBend { .. }
            | MidiEventKind::ChannelPressure { .. }
            | MidiEventKind::PolyAftertouch { .. } => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MidiClip {
    pub clip_id: String,
    pub clip_name: String,
    pub ppq: u32,
    pub length_ticks: u64,
    pub events: Vec<MidiEvent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitConfig {
    pub mode: SplitMode,
    pub common_cc_policy: CommonCcPolicy,
    pub common_cc_controllers: BTreeSet<u8>,
    pub include_empty_tracks: bool,
    pub selected_channels: Option<BTreeSet<MidiChannel>>,
    pub pitch_filter_range: Option<(u8, u8)>,
    pub preserve_source_clip_name: bool,
    pub max_output_tracks: usize,
    pub deduplicate_replicated_cc: bool,
    pub sort_events_deterministically: bool,
    pub copy_program_change_to_pitch_tracks: bool,
    pub copy_pitch_bend_to_pitch_tracks: bool,
    pub mute_source_after_split: bool,
    pub channel_name_overrides: BTreeMap<MidiChannel, String>,
    pub pitch_name_overrides: BTreeMap<u8, String>,
}

impl Default for SplitConfig {
    fn default() -> Self {
        Self {
            mode: SplitMode::ByChannel,
            common_cc_policy: CommonCcPolicy::CopyToAllTracks,
            common_cc_controllers: default_common_cc_controllers(),
            include_empty_tracks: false,
            selected_channels: None,
            pitch_filter_range: None,
            preserve_source_clip_name: true,
            max_output_tracks: 256,
            deduplicate_replicated_cc: true,
            sort_events_deterministically: true,
            copy_program_change_to_pitch_tracks: true,
            copy_pitch_bend_to_pitch_tracks: true,
            mute_source_after_split: true,
            channel_name_overrides: BTreeMap::new(),
            pitch_name_overrides: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitTrackClip {
    pub track_index: usize,
    pub target_key: SplitTargetKey,
    pub track_name: String,
    pub source_clip_id: String,
    pub events: Vec<MidiEvent>,
    pub note_on_count: usize,
    pub note_off_count: usize,
    pub common_cc_count: usize,
    pub channel_cc_count: usize,
    pub is_common_cc_bus: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SplitStats {
    pub input_event_count: usize,
    pub output_track_count: usize,
    pub output_event_count: usize,
    pub replicated_common_cc_count: usize,
    pub kept_on_source_cc_count: usize,
    pub dropped_cc_count: usize,
    pub filtered_out_event_count: usize,
    pub deduplicated_cc_count: usize,
    pub distinct_channels: usize,
    pub distinct_pitches: usize,
    pub active_note_pairs_preserved: usize,
    pub orphan_note_off_count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitPlan {
    pub source_clip_id: String,
    pub mode: SplitMode,
    pub common_cc_policy: CommonCcPolicy,
    pub tracks: Vec<SplitTrackClip>,
    pub source_residual_events: Vec<MidiEvent>,
    pub mute_source_clip: bool,
    pub stats: SplitStats,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SplitError {
    InvalidChannel(u8),
    InvalidPitch(u8),
    InvalidValue { label: &'static str, value: u8 },
    InvalidPitchBend(i16),
    EmptyClipId,
    InvalidPpq(u32),
    InvalidPitchRange { min: u8, max: u8 },
    InvalidMaxTracks(usize),
    MaxTracksExceeded { actual: usize, limit: usize },
    EmptyChannelFilter,
    EmptyResultNoTracks,
    EventTickOutOfBounds { tick: u64, length_ticks: u64 },
}

impl fmt::Display for SplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "无效的 MIDI 通道编号：{}，有效范围为 1 至 16", ch)
            }
            Self::InvalidPitch(pitch) => {
                write!(f, "无效的 MIDI 音高：{}，有效范围为 0 至 127", pitch)
            }
            Self::InvalidValue { label, value } => {
                write!(f, "无效的{}：{}，有效范围为 0 至 127", label, value)
            }
            Self::InvalidPitchBend(value) => {
                write!(f, "无效的弯音值：{}，有效范围为 -8192 至 8191", value)
            }
            Self::EmptyClipId => write!(f, "源 MIDI 片段标识符不能为空"),
            Self::InvalidPpq(ppq) => write!(f, "无效的每四分音符脉冲数（PPQ）：{}", ppq),
            Self::InvalidPitchRange { min, max } => {
                write!(
                    f,
                    "无效的音高过滤范围：{} 至 {}，需满足 0 <= 最小值 <= 最大值 <= 127",
                    min, max
                )
            }
            Self::InvalidMaxTracks(limit) => {
                write!(f, "最大输出轨数限制必须大于 0，当前为 {}", limit)
            }
            Self::MaxTracksExceeded { actual, limit } => {
                write!(f, "拆分输出轨数 {} 超过上限 {}", actual, limit)
            }
            Self::EmptyChannelFilter => {
                write!(f, "已启用通道过滤，但未选择任何 MIDI 通道")
            }
            Self::EmptyResultNoTracks => {
                write!(f, "拆分后未产生任何有效目标轨")
            }
            Self::EventTickOutOfBounds { tick, length_ticks } => {
                write!(f, "事件时间戳 {} 超出片段长度 {}", tick, length_ticks)
            }
        }
    }
}

impl std::error::Error for SplitError {}

fn validate_pitch(pitch: u8) -> Result<(), SplitError> {
    if pitch > 127 {
        return Err(SplitError::InvalidPitch(pitch));
    }
    Ok(())
}

fn validate_midi_7bit(label: &'static str, value: u8) -> Result<(), SplitError> {
    if value > 127 {
        return Err(SplitError::InvalidValue { label, value });
    }
    Ok(())
}

pub fn default_common_cc_controllers() -> BTreeSet<u8> {
    let mut set = BTreeSet::new();
    for cc in [7_u8, 10, 11, 64, 91, 93, 120, 121, 123] {
        set.insert(cc);
    }
    set
}

pub fn validate_config(config: &SplitConfig) -> Result<(), SplitError> {
    if config.max_output_tracks == 0 {
        return Err(SplitError::InvalidMaxTracks(config.max_output_tracks));
    }
    for &cc in &config.common_cc_controllers {
        validate_midi_7bit("公共控制器编号", cc)?;
    }
    if let Some(ref channels) = config.selected_channels {
        if channels.is_empty() {
            return Err(SplitError::EmptyChannelFilter);
        }
    }
    if let Some((min_pitch, max_pitch)) = config.pitch_filter_range {
        validate_pitch(min_pitch)?;
        validate_pitch(max_pitch)?;
        if min_pitch > max_pitch {
            return Err(SplitError::InvalidPitchRange {
                min: min_pitch,
                max: max_pitch,
            });
        }
    }
    for &pitch in config.pitch_name_overrides.keys() {
        validate_pitch(pitch)?;
    }
    Ok(())
}

pub fn validate_clip(clip: &MidiClip) -> Result<(), SplitError> {
    if clip.clip_id.trim().is_empty() {
        return Err(SplitError::EmptyClipId);
    }
    if clip.ppq == 0 {
        return Err(SplitError::InvalidPpq(clip.ppq));
    }
    for event in &clip.events {
        event.validate()?;
        if event.tick > clip.length_ticks {
            return Err(SplitError::EventTickOutOfBounds {
                tick: event.tick,
                length_ticks: clip.length_ticks,
            });
        }
    }
    Ok(())
}

pub fn is_common_cc(kind: &MidiEventKind, common_controllers: &BTreeSet<u8>) -> bool {
    match kind {
        MidiEventKind::SystemCommonCc { .. } => true,
        MidiEventKind::ControlChange { controller, .. } => common_controllers.contains(controller),
        MidiEventKind::NoteOn { .. }
        | MidiEventKind::NoteOff { .. }
        | MidiEventKind::ProgramChange { .. }
        | MidiEventKind::PitchBend { .. }
        | MidiEventKind::ChannelPressure { .. }
        | MidiEventKind::PolyAftertouch { .. } => false,
    }
}

pub fn format_pitch_name(pitch: u8) -> Result<String, SplitError> {
    validate_pitch(pitch)?;
    let names = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = (i32::from(pitch) / 12) - 1;
    let note_index = usize::from(pitch % 12);
    let note = match names.get(note_index) {
        Some(value) => *value,
        None => "C",
    };
    Ok(format!("{}{}", note, octave))
}

fn channel_display_label(channel: MidiChannel, config: &SplitConfig) -> String {
    if let Some(custom) = config.channel_name_overrides.get(&channel) {
        return custom.clone();
    }
    if channel.is_drum_channel() {
        format!("CH{:02} 鼓组", channel.get())
    } else {
        format!("CH{:02}", channel.get())
    }
}

fn pitch_display_label(pitch: u8, config: &SplitConfig) -> String {
    if let Some(custom) = config.pitch_name_overrides.get(&pitch) {
        return custom.clone();
    }
    match format_pitch_name(pitch) {
        Ok(name) => name,
        Err(_) => format!("P{}", pitch),
    }
}

fn build_track_name(clip_name: &str, key: SplitTargetKey, config: &SplitConfig) -> String {
    let suffix = match key {
        SplitTargetKey::Channel(ch) => channel_display_label(ch, config),
        SplitTargetKey::Pitch(pitch) => pitch_display_label(pitch, config),
        SplitTargetKey::ChannelPitch { channel, pitch } => format!(
            "{} {}",
            channel_display_label(channel, config),
            pitch_display_label(pitch, config)
        ),
        SplitTargetKey::CommonControlBus => String::from("公共控制总线"),
    };
    if config.preserve_source_clip_name && !clip_name.trim().is_empty() {
        format!("{} - {}", clip_name.trim(), suffix)
    } else {
        suffix
    }
}

fn channel_matches_filter(channel: MidiChannel, config: &SplitConfig) -> bool {
    match config.selected_channels {
        Some(ref allowed) => allowed.contains(&channel),
        None => true,
    }
}

fn pitch_matches_filter(pitch: u8, config: &SplitConfig) -> bool {
    match config.pitch_filter_range {
        Some((min_pitch, max_pitch)) => pitch >= min_pitch && pitch <= max_pitch,
        None => true,
    }
}

fn cc_dedup_key(event: &MidiEvent) -> Option<(u64, u8, u8, u8)> {
    match event.kind {
        MidiEventKind::ControlChange { controller, value }
        | MidiEventKind::SystemCommonCc { controller, value } => {
            Some((event.tick, event.channel.get(), controller, value))
        }
        MidiEventKind::NoteOn { .. }
        | MidiEventKind::NoteOff { .. }
        | MidiEventKind::ProgramChange { .. }
        | MidiEventKind::PitchBend { .. }
        | MidiEventKind::ChannelPressure { .. }
        | MidiEventKind::PolyAftertouch { .. } => None,
    }
}

fn sort_events(events: &mut [MidiEvent]) {
    events.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| event_order_rank(&a.kind).cmp(&event_order_rank(&b.kind)))
            .then_with(|| a.channel.cmp(&b.channel))
            .then_with(|| a.sequence.cmp(&b.sequence))
    });
}

fn event_order_rank(kind: &MidiEventKind) -> u8 {
    match kind {
        MidiEventKind::SystemCommonCc { .. } => 0,
        MidiEventKind::ProgramChange { .. } => 1,
        MidiEventKind::ControlChange { .. } => 2,
        MidiEventKind::PitchBend { .. } => 3,
        MidiEventKind::ChannelPressure { .. } => 4,
        MidiEventKind::NoteOff { .. } => 5,
        MidiEventKind::NoteOn { .. } => 6,
        MidiEventKind::PolyAftertouch { .. } => 7,
    }
}

fn push_event_with_dedup(
    target_events: &mut Vec<MidiEvent>,
    seen_cc: &mut BTreeSet<(u64, u8, u8, u8)>,
    event: MidiEvent,
    dedup: bool,
) -> bool {
    if dedup {
        if let Some(key) = cc_dedup_key(&event) {
            if !seen_cc.insert(key) {
                return false;
            }
        }
    }
    target_events.push(event);
    true
}

fn key_matches_channel(key: SplitTargetKey, channel: MidiChannel) -> bool {
    match key {
        SplitTargetKey::Channel(ch) => ch == channel,
        SplitTargetKey::ChannelPitch { channel: ch, .. } => ch == channel,
        SplitTargetKey::Pitch(_) | SplitTargetKey::CommonControlBus => false,
    }
}

fn compute_note_pair_stats(tracks: &[SplitTrackClip]) -> (usize, usize) {
    let mut active_notes: BTreeMap<(usize, u8, u8), usize> = BTreeMap::new();
    let mut paired_count = 0usize;
    let mut orphan_off_count = 0usize;

    for track in tracks {
        for event in &track.events {
            match event.kind {
                MidiEventKind::NoteOn { pitch, velocity } if velocity > 0 => {
                    let key = (track.track_index, event.channel.get(), pitch);
                    let entry = active_notes.entry(key).or_insert(0);
                    *entry += 1;
                }
                MidiEventKind::NoteOn { pitch, .. } | MidiEventKind::NoteOff { pitch, .. } => {
                    let key = (track.track_index, event.channel.get(), pitch);
                    if let Some(count) = active_notes.get_mut(&key) {
                        if *count > 0 {
                            *count -= 1;
                            paired_count += 1;
                        } else {
                            orphan_off_count += 1;
                        }
                    } else {
                        orphan_off_count += 1;
                    }
                }
                MidiEventKind::ControlChange { .. }
                | MidiEventKind::ProgramChange { .. }
                | MidiEventKind::PitchBend { .. }
                | MidiEventKind::ChannelPressure { .. }
                | MidiEventKind::PolyAftertouch { .. }
                | MidiEventKind::SystemCommonCc { .. } => {}
            }
        }
    }

    (paired_count, orphan_off_count)
}

pub fn split_midi_clip(clip: &MidiClip, config: &SplitConfig) -> Result<SplitPlan, SplitError> {
    validate_config(config)?;
    validate_clip(clip)?;

    let mut ordered_events = clip.events.clone();
    if config.sort_events_deterministically {
        sort_events(&mut ordered_events);
    }

    let mut buckets: BTreeMap<SplitTargetKey, Vec<MidiEvent>> = BTreeMap::new();
    let mut dedup_sets: BTreeMap<SplitTargetKey, BTreeSet<(u64, u8, u8, u8)>> = BTreeMap::new();
    let mut common_cc_events: Vec<MidiEvent> = Vec::new();
    let mut shared_channel_meta_events: Vec<MidiEvent> = Vec::new();
    let mut source_residual_events: Vec<MidiEvent> = Vec::new();
    let mut stats = SplitStats {
        input_event_count: clip.events.len(),
        ..SplitStats::default()
    };

    let mut distinct_channels: BTreeSet<MidiChannel> = BTreeSet::new();
    let mut distinct_pitches: BTreeSet<u8> = BTreeSet::new();

    if config.include_empty_tracks {
        match config.mode {
            SplitMode::ByChannel => {
                let channels = match config.selected_channels {
                    Some(ref allowed) => allowed.iter().copied().collect::<Vec<_>>(),
                    None => MidiChannel::all_channels(),
                };
                for ch in channels {
                    buckets.entry(SplitTargetKey::Channel(ch)).or_default();
                    dedup_sets.entry(SplitTargetKey::Channel(ch)).or_default();
                }
            }
            SplitMode::ByPitch => {
                let (min_p, max_p) = match config.pitch_filter_range {
                    Some(range) => range,
                    None => (0, 127),
                };
                for p in min_p..=max_p {
                    buckets.entry(SplitTargetKey::Pitch(p)).or_default();
                    dedup_sets.entry(SplitTargetKey::Pitch(p)).or_default();
                }
            }
            SplitMode::ByChannelThenPitch => {}
        }
    }

    for event in ordered_events {
        if is_common_cc(&event.kind, &config.common_cc_controllers) {
            if !matches!(event.kind, MidiEventKind::SystemCommonCc { .. })
                && !channel_matches_filter(event.channel, config)
            {
                stats.filtered_out_event_count += 1;
                continue;
            }
            common_cc_events.push(event);
            continue;
        }

        if !channel_matches_filter(event.channel, config) {
            stats.filtered_out_event_count += 1;
            continue;
        }

        if let Some(pitch) = event.pitch() {
            if !pitch_matches_filter(pitch, config) {
                stats.filtered_out_event_count += 1;
                continue;
            }
            distinct_channels.insert(event.channel);
            distinct_pitches.insert(pitch);
            let target = match config.mode {
                SplitMode::ByChannel => SplitTargetKey::Channel(event.channel),
                SplitMode::ByPitch => SplitTargetKey::Pitch(pitch),
                SplitMode::ByChannelThenPitch => SplitTargetKey::ChannelPitch {
                    channel: event.channel,
                    pitch,
                },
            };
            let list = buckets.entry(target).or_default();
            let seen = dedup_sets.entry(target).or_default();
            if !push_event_with_dedup(list, seen, event, false) {
                stats.deduplicated_cc_count += 1;
            }
            continue;
        }

        distinct_channels.insert(event.channel);
        match config.mode {
            SplitMode::ByChannel => {
                let target = SplitTargetKey::Channel(event.channel);
                let list = buckets.entry(target).or_default();
                let seen = dedup_sets.entry(target).or_default();
                if !push_event_with_dedup(list, seen, event, config.deduplicate_replicated_cc) {
                    stats.deduplicated_cc_count += 1;
                }
            }
            SplitMode::ByPitch | SplitMode::ByChannelThenPitch => {
                let should_copy = match event.kind {
                    MidiEventKind::ProgramChange { .. } => {
                        config.copy_program_change_to_pitch_tracks
                    }
                    MidiEventKind::PitchBend { .. } => config.copy_pitch_bend_to_pitch_tracks,
                    MidiEventKind::ControlChange { .. } | MidiEventKind::ChannelPressure { .. } => {
                        true
                    }
                    MidiEventKind::NoteOn { .. }
                    | MidiEventKind::NoteOff { .. }
                    | MidiEventKind::PolyAftertouch { .. }
                    | MidiEventKind::SystemCommonCc { .. } => false,
                };
                if should_copy {
                    shared_channel_meta_events.push(event);
                } else {
                    source_residual_events.push(event);
                }
            }
        }
    }

    let primary_keys: Vec<SplitTargetKey> = buckets.keys().copied().collect();

    for meta_event in shared_channel_meta_events {
        let mut routed = false;
        for &key in &primary_keys {
            let matches = match config.mode {
                SplitMode::ByPitch => true,
                SplitMode::ByChannelThenPitch => key_matches_channel(key, meta_event.channel),
                SplitMode::ByChannel => key_matches_channel(key, meta_event.channel),
            };
            if matches {
                let list = buckets.entry(key).or_default();
                let seen = dedup_sets.entry(key).or_default();
                if push_event_with_dedup(list, seen, meta_event, config.deduplicate_replicated_cc) {
                    routed = true;
                } else {
                    stats.deduplicated_cc_count += 1;
                    routed = true;
                }
            }
        }
        if !routed {
            source_residual_events.push(meta_event);
        }
    }

    for cc_event in common_cc_events {
        match config.common_cc_policy {
            CommonCcPolicy::CopyToAllTracks => {
                if primary_keys.is_empty() {
                    source_residual_events.push(cc_event);
                    stats.kept_on_source_cc_count += 1;
                } else {
                    let mut copies = 0usize;
                    for &key in &primary_keys {
                        let list = buckets.entry(key).or_default();
                        let seen = dedup_sets.entry(key).or_default();
                        if push_event_with_dedup(
                            list,
                            seen,
                            cc_event,
                            config.deduplicate_replicated_cc,
                        ) {
                            copies += 1;
                        } else {
                            stats.deduplicated_cc_count += 1;
                        }
                    }
                    stats.replicated_common_cc_count += copies;
                }
            }
            CommonCcPolicy::KeepOnSourceTrack => {
                source_residual_events.push(cc_event);
                stats.kept_on_source_cc_count += 1;
            }
            CommonCcPolicy::RouteToDedicatedBus => {
                let bus_key = SplitTargetKey::CommonControlBus;
                let list = buckets.entry(bus_key).or_default();
                let seen = dedup_sets.entry(bus_key).or_default();
                if push_event_with_dedup(list, seen, cc_event, config.deduplicate_replicated_cc) {
                    stats.replicated_common_cc_count += 1;
                } else {
                    stats.deduplicated_cc_count += 1;
                }
            }
            CommonCcPolicy::Drop => {
                stats.dropped_cc_count += 1;
            }
            CommonCcPolicy::CopyToMatchingChannelOnly => {
                if matches!(cc_event.kind, MidiEventKind::SystemCommonCc { .. }) {
                    let bus_key = SplitTargetKey::CommonControlBus;
                    let list = buckets.entry(bus_key).or_default();
                    let seen = dedup_sets.entry(bus_key).or_default();
                    if push_event_with_dedup(list, seen, cc_event, config.deduplicate_replicated_cc)
                    {
                        stats.replicated_common_cc_count += 1;
                    } else {
                        stats.deduplicated_cc_count += 1;
                    }
                } else {
                    let mut matched_any = false;
                    for &key in &primary_keys {
                        let matches = match key {
                            SplitTargetKey::Channel(_) | SplitTargetKey::ChannelPitch { .. } => {
                                key_matches_channel(key, cc_event.channel)
                            }
                            SplitTargetKey::Pitch(_) => false,
                            SplitTargetKey::CommonControlBus => false,
                        };
                        if matches {
                            let list = buckets.entry(key).or_default();
                            let seen = dedup_sets.entry(key).or_default();
                            if push_event_with_dedup(
                                list,
                                seen,
                                cc_event,
                                config.deduplicate_replicated_cc,
                            ) {
                                stats.replicated_common_cc_count += 1;
                            } else {
                                stats.deduplicated_cc_count += 1;
                            }
                            matched_any = true;
                        }
                    }
                    if !matched_any {
                        source_residual_events.push(cc_event);
                        stats.kept_on_source_cc_count += 1;
                    }
                }
            }
        }
    }

    if buckets.is_empty() {
        return Err(SplitError::EmptyResultNoTracks);
    }

    if buckets.len() > config.max_output_tracks {
        return Err(SplitError::MaxTracksExceeded {
            actual: buckets.len(),
            limit: config.max_output_tracks,
        });
    }

    let mut tracks = Vec::with_capacity(buckets.len());
    let mut total_output_events = 0usize;

    for (idx, (key, mut events)) in buckets.into_iter().enumerate() {
        if config.sort_events_deterministically {
            sort_events(&mut events);
        }
        let mut note_on_count = 0usize;
        let mut note_off_count = 0usize;
        let mut common_cc_count = 0usize;
        let mut channel_cc_count = 0usize;

        for event in &events {
            match event.kind {
                MidiEventKind::NoteOn { velocity, .. } if velocity > 0 => note_on_count += 1,
                MidiEventKind::NoteOn { .. } | MidiEventKind::NoteOff { .. } => {
                    note_off_count += 1;
                }
                MidiEventKind::ControlChange { .. } | MidiEventKind::SystemCommonCc { .. } => {
                    if is_common_cc(&event.kind, &config.common_cc_controllers) {
                        common_cc_count += 1;
                    } else {
                        channel_cc_count += 1;
                    }
                }
                MidiEventKind::ProgramChange { .. }
                | MidiEventKind::PitchBend { .. }
                | MidiEventKind::ChannelPressure { .. }
                | MidiEventKind::PolyAftertouch { .. } => {}
            }
        }

        total_output_events += events.len();
        tracks.push(SplitTrackClip {
            track_index: idx,
            target_key: key,
            track_name: build_track_name(&clip.clip_name, key, config),
            source_clip_id: clip.clip_id.clone(),
            events,
            note_on_count,
            note_off_count,
            common_cc_count,
            channel_cc_count,
            is_common_cc_bus: key == SplitTargetKey::CommonControlBus,
        });
    }

    if config.sort_events_deterministically {
        sort_events(&mut source_residual_events);
    }

    let (active_note_pairs_preserved, orphan_note_off_count) = compute_note_pair_stats(&tracks);
    stats.output_track_count = tracks.len();
    stats.output_event_count = total_output_events;
    stats.distinct_channels = distinct_channels.len();
    stats.distinct_pitches = distinct_pitches.len();
    stats.active_note_pairs_preserved = active_note_pairs_preserved;
    stats.orphan_note_off_count = orphan_note_off_count;

    Ok(SplitPlan {
        source_clip_id: clip.clip_id.clone(),
        mode: config.mode,
        common_cc_policy: config.common_cc_policy,
        tracks,
        source_residual_events,
        mute_source_clip: config.mute_source_after_split,
        stats,
    })
}

pub fn merge_split_plan_events(plan: &SplitPlan) -> Vec<MidiEvent> {
    let mut merged = Vec::new();
    for track in &plan.tracks {
        merged.extend(track.events.iter().copied());
    }
    merged.extend(plan.source_residual_events.iter().copied());
    sort_events(&mut merged);
    merged
}

pub fn verify_note_integrity(clip: &MidiClip, plan: &SplitPlan) -> Result<usize, SplitError> {
    validate_clip(clip)?;
    let source_note_on = clip
        .events
        .iter()
        .filter(|e| matches!(e.kind, MidiEventKind::NoteOn { velocity, .. } if velocity > 0))
        .count();
    let split_note_on: usize = plan.tracks.iter().map(|t| t.note_on_count).sum();
    if source_note_on != split_note_on {
        return Err(SplitError::EmptyResultNoTracks);
    }
    Ok(split_note_on)
}

#[cfg(test)]
mod tests;
