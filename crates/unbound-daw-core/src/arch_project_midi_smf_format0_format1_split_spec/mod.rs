use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmfFormat {
    Format0,
    Format1,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmpteFps {
    Fps24,
    Fps25,
    Fps29Drop,
    Fps30,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimeDivision {
    TicksPerQuarter(u16),
    Smpte {
        frames_per_second: SmpteFps,
        ticks_per_frame: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmfHeader {
    pub format: SmfFormat,
    pub track_count: u16,
    pub division: TimeDivision,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelEventKind {
    NoteOff { key: u8, velocity: u8 },
    NoteOn { key: u8, velocity: u8 },
    PolyPressure { key: u8, pressure: u8 },
    ControlChange { controller: u8, value: u8 },
    ProgramChange { program: u8 },
    ChannelPressure { pressure: u8 },
    PitchBend { value: i16 },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum MetaEventKind {
    SequenceNumber(u16),
    Text(String),
    Copyright(String),
    TrackName(String),
    InstrumentName(String),
    Lyric(String),
    Marker(String),
    CuePoint(String),
    ChannelPrefix(u8),
    MidiPort(u8),
    EndOfTrack,
    SetTempo {
        micros_per_quarter: u32,
    },
    SmpteOffset {
        hour: u8,
        minute: u8,
        second: u8,
        frame: u8,
        subframe: u8,
    },
    TimeSignature {
        numerator: u8,
        denominator_power: u8,
        clocks_per_tick: u8,
        thirty_seconds_per_quarter: u8,
    },
    KeySignature {
        sharps_flats: i8,
        is_minor: bool,
    },
    SequencerSpecific(Vec<u8>),
    Unknown {
        meta_type: u8,
        data: Vec<u8>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MetaOwnership {
    ConductorGlobal,
    TrackLocal,
    TrackTerminator,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmfEventPayload {
    Channel { channel: u8, kind: ChannelEventKind },
    Meta(MetaEventKind),
    SysEx(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfEvent {
    pub tick: u64,
    pub order: u64,
    pub payload: SmfEventPayload,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfTrack {
    pub index: u16,
    pub name: Option<String>,
    pub events: Vec<SmfEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfDocument {
    pub header: SmfHeader,
    pub tracks: Vec<SmfTrack>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitPolicy {
    pub conductor_track_zero: bool,
    pub route_sysex_to_conductor: bool,
    pub preserve_empty_conductor: bool,
    pub default_track_name_prefix: String,
    pub drop_duplicate_end_of_track: bool,
    pub channel_port_map: BTreeMap<u8, u8>,
    pub sort_events_deterministically: bool,
    pub strict_channel_range: bool,
}

impl Default for SplitPolicy {
    fn default() -> Self {
        Self {
            conductor_track_zero: true,
            route_sysex_to_conductor: true,
            preserve_empty_conductor: true,
            default_track_name_prefix: String::from("通道"),
            drop_duplicate_end_of_track: true,
            channel_port_map: BTreeMap::new(),
            sort_events_deterministically: true,
            strict_channel_range: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergePolicy {
    pub preserve_conductor_meta: bool,
    pub deduplicate_conductor_meta: bool,
    pub preserve_track_names_as_text: bool,
    pub preserve_sysex: bool,
    pub keep_channel_prefix: bool,
    pub strict_format1_conductor_first: bool,
}

impl Default for MergePolicy {
    fn default() -> Self {
        Self {
            preserve_conductor_meta: true,
            deduplicate_conductor_meta: true,
            preserve_track_names_as_text: true,
            preserve_sysex: true,
            keep_channel_prefix: false,
            strict_format1_conductor_first: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelRoutingRule {
    pub source_channel: u8,
    pub target_channel: u8,
    pub target_track: Option<u16>,
    pub port_override: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetaConflictStrategy {
    KeepFirst,
    KeepLast,
    RejectConflict,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitReport {
    pub source_format: SmfFormat,
    pub output_track_count: u16,
    pub conductor_event_count: usize,
    pub channel_event_counts: BTreeMap<u8, usize>,
    pub sysex_event_count: usize,
    pub channels_present: BTreeSet<u8>,
    pub routed_meta_local_count: usize,
    pub dropped_duplicate_eot_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeReport {
    pub source_track_count: u16,
    pub total_output_events: usize,
    pub conductor_meta_kept: usize,
    pub conductor_meta_deduplicated: usize,
    pub track_names_converted: usize,
    pub sysex_events_kept: usize,
    pub channels_present: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaOwnershipAudit {
    pub conductor_events: usize,
    pub local_events: usize,
    pub terminator_events: usize,
    pub misplaced_conductor_events: usize,
    pub resolved_global_meta: BTreeMap<u64, Vec<MetaEventKind>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundtripParityReport {
    pub original_channel_events: usize,
    pub roundtripped_channel_events: usize,
    pub original_sysex_events: usize,
    pub roundtripped_sysex_events: usize,
    pub is_matched: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmfSplitError {
    InvalidTrackCount {
        format: SmfFormat,
        header_count: u16,
        actual_count: usize,
    },
    Format0RequiresSingleTrack {
        track_count: usize,
    },
    Format1RequiresAtLeastOneTrack,
    InvalidTimeDivision {
        reason: String,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidMidiDataByte {
        field: String,
        value: u8,
    },
    InvalidPitchBend {
        value: i16,
    },
    InvalidTempo {
        micros_per_quarter: u32,
    },
    InvalidKeySignature {
        sharps_flats: i8,
    },
    InvalidSmpteOffset {
        field: String,
        value: u8,
    },
    ExpectedFormat0 {
        actual: SmfFormat,
    },
    ExpectedFormat1 {
        actual: SmfFormat,
    },
    MissingEndOfTrack {
        track_index: u16,
    },
    DuplicateRoutingSource {
        channel: u8,
    },
    InvalidTargetTrack {
        track_index: u16,
    },
    MetaConflict {
        tick: u64,
        meta_label: String,
    },
    MisplacedConductorMeta {
        track_index: u16,
        tick: u64,
        meta_label: String,
    },
    TrackCountOverflow,
}

impl fmt::Display for SmfSplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTrackCount {
                format,
                header_count,
                actual_count,
            } => write!(
                f,
                "音轨数量与文件头不一致：格式 {:?} 头声明 {} 轨，实际包含 {} 轨",
                format, header_count, actual_count
            ),
            Self::Format0RequiresSingleTrack { track_count } => write!(
                f,
                "SMF Format 0 文件只能包含 1 条音轨，当前为 {} 条",
                track_count
            ),
            Self::Format1RequiresAtLeastOneTrack => {
                write!(f, "SMF Format 1 文件至少需要包含 1 条音轨")
            }
            Self::InvalidTimeDivision { reason } => {
                write!(f, "非法时间分辨率定义：{}", reason)
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号越界：{}，合法范围为 0..=15", channel)
            }
            Self::InvalidMidiDataByte { field, value } => {
                write!(
                    f,
                    "MIDI 数据字节越界：{}={}，合法范围为 0..=127",
                    field, value
                )
            }
            Self::InvalidPitchBend { value } => {
                write!(f, "弯音数值越界：{}，合法范围为 -8192..=8191", value)
            }
            Self::InvalidTempo { micros_per_quarter } => {
                write!(
                    f,
                    "速度元事件值非法：{}，合法范围为 1..=16777215",
                    micros_per_quarter
                )
            }
            Self::InvalidKeySignature { sharps_flats } => {
                write!(f, "调号升降号数量越界：{}，合法范围为 -7..=7", sharps_flats)
            }
            Self::InvalidSmpteOffset { field, value } => {
                write!(f, "SMPTE 偏移字段非法：{}={}", field, value)
            }
            Self::ExpectedFormat0 { actual } => {
                write!(f, "当前操作仅支持 SMF Format 0，实际格式为 {:?}", actual)
            }
            Self::ExpectedFormat1 { actual } => {
                write!(f, "当前操作仅支持 SMF Format 1，实际格式为 {:?}", actual)
            }
            Self::MissingEndOfTrack { track_index } => {
                write!(f, "音轨 {} 缺少必需的音轨结束元事件", track_index)
            }
            Self::DuplicateRoutingSource { channel } => {
                write!(f, "通道分流规则存在重复的源通道：{}", channel)
            }
            Self::InvalidTargetTrack { track_index } => {
                write!(f, "目标音轨编号超出范围：{}", track_index)
            }
            Self::MetaConflict { tick, meta_label } => {
                write!(f, "在时刻 {} 检测到全局元事件冲突：{}", tick, meta_label)
            }
            Self::MisplacedConductorMeta {
                track_index,
                tick,
                meta_label,
            } => write!(
                f,
                "在非指挥轨 {} 的时刻 {} 检测到全局元事件：{}",
                track_index, tick, meta_label
            ),
            Self::TrackCountOverflow => write!(f, "拆分后的音轨数量超过 u16 最大上限"),
        }
    }
}

impl std::error::Error for SmfSplitError {}

pub fn classify_meta_ownership(kind: &MetaEventKind) -> MetaOwnership {
    match kind {
        MetaEventKind::SequenceNumber(_)
        | MetaEventKind::Copyright(_)
        | MetaEventKind::Marker(_)
        | MetaEventKind::CuePoint(_)
        | MetaEventKind::SetTempo { .. }
        | MetaEventKind::SmpteOffset { .. }
        | MetaEventKind::TimeSignature { .. }
        | MetaEventKind::KeySignature { .. } => MetaOwnership::ConductorGlobal,
        MetaEventKind::EndOfTrack => MetaOwnership::TrackTerminator,
        MetaEventKind::Text(_)
        | MetaEventKind::TrackName(_)
        | MetaEventKind::InstrumentName(_)
        | MetaEventKind::Lyric(_)
        | MetaEventKind::ChannelPrefix(_)
        | MetaEventKind::MidiPort(_)
        | MetaEventKind::SequencerSpecific(_)
        | MetaEventKind::Unknown { .. } => MetaOwnership::TrackLocal,
    }
}

fn meta_kind_label(kind: &MetaEventKind) -> &'static str {
    match kind {
        MetaEventKind::SequenceNumber(_) => "序列号",
        MetaEventKind::Text(_) => "文本",
        MetaEventKind::Copyright(_) => "版权",
        MetaEventKind::TrackName(_) => "音轨名称",
        MetaEventKind::InstrumentName(_) => "乐器名称",
        MetaEventKind::Lyric(_) => "歌词",
        MetaEventKind::Marker(_) => "标记",
        MetaEventKind::CuePoint(_) => "提示点",
        MetaEventKind::ChannelPrefix(_) => "通道前缀",
        MetaEventKind::MidiPort(_) => "MIDI端口",
        MetaEventKind::EndOfTrack => "音轨结束",
        MetaEventKind::SetTempo { .. } => "速度",
        MetaEventKind::SmpteOffset { .. } => "SMPTE偏移",
        MetaEventKind::TimeSignature { .. } => "拍号",
        MetaEventKind::KeySignature { .. } => "调号",
        MetaEventKind::SequencerSpecific(_) => "音序器私有",
        MetaEventKind::Unknown { .. } => "未知元事件",
    }
}

fn meta_slot_key(kind: &MetaEventKind) -> u8 {
    match kind {
        MetaEventKind::SequenceNumber(_) => 0,
        MetaEventKind::Copyright(_) => 2,
        MetaEventKind::Marker(_) => 6,
        MetaEventKind::CuePoint(_) => 7,
        MetaEventKind::SetTempo { .. } => 81,
        MetaEventKind::SmpteOffset { .. } => 84,
        MetaEventKind::TimeSignature { .. } => 88,
        MetaEventKind::KeySignature { .. } => 89,
        _ => 255,
    }
}

fn validate_data_byte(field: &str, value: u8) -> Result<(), SmfSplitError> {
    if value > 127 {
        return Err(SmfSplitError::InvalidMidiDataByte {
            field: String::from(field),
            value,
        });
    }
    Ok(())
}

fn validate_event(event: &SmfEvent) -> Result<(), SmfSplitError> {
    match &event.payload {
        SmfEventPayload::Channel { channel, kind } => {
            if *channel > 15 {
                return Err(SmfSplitError::InvalidChannel { channel: *channel });
            }
            match kind {
                ChannelEventKind::NoteOff { key, velocity } => {
                    validate_data_byte("音符音高", *key)?;
                    validate_data_byte("离键力度", *velocity)?;
                }
                ChannelEventKind::NoteOn { key, velocity } => {
                    validate_data_byte("音符音高", *key)?;
                    validate_data_byte("按键力度", *velocity)?;
                }
                ChannelEventKind::PolyPressure { key, pressure } => {
                    validate_data_byte("复音触后音高", *key)?;
                    validate_data_byte("复音触后力度", *pressure)?;
                }
                ChannelEventKind::ControlChange { controller, value } => {
                    validate_data_byte("控制器编号", *controller)?;
                    validate_data_byte("控制器值", *value)?;
                }
                ChannelEventKind::ProgramChange { program } => {
                    validate_data_byte("音色编号", *program)?;
                }
                ChannelEventKind::ChannelPressure { pressure } => {
                    validate_data_byte("通道触后力度", *pressure)?;
                }
                ChannelEventKind::PitchBend { value } => {
                    if *value < -8192 || *value > 8191 {
                        return Err(SmfSplitError::InvalidPitchBend { value: *value });
                    }
                }
            }
        }
        SmfEventPayload::Meta(meta) => match meta {
            MetaEventKind::ChannelPrefix(channel) => {
                if *channel > 15 {
                    return Err(SmfSplitError::InvalidChannel { channel: *channel });
                }
            }
            MetaEventKind::MidiPort(port) => {
                validate_data_byte("MIDI端口", *port)?;
            }
            MetaEventKind::SetTempo { micros_per_quarter } => {
                if *micros_per_quarter == 0 || *micros_per_quarter > 16_777_215 {
                    return Err(SmfSplitError::InvalidTempo {
                        micros_per_quarter: *micros_per_quarter,
                    });
                }
            }
            MetaEventKind::KeySignature { sharps_flats, .. } => {
                if *sharps_flats < -7 || *sharps_flats > 7 {
                    return Err(SmfSplitError::InvalidKeySignature {
                        sharps_flats: *sharps_flats,
                    });
                }
            }
            MetaEventKind::SmpteOffset {
                hour,
                minute,
                second,
                frame,
                subframe,
            } => {
                if *hour > 23 {
                    return Err(SmfSplitError::InvalidSmpteOffset {
                        field: String::from("小时"),
                        value: *hour,
                    });
                }
                if *minute > 59 {
                    return Err(SmfSplitError::InvalidSmpteOffset {
                        field: String::from("分钟"),
                        value: *minute,
                    });
                }
                if *second > 59 {
                    return Err(SmfSplitError::InvalidSmpteOffset {
                        field: String::from("秒"),
                        value: *second,
                    });
                }
                if *frame > 29 {
                    return Err(SmfSplitError::InvalidSmpteOffset {
                        field: String::from("帧"),
                        value: *frame,
                    });
                }
                if *subframe > 99 {
                    return Err(SmfSplitError::InvalidSmpteOffset {
                        field: String::from("子帧"),
                        value: *subframe,
                    });
                }
            }
            _ => {}
        },
        SmfEventPayload::SysEx(_) => {}
    }
    Ok(())
}

pub fn validate_document(doc: &SmfDocument) -> Result<(), SmfSplitError> {
    match doc.header.division {
        TimeDivision::TicksPerQuarter(ppq) => {
            if ppq == 0 || ppq > 32_767 {
                return Err(SmfSplitError::InvalidTimeDivision {
                    reason: String::from("四分音符 tick 数必须在 1..=32767 范围内"),
                });
            }
        }
        TimeDivision::Smpte {
            ticks_per_frame, ..
        } => {
            if ticks_per_frame == 0 {
                return Err(SmfSplitError::InvalidTimeDivision {
                    reason: String::from("SMPTE 每帧 tick 数不能为 0"),
                });
            }
        }
    }

    if usize::from(doc.header.track_count) != doc.tracks.len() {
        return Err(SmfSplitError::InvalidTrackCount {
            format: doc.header.format,
            header_count: doc.header.track_count,
            actual_count: doc.tracks.len(),
        });
    }

    match doc.header.format {
        SmfFormat::Format0 => {
            if doc.tracks.len() != 1 {
                return Err(SmfSplitError::Format0RequiresSingleTrack {
                    track_count: doc.tracks.len(),
                });
            }
        }
        SmfFormat::Format1 => {
            if doc.tracks.is_empty() {
                return Err(SmfSplitError::Format1RequiresAtLeastOneTrack);
            }
        }
    }

    for track in &doc.tracks {
        for event in &track.events {
            validate_event(event)?;
        }
    }

    Ok(())
}

fn event_sort_priority(payload: &SmfEventPayload) -> u8 {
    match payload {
        SmfEventPayload::Meta(MetaEventKind::EndOfTrack) => 4,
        SmfEventPayload::Meta(meta) => match classify_meta_ownership(meta) {
            MetaOwnership::ConductorGlobal => 0,
            MetaOwnership::TrackLocal => 1,
            MetaOwnership::TrackTerminator => 4,
        },
        SmfEventPayload::SysEx(_) => 2,
        SmfEventPayload::Channel { .. } => 3,
    }
}

fn sort_events_in_place(events: &mut [SmfEvent]) {
    events.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| event_sort_priority(&a.payload).cmp(&event_sort_priority(&b.payload)))
            .then_with(|| a.order.cmp(&b.order))
    });
}

fn ensure_end_of_track(events: &mut Vec<SmfEvent>, drop_duplicates: bool) -> usize {
    let mut dropped = 0usize;
    let mut max_tick = 0u64;
    let mut max_order = 0u64;
    for ev in events.iter() {
        if ev.tick > max_tick {
            max_tick = ev.tick;
        }
        if ev.order > max_order {
            max_order = ev.order;
        }
    }

    if drop_duplicates {
        let mut kept = Vec::with_capacity(events.len());
        let mut seen_eot = false;
        for ev in events.drain(..) {
            if matches!(ev.payload, SmfEventPayload::Meta(MetaEventKind::EndOfTrack)) {
                if seen_eot {
                    dropped = dropped.saturating_add(1);
                } else {
                    seen_eot = true;
                }
            } else {
                kept.push(ev);
            }
        }
        *events = kept;
        events.push(SmfEvent {
            tick: max_tick,
            order: max_order.saturating_add(1),
            payload: SmfEventPayload::Meta(MetaEventKind::EndOfTrack),
        });
    } else {
        let has_eot = events
            .iter()
            .any(|ev| matches!(ev.payload, SmfEventPayload::Meta(MetaEventKind::EndOfTrack)));
        if !has_eot {
            events.push(SmfEvent {
                tick: max_tick,
                order: max_order.saturating_add(1),
                payload: SmfEventPayload::Meta(MetaEventKind::EndOfTrack),
            });
        }
    }

    dropped
}

pub fn split_format0_to_format1(
    doc: &SmfDocument,
    policy: &SplitPolicy,
) -> Result<(SmfDocument, SplitReport), SmfSplitError> {
    validate_document(doc)?;
    if doc.header.format != SmfFormat::Format0 {
        return Err(SmfSplitError::ExpectedFormat0 {
            actual: doc.header.format,
        });
    }

    for (channel, port) in &policy.channel_port_map {
        if *channel > 15 {
            return Err(SmfSplitError::InvalidChannel { channel: *channel });
        }
        validate_data_byte("通道端口映射", *port)?;
    }

    let source_track = &doc.tracks[0];
    let mut conductor_events = Vec::new();
    let mut channel_buckets: BTreeMap<u8, Vec<SmfEvent>> = BTreeMap::new();
    let mut channel_event_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut channels_present: BTreeSet<u8> = BTreeSet::new();
    let mut active_prefix_channel: Option<u8> = None;
    let mut sysex_event_count = 0usize;
    let mut routed_meta_local_count = 0usize;
    let mut dropped_duplicate_eot_count = 0usize;
    let mut source_track_name: Option<String> = source_track.name.clone();

    for ev in &source_track.events {
        match &ev.payload {
            SmfEventPayload::Channel { channel, .. } => {
                if policy.strict_channel_range && *channel > 15 {
                    return Err(SmfSplitError::InvalidChannel { channel: *channel });
                }
                channels_present.insert(*channel);
                let count = channel_event_counts.entry(*channel).or_insert(0);
                *count = count.saturating_add(1);
                channel_buckets
                    .entry(*channel)
                    .or_default()
                    .push(ev.clone());
            }
            SmfEventPayload::Meta(meta) => match classify_meta_ownership(meta) {
                MetaOwnership::ConductorGlobal => {
                    conductor_events.push(ev.clone());
                }
                MetaOwnership::TrackTerminator => {
                    conductor_events.push(ev.clone());
                }
                MetaOwnership::TrackLocal => match meta {
                    MetaEventKind::ChannelPrefix(ch) => {
                        active_prefix_channel = Some(*ch);
                        channel_buckets.entry(*ch).or_default().push(ev.clone());
                        routed_meta_local_count = routed_meta_local_count.saturating_add(1);
                    }
                    MetaEventKind::TrackName(name) => {
                        if source_track_name.is_none() {
                            source_track_name = Some(name.clone());
                        }
                        if let Some(ch) = active_prefix_channel {
                            channel_buckets.entry(ch).or_default().push(ev.clone());
                            routed_meta_local_count = routed_meta_local_count.saturating_add(1);
                        } else {
                            conductor_events.push(ev.clone());
                        }
                    }
                    _ => {
                        if let Some(ch) = active_prefix_channel {
                            channel_buckets.entry(ch).or_default().push(ev.clone());
                            routed_meta_local_count = routed_meta_local_count.saturating_add(1);
                        } else {
                            conductor_events.push(ev.clone());
                        }
                    }
                },
            },
            SmfEventPayload::SysEx(_) => {
                sysex_event_count = sysex_event_count.saturating_add(1);
                if policy.route_sysex_to_conductor {
                    conductor_events.push(ev.clone());
                } else if let Some(ch) = active_prefix_channel {
                    channel_buckets.entry(ch).or_default().push(ev.clone());
                } else {
                    conductor_events.push(ev.clone());
                }
            }
        }
    }

    let mut output_tracks: Vec<SmfTrack> = Vec::new();
    let has_non_terminator_conductor = conductor_events
        .iter()
        .any(|ev| !matches!(ev.payload, SmfEventPayload::Meta(MetaEventKind::EndOfTrack)));

    if policy.conductor_track_zero
        || policy.preserve_empty_conductor
        || has_non_terminator_conductor
        || channel_buckets.is_empty()
    {
        dropped_duplicate_eot_count = dropped_duplicate_eot_count.saturating_add(
            ensure_end_of_track(&mut conductor_events, policy.drop_duplicate_end_of_track),
        );
        if policy.sort_events_deterministically {
            sort_events_in_place(&mut conductor_events);
        }
        output_tracks.push(SmfTrack {
            index: 0,
            name: source_track_name,
            events: conductor_events,
        });
    }

    let conductor_event_count = output_tracks.first().map_or(0, |track| track.events.len());

    for (channel, mut events) in channel_buckets {
        let next_index_usize = output_tracks.len();
        let next_index =
            u16::try_from(next_index_usize).map_err(|_| SmfSplitError::TrackCountOverflow)?;
        if let Some(port) = policy.channel_port_map.get(&channel) {
            events.push(SmfEvent {
                tick: 0,
                order: 0,
                payload: SmfEventPayload::Meta(MetaEventKind::MidiPort(*port)),
            });
        }
        let track_name = format!("{} {}", policy.default_track_name_prefix, channel);
        let has_track_name = events.iter().any(|ev| {
            matches!(
                ev.payload,
                SmfEventPayload::Meta(MetaEventKind::TrackName(_))
            )
        });
        if !has_track_name {
            events.push(SmfEvent {
                tick: 0,
                order: 0,
                payload: SmfEventPayload::Meta(MetaEventKind::TrackName(track_name.clone())),
            });
        }
        dropped_duplicate_eot_count = dropped_duplicate_eot_count.saturating_add(
            ensure_end_of_track(&mut events, policy.drop_duplicate_end_of_track),
        );
        if policy.sort_events_deterministically {
            sort_events_in_place(&mut events);
        }
        output_tracks.push(SmfTrack {
            index: next_index,
            name: Some(track_name),
            events,
        });
    }

    let output_track_count =
        u16::try_from(output_tracks.len()).map_err(|_| SmfSplitError::TrackCountOverflow)?;

    let report = SplitReport {
        source_format: SmfFormat::Format0,
        output_track_count,
        conductor_event_count,
        channel_event_counts,
        sysex_event_count,
        channels_present,
        routed_meta_local_count,
        dropped_duplicate_eot_count,
    };

    let output_doc = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Format1,
            track_count: output_track_count,
            division: doc.header.division,
        },
        tracks: output_tracks,
    };

    Ok((output_doc, report))
}

pub fn merge_format1_to_format0(
    doc: &SmfDocument,
    policy: &MergePolicy,
) -> Result<(SmfDocument, MergeReport), SmfSplitError> {
    validate_document(doc)?;
    if doc.header.format != SmfFormat::Format1 {
        return Err(SmfSplitError::ExpectedFormat1 {
            actual: doc.header.format,
        });
    }

    let mut merged_events: Vec<SmfEvent> = Vec::new();
    let mut seen_global_slots: BTreeSet<(u64, u8)> = BTreeSet::new();
    let mut conductor_meta_kept = 0usize;
    let mut conductor_meta_deduplicated = 0usize;
    let mut track_names_converted = 0usize;
    let mut sysex_events_kept = 0usize;
    let mut channels_present: BTreeSet<u8> = BTreeSet::new();
    let mut synthetic_order = 0u64;

    for track in &doc.tracks {
        for ev in &track.events {
            synthetic_order = synthetic_order.saturating_add(1);
            match &ev.payload {
                SmfEventPayload::Channel { channel, .. } => {
                    channels_present.insert(*channel);
                    merged_events.push(SmfEvent {
                        tick: ev.tick,
                        order: synthetic_order,
                        payload: ev.payload.clone(),
                    });
                }
                SmfEventPayload::SysEx(_) => {
                    if policy.preserve_sysex {
                        sysex_events_kept = sysex_events_kept.saturating_add(1);
                        merged_events.push(SmfEvent {
                            tick: ev.tick,
                            order: synthetic_order,
                            payload: ev.payload.clone(),
                        });
                    }
                }
                SmfEventPayload::Meta(meta) => match classify_meta_ownership(meta) {
                    MetaOwnership::TrackTerminator => {}
                    MetaOwnership::ConductorGlobal => {
                        if policy.strict_format1_conductor_first && track.index != 0 {
                            return Err(SmfSplitError::MisplacedConductorMeta {
                                track_index: track.index,
                                tick: ev.tick,
                                meta_label: String::from(meta_kind_label(meta)),
                            });
                        }
                        if !policy.preserve_conductor_meta {
                            continue;
                        }
                        let slot = (ev.tick, meta_slot_key(meta));
                        if policy.deduplicate_conductor_meta && seen_global_slots.contains(&slot) {
                            conductor_meta_deduplicated =
                                conductor_meta_deduplicated.saturating_add(1);
                            continue;
                        }
                        seen_global_slots.insert(slot);
                        conductor_meta_kept = conductor_meta_kept.saturating_add(1);
                        merged_events.push(SmfEvent {
                            tick: ev.tick,
                            order: synthetic_order,
                            payload: ev.payload.clone(),
                        });
                    }
                    MetaOwnership::TrackLocal => match meta {
                        MetaEventKind::TrackName(name) => {
                            if policy.preserve_track_names_as_text {
                                track_names_converted = track_names_converted.saturating_add(1);
                                merged_events.push(SmfEvent {
                                    tick: ev.tick,
                                    order: synthetic_order,
                                    payload: SmfEventPayload::Meta(MetaEventKind::Text(format!(
                                        "[轨{}] {}",
                                        track.index, name
                                    ))),
                                });
                            }
                        }
                        MetaEventKind::ChannelPrefix(_) => {
                            if policy.keep_channel_prefix {
                                merged_events.push(SmfEvent {
                                    tick: ev.tick,
                                    order: synthetic_order,
                                    payload: ev.payload.clone(),
                                });
                            }
                        }
                        _ => {
                            merged_events.push(SmfEvent {
                                tick: ev.tick,
                                order: synthetic_order,
                                payload: ev.payload.clone(),
                            });
                        }
                    },
                },
            }
        }
    }

    let _ = ensure_end_of_track(&mut merged_events, true);
    sort_events_in_place(&mut merged_events);

    let report = MergeReport {
        source_track_count: doc.header.track_count,
        total_output_events: merged_events.len(),
        conductor_meta_kept,
        conductor_meta_deduplicated,
        track_names_converted,
        sysex_events_kept,
        channels_present,
    };

    let output_doc = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Format0,
            track_count: 1,
            division: doc.header.division,
        },
        tracks: vec![SmfTrack {
            index: 0,
            name: doc.tracks.first().and_then(|t| t.name.clone()),
            events: merged_events,
        }],
    };

    Ok((output_doc, report))
}

pub fn apply_channel_routing(
    doc: &SmfDocument,
    rules: &[ChannelRoutingRule],
) -> Result<SmfDocument, SmfSplitError> {
    validate_document(doc)?;

    let mut rule_map: BTreeMap<u8, ChannelRoutingRule> = BTreeMap::new();
    for rule in rules {
        if rule.source_channel > 15 {
            return Err(SmfSplitError::InvalidChannel {
                channel: rule.source_channel,
            });
        }
        if rule.target_channel > 15 {
            return Err(SmfSplitError::InvalidChannel {
                channel: rule.target_channel,
            });
        }
        if let Some(port) = rule.port_override {
            validate_data_byte("路由端口覆盖", port)?;
        }
        if let Some(target_idx) = rule.target_track {
            if usize::from(target_idx) >= doc.tracks.len() {
                return Err(SmfSplitError::InvalidTargetTrack {
                    track_index: target_idx,
                });
            }
        }
        if rule_map.contains_key(&rule.source_channel) {
            return Err(SmfSplitError::DuplicateRoutingSource {
                channel: rule.source_channel,
            });
        }
        rule_map.insert(rule.source_channel, *rule);
    }

    let mut output_tracks: Vec<SmfTrack> = doc
        .tracks
        .iter()
        .map(|track| SmfTrack {
            index: track.index,
            name: track.name.clone(),
            events: Vec::new(),
        })
        .collect();
    let mut injected_ports: BTreeSet<(usize, u8)> = BTreeSet::new();

    for (src_pos, track) in doc.tracks.iter().enumerate() {
        for ev in &track.events {
            match &ev.payload {
                SmfEventPayload::Channel { channel, kind } => {
                    if let Some(rule) = rule_map.get(channel) {
                        let dest_pos = rule.target_track.map_or(src_pos, usize::from);
                        if let Some(port) = rule.port_override {
                            if injected_ports.insert((dest_pos, port)) {
                                output_tracks[dest_pos].events.push(SmfEvent {
                                    tick: 0,
                                    order: 0,
                                    payload: SmfEventPayload::Meta(MetaEventKind::MidiPort(port)),
                                });
                            }
                        }
                        output_tracks[dest_pos].events.push(SmfEvent {
                            tick: ev.tick,
                            order: ev.order,
                            payload: SmfEventPayload::Channel {
                                channel: rule.target_channel,
                                kind: kind.clone(),
                            },
                        });
                    } else {
                        output_tracks[src_pos].events.push(ev.clone());
                    }
                }
                _ => {
                    output_tracks[src_pos].events.push(ev.clone());
                }
            }
        }
    }

    for track in &mut output_tracks {
        let _ = ensure_end_of_track(&mut track.events, true);
        sort_events_in_place(&mut track.events);
    }

    Ok(SmfDocument {
        header: doc.header,
        tracks: output_tracks,
    })
}

pub fn audit_meta_ownership(
    doc: &SmfDocument,
    strategy: MetaConflictStrategy,
) -> Result<MetaOwnershipAudit, SmfSplitError> {
    validate_document(doc)?;

    let mut conductor_events = 0usize;
    let mut local_events = 0usize;
    let mut terminator_events = 0usize;
    let mut misplaced_conductor_events = 0usize;
    let mut slot_values: BTreeMap<(u64, u8), MetaEventKind> = BTreeMap::new();

    for track in &doc.tracks {
        let mut saw_eot = false;
        for ev in &track.events {
            if let SmfEventPayload::Meta(meta) = &ev.payload {
                match classify_meta_ownership(meta) {
                    MetaOwnership::ConductorGlobal => {
                        conductor_events = conductor_events.saturating_add(1);
                        if doc.header.format == SmfFormat::Format1 && track.index != 0 {
                            misplaced_conductor_events =
                                misplaced_conductor_events.saturating_add(1);
                        }
                        let key = (ev.tick, meta_slot_key(meta));
                        if let Some(existing) = slot_values.get(&key) {
                            if existing != meta {
                                match strategy {
                                    MetaConflictStrategy::KeepFirst => {}
                                    MetaConflictStrategy::KeepLast => {
                                        slot_values.insert(key, meta.clone());
                                    }
                                    MetaConflictStrategy::RejectConflict => {
                                        return Err(SmfSplitError::MetaConflict {
                                            tick: ev.tick,
                                            meta_label: String::from(meta_kind_label(meta)),
                                        });
                                    }
                                }
                            }
                        } else {
                            slot_values.insert(key, meta.clone());
                        }
                    }
                    MetaOwnership::TrackLocal => {
                        local_events = local_events.saturating_add(1);
                    }
                    MetaOwnership::TrackTerminator => {
                        terminator_events = terminator_events.saturating_add(1);
                        saw_eot = true;
                    }
                }
            }
        }
        if !saw_eot {
            return Err(SmfSplitError::MissingEndOfTrack {
                track_index: track.index,
            });
        }
    }

    let mut resolved_global_meta: BTreeMap<u64, Vec<MetaEventKind>> = BTreeMap::new();
    for ((tick, _slot), meta) in slot_values {
        resolved_global_meta.entry(tick).or_default().push(meta);
    }

    Ok(MetaOwnershipAudit {
        conductor_events,
        local_events,
        terminator_events,
        misplaced_conductor_events,
        resolved_global_meta,
    })
}

pub fn extract_channel_map(
    doc: &SmfDocument,
) -> Result<BTreeMap<u8, BTreeSet<u16>>, SmfSplitError> {
    validate_document(doc)?;
    let mut mapping: BTreeMap<u8, BTreeSet<u16>> = BTreeMap::new();
    for track in &doc.tracks {
        for ev in &track.events {
            if let SmfEventPayload::Channel { channel, .. } = &ev.payload {
                mapping.entry(*channel).or_default().insert(track.index);
            }
        }
    }
    Ok(mapping)
}

pub fn verify_roundtrip_event_parity(
    original: &SmfDocument,
    roundtripped: &SmfDocument,
) -> Result<RoundtripParityReport, SmfSplitError> {
    validate_document(original)?;
    validate_document(roundtripped)?;

    let mut orig_channels: BTreeMap<(u64, u8, ChannelEventKind), usize> = BTreeMap::new();
    let mut rt_channels: BTreeMap<(u64, u8, ChannelEventKind), usize> = BTreeMap::new();
    let mut orig_sysex: BTreeMap<(u64, Vec<u8>), usize> = BTreeMap::new();
    let mut rt_sysex: BTreeMap<(u64, Vec<u8>), usize> = BTreeMap::new();
    let mut original_channel_events = 0usize;
    let mut roundtripped_channel_events = 0usize;
    let mut original_sysex_events = 0usize;
    let mut roundtripped_sysex_events = 0usize;

    for track in &original.tracks {
        for ev in &track.events {
            match &ev.payload {
                SmfEventPayload::Channel { channel, kind } => {
                    original_channel_events = original_channel_events.saturating_add(1);
                    let entry = orig_channels
                        .entry((ev.tick, *channel, kind.clone()))
                        .or_insert(0);
                    *entry = entry.saturating_add(1);
                }
                SmfEventPayload::SysEx(data) => {
                    original_sysex_events = original_sysex_events.saturating_add(1);
                    let entry = orig_sysex.entry((ev.tick, data.clone())).or_insert(0);
                    *entry = entry.saturating_add(1);
                }
                SmfEventPayload::Meta(_) => {}
            }
        }
    }

    for track in &roundtripped.tracks {
        for ev in &track.events {
            match &ev.payload {
                SmfEventPayload::Channel { channel, kind } => {
                    roundtripped_channel_events = roundtripped_channel_events.saturating_add(1);
                    let entry = rt_channels
                        .entry((ev.tick, *channel, kind.clone()))
                        .or_insert(0);
                    *entry = entry.saturating_add(1);
                }
                SmfEventPayload::SysEx(data) => {
                    roundtripped_sysex_events = roundtripped_sysex_events.saturating_add(1);
                    let entry = rt_sysex.entry((ev.tick, data.clone())).or_insert(0);
                    *entry = entry.saturating_add(1);
                }
                SmfEventPayload::Meta(_) => {}
            }
        }
    }

    let is_matched = orig_channels == rt_channels && orig_sysex == rt_sysex;
    Ok(RoundtripParityReport {
        original_channel_events,
        roundtripped_channel_events,
        original_sysex_events,
        roundtripped_sysex_events,
        is_matched,
    })
}

#[cfg(test)]
mod tests;
