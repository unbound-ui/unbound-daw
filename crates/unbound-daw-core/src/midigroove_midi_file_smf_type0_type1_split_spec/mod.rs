use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmfFormat {
    Type0,
    Type1,
    Type2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmfDivision {
    Metrical { ppq: u16 },
    Smpte { fps_code: i8, ticks_per_frame: u8 },
}

impl Default for SmfDivision {
    fn default() -> Self {
        Self::Metrical { ppq: 960 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmfHeader {
    pub format: SmfFormat,
    pub track_count: usize,
    pub division: SmfDivision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn new(raw: u8) -> Result<Self, SmfSplitError> {
        if raw > 15 {
            return Err(SmfSplitError::InvalidChannel { raw });
        }
        Ok(Self(raw))
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn is_drum_channel(self) -> bool {
        self.0 == 9
    }
}

impl fmt::Display for MidiChannel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0 + 1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum MetaEventKind {
    TrackName(String),
    InstrumentName(String),
    SetTempo {
        micros_per_quarter: u32,
    },
    TimeSignature {
        numerator: u8,
        denominator_power: u8,
        clocks_per_click: u8,
        thirty_seconds_per_quarter: u8,
    },
    KeySignature {
        sharps_flats: i8,
        is_minor: bool,
    },
    SmpteOffset {
        hour: u8,
        minute: u8,
        second: u8,
        frame: u8,
        sub_frame: u8,
    },
    Text(String),
    Marker(String),
    CuePoint(String),
    Lyric(String),
    Copyright(String),
    EndOfTrack,
    ChannelPrefix(u8),
    PortPrefix(u8),
    Other {
        meta_type: u8,
        data: Vec<u8>,
    },
}

impl MetaEventKind {
    pub fn is_conductor_global(&self) -> bool {
        matches!(
            self,
            Self::SetTempo { .. }
                | Self::TimeSignature { .. }
                | Self::KeySignature { .. }
                | Self::SmpteOffset { .. }
                | Self::Marker(_)
                | Self::CuePoint(_)
                | Self::Copyright(_)
                | Self::Text(_)
        )
    }

    pub fn is_track_local(&self) -> bool {
        matches!(
            self,
            Self::TrackName(_)
                | Self::InstrumentName(_)
                | Self::Lyric(_)
                | Self::ChannelPrefix(_)
                | Self::PortPrefix(_)
        )
    }

    pub fn conflict_key(&self) -> Option<u8> {
        match self {
            Self::SetTempo { .. } => Some(0x51),
            Self::TimeSignature { .. } => Some(0x58),
            Self::KeySignature { .. } => Some(0x59),
            Self::SmpteOffset { .. } => Some(0x54),
            _ => None,
        }
    }

    pub fn bpm(&self) -> Option<f64> {
        match self {
            Self::SetTempo { micros_per_quarter } if *micros_per_quarter > 0 => {
                Some(60_000_000.0 / f64::from(*micros_per_quarter))
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelEventKind {
    NoteOff { note: u8, velocity: u8 },
    NoteOn { note: u8, velocity: u8 },
    PolyAftertouch { note: u8, pressure: u8 },
    ControlChange { controller: u8, value: u8 },
    ProgramChange { program: u8 },
    ChannelAftertouch { pressure: u8 },
    PitchBend { value: i16 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysExEvent {
    pub is_escaped: bool,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackEventPayload {
    Channel {
        channel: MidiChannel,
        kind: ChannelEventKind,
    },
    Meta(MetaEventKind),
    SysEx(SysExEvent),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfEvent {
    pub abs_tick: u64,
    pub payload: TrackEventPayload,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfTrack {
    pub index: usize,
    pub name: Option<String>,
    pub events: Vec<SmfEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfDocument {
    pub header: SmfHeader,
    pub tracks: Vec<SmfTrack>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitStrategy {
    ByChannel,
    ByChannelAndSourceTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetaConflictPolicy {
    KeepFirst,
    KeepLast,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysExPlacement {
    ConductorTrack,
    DedicatedTrack,
    Drop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateMetaPolicy {
    DeduplicateIdentical,
    KeepAll,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmfSplitConfig {
    pub strategy: SplitStrategy,
    pub meta_conflict_policy: MetaConflictPolicy,
    pub sysex_placement: SysExPlacement,
    pub duplicate_meta_policy: DuplicateMetaPolicy,
    pub preserve_empty_conductor: bool,
    pub include_channel_name_meta: bool,
    pub enforce_end_of_track: bool,
    pub target_ppq: Option<u16>,
    pub channel_filter: Option<BTreeSet<MidiChannel>>,
    pub max_tracks: usize,
    pub max_events_per_track: usize,
}

impl Default for SmfSplitConfig {
    fn default() -> Self {
        Self {
            strategy: SplitStrategy::ByChannel,
            meta_conflict_policy: MetaConflictPolicy::KeepLast,
            sysex_placement: SysExPlacement::ConductorTrack,
            duplicate_meta_policy: DuplicateMetaPolicy::DeduplicateIdentical,
            preserve_empty_conductor: true,
            include_channel_name_meta: true,
            enforce_end_of_track: true,
            target_ppq: None,
            channel_filter: None,
            max_tracks: 256,
            max_events_per_track: 1_000_000,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplitWarning {
    MetaConflictResolved {
        abs_tick: u64,
        meta_type: u8,
        policy: MetaConflictPolicy,
    },
    UnclosedNote {
        channel: MidiChannel,
        note: u8,
        start_tick: u64,
    },
    OrphanNoteOff {
        channel: MidiChannel,
        note: u8,
        abs_tick: u64,
    },
    DroppedSysExCount {
        count: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitStats {
    pub source_track_count: usize,
    pub output_track_count: usize,
    pub conductor_meta_count: usize,
    pub channel_track_count: usize,
    pub moved_channel_events: usize,
    pub dropped_channel_events: usize,
    pub sysex_event_count: usize,
    pub deduplicated_meta_count: usize,
    pub resolved_conflict_count: usize,
    pub unclosed_note_count: usize,
    pub active_channels: BTreeSet<MidiChannel>,
    pub channel_event_counts: BTreeMap<MidiChannel, usize>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitResult {
    pub document: SmfDocument,
    pub stats: SplitStats,
    pub warnings: Vec<SplitWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmfSplitError {
    UnsupportedFormatType2,
    InvalidChannel {
        raw: u8,
    },
    InvalidDivision {
        reason: String,
    },
    TrackCountMismatch {
        header_count: usize,
        actual_count: usize,
    },
    Type0TrackCountInvalid {
        actual_count: usize,
    },
    NonMonotonicTick {
        track_index: usize,
        prev_tick: u64,
        current_tick: u64,
    },
    EndOfTrackNotLast {
        track_index: usize,
        event_index: usize,
    },
    InvalidDataByte {
        track_index: usize,
        field: &'static str,
        value: u8,
    },
    InvalidPitchBend {
        track_index: usize,
        value: i16,
    },
    InvalidMetaEvent {
        track_index: usize,
        reason: String,
    },
    MetaConflict {
        abs_tick: u64,
        meta_type: u8,
    },
    TargetPpqInvalid {
        ppq: u16,
    },
    TrackLimitExceeded {
        actual: usize,
        limit: usize,
    },
    EventLimitExceeded {
        track_index: usize,
        actual: usize,
        limit: usize,
    },
    InvariantViolation {
        reason: String,
    },
}

impl fmt::Display for SmfSplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFormatType2 => {
                write!(f, "不支持的 MIDI 文件格式 Type 2，仅支持 Type 0 与 Type 1")
            }
            Self::InvalidChannel { raw } => {
                write!(f, "MIDI 通道编号越界：{raw}，有效范围为 0..=15")
            }
            Self::InvalidDivision { reason } => {
                write!(f, "MIDI 时间分割配置无效：{reason}")
            }
            Self::TrackCountMismatch {
                header_count,
                actual_count,
            } => {
                write!(
                    f,
                    "文件头声明轨道数（{header_count}）与实际轨道数（{actual_count}）不一致"
                )
            }
            Self::Type0TrackCountInvalid { actual_count } => {
                write!(
                    f,
                    "SMF Type 0 文件必须恰好包含 1 条轨道，实际为 {actual_count} 条"
                )
            }
            Self::NonMonotonicTick {
                track_index,
                prev_tick,
                current_tick,
            } => {
                write!(
                    f,
                    "轨道 {track_index} 存在时间倒退：前序 tick 为 {prev_tick}，当前 tick 为 {current_tick}"
                )
            }
            Self::EndOfTrackNotLast {
                track_index,
                event_index,
            } => {
                write!(
                    f,
                    "轨道 {track_index} 的轨道结束元事件（位置 {event_index}）未位于末尾"
                )
            }
            Self::InvalidDataByte {
                track_index,
                field,
                value,
            } => {
                write!(
                    f,
                    "轨道 {track_index} 的字段「{field}」数值越界：{value}，有效范围为 0..=127"
                )
            }
            Self::InvalidPitchBend { track_index, value } => {
                write!(
                    f,
                    "轨道 {track_index} 的弯音轮数值越界：{value}，有效范围为 -8192..=8191"
                )
            }
            Self::InvalidMetaEvent {
                track_index,
                reason,
            } => {
                write!(f, "轨道 {track_index} 的元事件无效：{reason}")
            }
            Self::MetaConflict {
                abs_tick,
                meta_type,
            } => {
                write!(
                    f,
                    "在 tick {abs_tick} 检测到全局元事件（类型 0x{meta_type:02X}）冲突"
                )
            }
            Self::TargetPpqInvalid { ppq } => {
                write!(f, "目标 PPQ 无效：{ppq}，有效范围为 1..=32767")
            }
            Self::TrackLimitExceeded { actual, limit } => {
                write!(f, "输出轨道数（{actual}）超过上限（{limit}）")
            }
            Self::EventLimitExceeded {
                track_index,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "轨道 {track_index} 事件数（{actual}）超过上限（{limit}）"
                )
            }
            Self::InvariantViolation { reason } => {
                write!(f, "拆轨结果不变量校验失败：{reason}")
            }
        }
    }
}

impl std::error::Error for SmfSplitError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct EventOrderKey {
    abs_tick: u64,
    source_track: usize,
    source_seq: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ChannelBucketKey {
    ByChannel(MidiChannel),
    ByChannelAndSource {
        source_track: usize,
        channel: MidiChannel,
    },
}

pub fn validate_division(division: SmfDivision) -> Result<(), SmfSplitError> {
    match division {
        SmfDivision::Metrical { ppq } => {
            if ppq == 0 || ppq >= 0x8000 {
                return Err(SmfSplitError::InvalidDivision {
                    reason: format!("PPQ 必须位于 1..=32767 之间，当前为 {ppq}"),
                });
            }
            Ok(())
        }
        SmfDivision::Smpte {
            fps_code,
            ticks_per_frame,
        } => {
            if !matches!(fps_code, -24 | -25 | -29 | -30) {
                return Err(SmfSplitError::InvalidDivision {
                    reason: format!("SMPTE 帧率码无效：{fps_code}，仅支持 -24/-25/-29/-30"),
                });
            }
            if ticks_per_frame == 0 {
                return Err(SmfSplitError::InvalidDivision {
                    reason: String::from("SMPTE 每帧 tick 数必须大于 0"),
                });
            }
            Ok(())
        }
    }
}

fn validate_data_byte(
    track_index: usize,
    field: &'static str,
    value: u8,
) -> Result<(), SmfSplitError> {
    if value > 127 {
        return Err(SmfSplitError::InvalidDataByte {
            track_index,
            field,
            value,
        });
    }
    Ok(())
}

fn validate_meta_event(track_index: usize, meta: &MetaEventKind) -> Result<(), SmfSplitError> {
    match meta {
        MetaEventKind::SetTempo { micros_per_quarter } => {
            if *micros_per_quarter == 0 || *micros_per_quarter > 0x00FF_FFFF {
                return Err(SmfSplitError::InvalidMetaEvent {
                    track_index,
                    reason: format!(
                        "速度微秒值越界：{micros_per_quarter}，有效范围为 1..=16777215"
                    ),
                });
            }
        }
        MetaEventKind::TimeSignature {
            numerator,
            denominator_power,
            clocks_per_click,
            thirty_seconds_per_quarter,
        } => {
            if *numerator == 0 {
                return Err(SmfSplitError::InvalidMetaEvent {
                    track_index,
                    reason: String::from("拍号分子必须大于 0"),
                });
            }
            if *denominator_power > 7 {
                return Err(SmfSplitError::InvalidMetaEvent {
                    track_index,
                    reason: format!("拍号分母指数越界：{denominator_power}，有效范围为 0..=7"),
                });
            }
            if *clocks_per_click == 0 {
                return Err(SmfSplitError::InvalidMetaEvent {
                    track_index,
                    reason: String::from("拍号每拍 MIDI 时钟数必须大于 0"),
                });
            }
            if *thirty_seconds_per_quarter == 0 {
                return Err(SmfSplitError::InvalidMetaEvent {
                    track_index,
                    reason: String::from("拍号每四分音符三十二分音符数必须大于 0"),
                });
            }
        }
        MetaEventKind::KeySignature { sharps_flats, .. } => {
            if !(-7..=7).contains(sharps_flats) {
                return Err(SmfSplitError::InvalidMetaEvent {
                    track_index,
                    reason: format!("调号升降号数量越界：{sharps_flats}，有效范围为 -7..=7"),
                });
            }
        }
        MetaEventKind::ChannelPrefix(ch) => {
            if *ch > 15 {
                return Err(SmfSplitError::InvalidMetaEvent {
                    track_index,
                    reason: format!("通道前缀越界：{ch}，有效范围为 0..=15"),
                });
            }
        }
        MetaEventKind::PortPrefix(port) => {
            if *port > 127 {
                return Err(SmfSplitError::InvalidMetaEvent {
                    track_index,
                    reason: format!("端口前缀越界：{port}，有效范围为 0..=127"),
                });
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn validate_document(doc: &SmfDocument) -> Result<(), SmfSplitError> {
    if doc.header.format == SmfFormat::Type2 {
        return Err(SmfSplitError::UnsupportedFormatType2);
    }
    validate_division(doc.header.division)?;
    if doc.header.track_count != doc.tracks.len() {
        return Err(SmfSplitError::TrackCountMismatch {
            header_count: doc.header.track_count,
            actual_count: doc.tracks.len(),
        });
    }
    if doc.header.format == SmfFormat::Type0 && doc.tracks.len() != 1 {
        return Err(SmfSplitError::Type0TrackCountInvalid {
            actual_count: doc.tracks.len(),
        });
    }

    for (track_pos, track) in doc.tracks.iter().enumerate() {
        let mut prev_tick = 0u64;
        for (ev_pos, event) in track.events.iter().enumerate() {
            if ev_pos > 0 && event.abs_tick < prev_tick {
                return Err(SmfSplitError::NonMonotonicTick {
                    track_index: track_pos,
                    prev_tick,
                    current_tick: event.abs_tick,
                });
            }
            prev_tick = event.abs_tick;
            match &event.payload {
                TrackEventPayload::Channel { kind, .. } => match *kind {
                    ChannelEventKind::NoteOff { note, velocity } => {
                        validate_data_byte(track_pos, "音高", note)?;
                        validate_data_byte(track_pos, "离键力度", velocity)?;
                    }
                    ChannelEventKind::NoteOn { note, velocity } => {
                        validate_data_byte(track_pos, "音高", note)?;
                        validate_data_byte(track_pos, "触键力度", velocity)?;
                    }
                    ChannelEventKind::PolyAftertouch { note, pressure } => {
                        validate_data_byte(track_pos, "音高", note)?;
                        validate_data_byte(track_pos, "复音触后", pressure)?;
                    }
                    ChannelEventKind::ControlChange { controller, value } => {
                        validate_data_byte(track_pos, "控制器号", controller)?;
                        validate_data_byte(track_pos, "控制器值", value)?;
                    }
                    ChannelEventKind::ProgramChange { program } => {
                        validate_data_byte(track_pos, "音色号", program)?;
                    }
                    ChannelEventKind::ChannelAftertouch { pressure } => {
                        validate_data_byte(track_pos, "通道触后", pressure)?;
                    }
                    ChannelEventKind::PitchBend { value } => {
                        if !(-8192..=8191).contains(&value) {
                            return Err(SmfSplitError::InvalidPitchBend {
                                track_index: track_pos,
                                value,
                            });
                        }
                    }
                },
                TrackEventPayload::Meta(meta) => {
                    if matches!(meta, MetaEventKind::EndOfTrack) && ev_pos + 1 != track.events.len()
                    {
                        return Err(SmfSplitError::EndOfTrackNotLast {
                            track_index: track_pos,
                            event_index: ev_pos,
                        });
                    }
                    validate_meta_event(track_pos, meta)?;
                }
                TrackEventPayload::SysEx(_) => {}
            }
        }
    }
    Ok(())
}

fn rescale_tick(
    tick: u64,
    src_division: SmfDivision,
    target_ppq: Option<u16>,
) -> Result<u64, SmfSplitError> {
    let Some(dst_ppq) = target_ppq else {
        return Ok(tick);
    };
    if dst_ppq == 0 || dst_ppq >= 0x8000 {
        return Err(SmfSplitError::TargetPpqInvalid { ppq: dst_ppq });
    }
    let src_ppq = match src_division {
        SmfDivision::Metrical { ppq } => ppq,
        SmfDivision::Smpte { .. } => {
            return Err(SmfSplitError::InvalidDivision {
                reason: String::from("SMPTE 时间分割不支持按目标 PPQ 重采样"),
            });
        }
    };
    if src_ppq == dst_ppq {
        return Ok(tick);
    }
    let scaled =
        (u128::from(tick) * u128::from(dst_ppq) + (u128::from(src_ppq) / 2)) / u128::from(src_ppq);
    u64::try_from(scaled).map_err(|_| SmfSplitError::InvalidDivision {
        reason: format!("重采样后 tick 超出 u64 范围：{tick}"),
    })
}

pub fn merge_conductor_meta_tracks(
    tracks: &[SmfTrack],
    conflict_policy: MetaConflictPolicy,
    duplicate_policy: DuplicateMetaPolicy,
    enforce_end_of_track: bool,
) -> Result<(SmfTrack, Vec<SplitWarning>, usize, usize), SmfSplitError> {
    let mut ordered: BTreeMap<EventOrderKey, MetaEventKind> = BTreeMap::new();
    for (track_pos, track) in tracks.iter().enumerate() {
        for (seq, event) in track.events.iter().enumerate() {
            if let TrackEventPayload::Meta(meta) = &event.payload
                && meta.is_conductor_global()
            {
                let key = EventOrderKey {
                    abs_tick: event.abs_tick,
                    source_track: track_pos,
                    source_seq: seq,
                };
                ordered.insert(key, meta.clone());
            }
        }
    }

    let mut result_events: Vec<SmfEvent> = Vec::new();
    let mut warnings: Vec<SplitWarning> = Vec::new();
    let mut deduplicated_count = 0usize;
    let mut resolved_conflicts = 0usize;
    let mut seen_identical: BTreeSet<(u64, MetaEventKind)> = BTreeSet::new();
    let mut conflict_slots: BTreeMap<(u64, u8), usize> = BTreeMap::new();

    for (key, meta) in ordered {
        let identical_key = (key.abs_tick, meta.clone());
        if duplicate_policy == DuplicateMetaPolicy::DeduplicateIdentical
            && seen_identical.contains(&identical_key)
        {
            deduplicated_count += 1;
            continue;
        }
        seen_identical.insert(identical_key);

        if let Some(meta_type) = meta.conflict_key() {
            let slot_key = (key.abs_tick, meta_type);
            if let Some(&existing_idx) = conflict_slots.get(&slot_key) {
                if let TrackEventPayload::Meta(existing_meta) = &result_events[existing_idx].payload
                    && existing_meta == &meta
                {
                    if duplicate_policy == DuplicateMetaPolicy::KeepAll {
                        result_events.push(SmfEvent {
                            abs_tick: key.abs_tick,
                            payload: TrackEventPayload::Meta(meta),
                        });
                    } else {
                        deduplicated_count += 1;
                    }
                    continue;
                }
                match conflict_policy {
                    MetaConflictPolicy::Reject => {
                        return Err(SmfSplitError::MetaConflict {
                            abs_tick: key.abs_tick,
                            meta_type,
                        });
                    }
                    MetaConflictPolicy::KeepFirst => {
                        resolved_conflicts += 1;
                        warnings.push(SplitWarning::MetaConflictResolved {
                            abs_tick: key.abs_tick,
                            meta_type,
                            policy: conflict_policy,
                        });
                        continue;
                    }
                    MetaConflictPolicy::KeepLast => {
                        result_events[existing_idx] = SmfEvent {
                            abs_tick: key.abs_tick,
                            payload: TrackEventPayload::Meta(meta),
                        };
                        resolved_conflicts += 1;
                        warnings.push(SplitWarning::MetaConflictResolved {
                            abs_tick: key.abs_tick,
                            meta_type,
                            policy: conflict_policy,
                        });
                        continue;
                    }
                }
            } else {
                conflict_slots.insert(slot_key, result_events.len());
            }
        }

        result_events.push(SmfEvent {
            abs_tick: key.abs_tick,
            payload: TrackEventPayload::Meta(meta),
        });
    }

    if enforce_end_of_track {
        let end_tick = result_events.last().map_or(0, |ev| ev.abs_tick);
        result_events.push(SmfEvent {
            abs_tick: end_tick,
            payload: TrackEventPayload::Meta(MetaEventKind::EndOfTrack),
        });
    }

    Ok((
        SmfTrack {
            index: 0,
            name: Some(String::from("元事件指挥轨")),
            events: result_events,
        },
        warnings,
        deduplicated_count,
        resolved_conflicts,
    ))
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(1_099_511_628_211);
    }
}

fn compute_document_fingerprint(doc: &SmfDocument) -> u64 {
    let mut hash = 14_695_981_039_346_656_037u64;
    let format_byte = match doc.header.format {
        SmfFormat::Type0 => 0u8,
        SmfFormat::Type1 => 1u8,
        SmfFormat::Type2 => 2u8,
    };
    fnv1a_update(&mut hash, &[format_byte]);
    fnv1a_update(&mut hash, &(doc.tracks.len() as u64).to_le_bytes());
    match doc.header.division {
        SmfDivision::Metrical { ppq } => {
            fnv1a_update(&mut hash, &[0u8]);
            fnv1a_update(&mut hash, &ppq.to_le_bytes());
        }
        SmfDivision::Smpte {
            fps_code,
            ticks_per_frame,
        } => {
            fnv1a_update(&mut hash, &[1u8, fps_code as u8, ticks_per_frame]);
        }
    }
    for track in &doc.tracks {
        fnv1a_update(&mut hash, &(track.index as u64).to_le_bytes());
        fnv1a_update(&mut hash, &(track.events.len() as u64).to_le_bytes());
        for ev in &track.events {
            fnv1a_update(&mut hash, &ev.abs_tick.to_le_bytes());
            match &ev.payload {
                TrackEventPayload::Channel { channel, kind } => {
                    fnv1a_update(&mut hash, &[1u8, channel.value()]);
                    match *kind {
                        ChannelEventKind::NoteOff { note, velocity } => {
                            fnv1a_update(&mut hash, &[0u8, note, velocity]);
                        }
                        ChannelEventKind::NoteOn { note, velocity } => {
                            fnv1a_update(&mut hash, &[1u8, note, velocity]);
                        }
                        ChannelEventKind::PolyAftertouch { note, pressure } => {
                            fnv1a_update(&mut hash, &[2u8, note, pressure]);
                        }
                        ChannelEventKind::ControlChange { controller, value } => {
                            fnv1a_update(&mut hash, &[3u8, controller, value]);
                        }
                        ChannelEventKind::ProgramChange { program } => {
                            fnv1a_update(&mut hash, &[4u8, program]);
                        }
                        ChannelEventKind::ChannelAftertouch { pressure } => {
                            fnv1a_update(&mut hash, &[5u8, pressure]);
                        }
                        ChannelEventKind::PitchBend { value } => {
                            fnv1a_update(&mut hash, &[6u8]);
                            fnv1a_update(&mut hash, &value.to_le_bytes());
                        }
                    }
                }
                TrackEventPayload::Meta(meta) => {
                    fnv1a_update(&mut hash, &[2u8]);
                    let tag = match meta {
                        MetaEventKind::TrackName(s) => {
                            fnv1a_update(&mut hash, s.as_bytes());
                            1u8
                        }
                        MetaEventKind::InstrumentName(s) => {
                            fnv1a_update(&mut hash, s.as_bytes());
                            2u8
                        }
                        MetaEventKind::SetTempo { micros_per_quarter } => {
                            fnv1a_update(&mut hash, &micros_per_quarter.to_le_bytes());
                            3u8
                        }
                        MetaEventKind::TimeSignature {
                            numerator,
                            denominator_power,
                            clocks_per_click,
                            thirty_seconds_per_quarter,
                        } => {
                            fnv1a_update(
                                &mut hash,
                                &[
                                    *numerator,
                                    *denominator_power,
                                    *clocks_per_click,
                                    *thirty_seconds_per_quarter,
                                ],
                            );
                            4u8
                        }
                        MetaEventKind::KeySignature {
                            sharps_flats,
                            is_minor,
                        } => {
                            fnv1a_update(&mut hash, &[*sharps_flats as u8, u8::from(*is_minor)]);
                            5u8
                        }
                        MetaEventKind::SmpteOffset {
                            hour,
                            minute,
                            second,
                            frame,
                            sub_frame,
                        } => {
                            fnv1a_update(&mut hash, &[*hour, *minute, *second, *frame, *sub_frame]);
                            6u8
                        }
                        MetaEventKind::Text(s) => {
                            fnv1a_update(&mut hash, s.as_bytes());
                            7u8
                        }
                        MetaEventKind::Marker(s) => {
                            fnv1a_update(&mut hash, s.as_bytes());
                            8u8
                        }
                        MetaEventKind::CuePoint(s) => {
                            fnv1a_update(&mut hash, s.as_bytes());
                            9u8
                        }
                        MetaEventKind::Lyric(s) => {
                            fnv1a_update(&mut hash, s.as_bytes());
                            10u8
                        }
                        MetaEventKind::Copyright(s) => {
                            fnv1a_update(&mut hash, s.as_bytes());
                            11u8
                        }
                        MetaEventKind::EndOfTrack => 12u8,
                        MetaEventKind::ChannelPrefix(ch) => {
                            fnv1a_update(&mut hash, &[*ch]);
                            13u8
                        }
                        MetaEventKind::PortPrefix(port) => {
                            fnv1a_update(&mut hash, &[*port]);
                            14u8
                        }
                        MetaEventKind::Other { meta_type, data } => {
                            fnv1a_update(&mut hash, &[*meta_type]);
                            fnv1a_update(&mut hash, data);
                            15u8
                        }
                    };
                    fnv1a_update(&mut hash, &[tag]);
                }
                TrackEventPayload::SysEx(sysex) => {
                    fnv1a_update(&mut hash, &[3u8, u8::from(sysex.is_escaped)]);
                    fnv1a_update(&mut hash, &sysex.data);
                }
            }
        }
    }
    hash
}

fn check_note_pairing(track: &SmfTrack, warnings: &mut Vec<SplitWarning>) -> usize {
    let mut open_notes: BTreeMap<(MidiChannel, u8), Vec<u64>> = BTreeMap::new();
    for ev in &track.events {
        if let TrackEventPayload::Channel { channel, kind } = ev.payload {
            match kind {
                ChannelEventKind::NoteOn { note, velocity } if velocity > 0 => {
                    open_notes
                        .entry((channel, note))
                        .or_default()
                        .push(ev.abs_tick);
                }
                ChannelEventKind::NoteOff { note, .. }
                | ChannelEventKind::NoteOn { note, velocity: 0 } => {
                    if let Some(stack) = open_notes.get_mut(&(channel, note)) {
                        if stack.pop().is_none() {
                            warnings.push(SplitWarning::OrphanNoteOff {
                                channel,
                                note,
                                abs_tick: ev.abs_tick,
                            });
                        }
                    } else {
                        warnings.push(SplitWarning::OrphanNoteOff {
                            channel,
                            note,
                            abs_tick: ev.abs_tick,
                        });
                    }
                }
                _ => {}
            }
        }
    }
    let mut unclosed = 0usize;
    for ((channel, note), starts) in open_notes {
        for start_tick in starts {
            unclosed += 1;
            warnings.push(SplitWarning::UnclosedNote {
                channel,
                note,
                start_tick,
            });
        }
    }
    unclosed
}

pub fn split_smf_to_type1(
    doc: &SmfDocument,
    config: &SmfSplitConfig,
) -> Result<SplitResult, SmfSplitError> {
    validate_document(doc)?;
    if let Some(ppq) = config.target_ppq {
        if ppq == 0 || ppq >= 0x8000 {
            return Err(SmfSplitError::TargetPpqInvalid { ppq });
        }
    }

    let output_division = match config.target_ppq {
        Some(ppq) => SmfDivision::Metrical { ppq },
        None => doc.header.division,
    };

    let mut scaled_tracks: Vec<SmfTrack> = Vec::with_capacity(doc.tracks.len());
    for track in &doc.tracks {
        let mut events: Vec<SmfEvent> = Vec::with_capacity(track.events.len());
        for ev in &track.events {
            let scaled_tick = rescale_tick(ev.abs_tick, doc.header.division, config.target_ppq)?;
            events.push(SmfEvent {
                abs_tick: scaled_tick,
                payload: ev.payload.clone(),
            });
        }
        scaled_tracks.push(SmfTrack {
            index: track.index,
            name: track.name.clone(),
            events,
        });
    }

    let (mut conductor_track, mut warnings, deduplicated_meta_count, resolved_conflict_count) =
        merge_conductor_meta_tracks(
            &scaled_tracks,
            config.meta_conflict_policy,
            config.duplicate_meta_policy,
            false,
        )?;

    let mut channel_buckets: BTreeMap<
        ChannelBucketKey,
        BTreeMap<EventOrderKey, TrackEventPayload>,
    > = BTreeMap::new();
    let mut sysex_events: BTreeMap<EventOrderKey, TrackEventPayload> = BTreeMap::new();
    let mut active_channels: BTreeSet<MidiChannel> = BTreeSet::new();
    let mut channel_event_counts: BTreeMap<MidiChannel, usize> = BTreeMap::new();
    let mut moved_channel_events = 0usize;
    let mut dropped_channel_events = 0usize;
    let mut dropped_sysex_count = 0usize;
    let mut sysex_event_count = 0usize;

    for (track_pos, track) in scaled_tracks.iter().enumerate() {
        for (seq, ev) in track.events.iter().enumerate() {
            let order_key = EventOrderKey {
                abs_tick: ev.abs_tick,
                source_track: track_pos,
                source_seq: seq,
            };
            match &ev.payload {
                TrackEventPayload::Channel { channel, .. } => {
                    if let Some(filter) = &config.channel_filter
                        && !filter.contains(channel)
                    {
                        dropped_channel_events += 1;
                        continue;
                    }
                    let bucket_key = match config.strategy {
                        SplitStrategy::ByChannel => ChannelBucketKey::ByChannel(*channel),
                        SplitStrategy::ByChannelAndSourceTrack => {
                            ChannelBucketKey::ByChannelAndSource {
                                source_track: track_pos,
                                channel: *channel,
                            }
                        }
                    };
                    channel_buckets
                        .entry(bucket_key)
                        .or_default()
                        .insert(order_key, ev.payload.clone());
                    active_channels.insert(*channel);
                    *channel_event_counts.entry(*channel).or_insert(0) += 1;
                    moved_channel_events += 1;
                }
                TrackEventPayload::SysEx(_) => match config.sysex_placement {
                    SysExPlacement::ConductorTrack => {
                        sysex_events.insert(order_key, ev.payload.clone());
                        sysex_event_count += 1;
                    }
                    SysExPlacement::DedicatedTrack => {
                        sysex_events.insert(order_key, ev.payload.clone());
                        sysex_event_count += 1;
                    }
                    SysExPlacement::Drop => {
                        dropped_sysex_count += 1;
                    }
                },
                TrackEventPayload::Meta(_) => {}
            }
        }
    }

    if dropped_sysex_count > 0 {
        warnings.push(SplitWarning::DroppedSysExCount {
            count: dropped_sysex_count,
        });
    }

    if config.sysex_placement == SysExPlacement::ConductorTrack && !sysex_events.is_empty() {
        let mut combined: Vec<SmfEvent> = conductor_track.events;
        for (key, payload) in &sysex_events {
            combined.push(SmfEvent {
                abs_tick: key.abs_tick,
                payload: payload.clone(),
            });
        }
        combined.sort_by_key(|ev| ev.abs_tick);
        conductor_track.events = combined;
    }

    let conductor_meta_count = conductor_track
        .events
        .iter()
        .filter(|ev| matches!(ev.payload, TrackEventPayload::Meta(_)))
        .count();

    let mut output_tracks: Vec<SmfTrack> = Vec::new();
    let keep_conductor = config.preserve_empty_conductor || !conductor_track.events.is_empty();
    if keep_conductor {
        if config.enforce_end_of_track {
            let end_tick = conductor_track.events.last().map_or(0, |ev| ev.abs_tick);
            conductor_track.events.push(SmfEvent {
                abs_tick: end_tick,
                payload: TrackEventPayload::Meta(MetaEventKind::EndOfTrack),
            });
        }
        if conductor_track.events.len() > config.max_events_per_track {
            return Err(SmfSplitError::EventLimitExceeded {
                track_index: 0,
                actual: conductor_track.events.len(),
                limit: config.max_events_per_track,
            });
        }
        output_tracks.push(conductor_track);
    }

    let mut unclosed_note_count = 0usize;
    let channel_track_count = channel_buckets.len();
    for (bucket_key, ordered_events) in channel_buckets {
        let track_index = output_tracks.len();
        let (label, channel) = match bucket_key {
            ChannelBucketKey::ByChannel(ch) => (format!("通道 {ch}"), ch),
            ChannelBucketKey::ByChannelAndSource {
                source_track,
                channel,
            } => (format!("源轨 {source_track} 通道 {channel}"), channel),
        };
        let mut events: Vec<SmfEvent> = Vec::with_capacity(ordered_events.len() + 2);
        if config.include_channel_name_meta {
            events.push(SmfEvent {
                abs_tick: 0,
                payload: TrackEventPayload::Meta(MetaEventKind::TrackName(label.clone())),
            });
        }
        for (key, payload) in ordered_events {
            events.push(SmfEvent {
                abs_tick: key.abs_tick,
                payload,
            });
        }
        if config.enforce_end_of_track {
            let end_tick = events.last().map_or(0, |ev| ev.abs_tick);
            events.push(SmfEvent {
                abs_tick: end_tick,
                payload: TrackEventPayload::Meta(MetaEventKind::EndOfTrack),
            });
        }
        if events.len() > config.max_events_per_track {
            return Err(SmfSplitError::EventLimitExceeded {
                track_index,
                actual: events.len(),
                limit: config.max_events_per_track,
            });
        }
        let mut new_track = SmfTrack {
            index: track_index,
            name: Some(label),
            events,
        };
        if channel.is_drum_channel() {
            new_track.name = Some(match new_track.name {
                Some(existing) => format!("{existing} 打击乐"),
                None => String::from("打击乐轨"),
            });
        }
        unclosed_note_count += check_note_pairing(&new_track, &mut warnings);
        output_tracks.push(new_track);
    }

    if config.sysex_placement == SysExPlacement::DedicatedTrack && !sysex_events.is_empty() {
        let track_index = output_tracks.len();
        let mut events: Vec<SmfEvent> = Vec::with_capacity(sysex_events.len() + 2);
        if config.include_channel_name_meta {
            events.push(SmfEvent {
                abs_tick: 0,
                payload: TrackEventPayload::Meta(MetaEventKind::TrackName(String::from(
                    "系统独占轨",
                ))),
            });
        }
        for (key, payload) in sysex_events {
            events.push(SmfEvent {
                abs_tick: key.abs_tick,
                payload,
            });
        }
        if config.enforce_end_of_track {
            let end_tick = events.last().map_or(0, |ev| ev.abs_tick);
            events.push(SmfEvent {
                abs_tick: end_tick,
                payload: TrackEventPayload::Meta(MetaEventKind::EndOfTrack),
            });
        }
        if events.len() > config.max_events_per_track {
            return Err(SmfSplitError::EventLimitExceeded {
                track_index,
                actual: events.len(),
                limit: config.max_events_per_track,
            });
        }
        output_tracks.push(SmfTrack {
            index: track_index,
            name: Some(String::from("系统独占轨")),
            events,
        });
    }

    if output_tracks.len() > config.max_tracks {
        return Err(SmfSplitError::TrackLimitExceeded {
            actual: output_tracks.len(),
            limit: config.max_tracks,
        });
    }

    let out_doc = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Type1,
            track_count: output_tracks.len(),
            division: output_division,
        },
        tracks: output_tracks,
    };

    let fingerprint = compute_document_fingerprint(&out_doc);
    let stats = SplitStats {
        source_track_count: doc.tracks.len(),
        output_track_count: out_doc.tracks.len(),
        conductor_meta_count,
        channel_track_count,
        moved_channel_events,
        dropped_channel_events,
        sysex_event_count,
        deduplicated_meta_count,
        resolved_conflict_count,
        unclosed_note_count,
        active_channels,
        channel_event_counts,
        fingerprint,
    };

    let result = SplitResult {
        document: out_doc,
        stats,
        warnings,
    };
    verify_split_invariants(doc, &result, config)?;
    Ok(result)
}

pub fn verify_split_invariants(
    source: &SmfDocument,
    result: &SplitResult,
    config: &SmfSplitConfig,
) -> Result<(), SmfSplitError> {
    if result.document.header.format != SmfFormat::Type1 {
        return Err(SmfSplitError::InvariantViolation {
            reason: String::from("拆轨输出格式必须为 SMF Type 1"),
        });
    }
    if result.document.header.track_count != result.document.tracks.len() {
        return Err(SmfSplitError::InvariantViolation {
            reason: String::from("输出文件头轨道数与实际轨道数不一致"),
        });
    }

    let mut expected_channel_events = 0usize;
    for track in &source.tracks {
        for ev in &track.events {
            if let TrackEventPayload::Channel { channel, .. } = ev.payload {
                if let Some(filter) = &config.channel_filter
                    && !filter.contains(&channel)
                {
                    continue;
                }
                expected_channel_events += 1;
            }
        }
    }

    let mut actual_channel_events = 0usize;
    for (track_pos, track) in result.document.tracks.iter().enumerate() {
        let mut prev_tick = 0u64;
        let mut assigned_channel: Option<MidiChannel> = None;
        for (ev_pos, ev) in track.events.iter().enumerate() {
            if ev_pos > 0 && ev.abs_tick < prev_tick {
                return Err(SmfSplitError::InvariantViolation {
                    reason: format!("输出轨道 {track_pos} 时间戳未单调递增"),
                });
            }
            prev_tick = ev.abs_tick;
            if let TrackEventPayload::Channel { channel, .. } = ev.payload {
                actual_channel_events += 1;
                if track_pos == 0 && config.preserve_empty_conductor {
                    return Err(SmfSplitError::InvariantViolation {
                        reason: String::from("元事件指挥轨（轨道 0）不允许包含通道事件"),
                    });
                }
                match assigned_channel {
                    None => assigned_channel = Some(channel),
                    Some(expected) if expected != channel => {
                        return Err(SmfSplitError::InvariantViolation {
                            reason: format!(
                                "输出轨道 {track_pos} 发生跨通道混杂：通道 {expected} 与通道 {channel}"
                            ),
                        });
                    }
                    Some(_) => {}
                }
            }
        }
        if config.enforce_end_of_track {
            let last_is_eot = track.events.last().is_some_and(|ev| {
                matches!(
                    ev.payload,
                    TrackEventPayload::Meta(MetaEventKind::EndOfTrack)
                )
            });
            if !last_is_eot {
                return Err(SmfSplitError::InvariantViolation {
                    reason: format!("输出轨道 {track_pos} 缺少末尾 EndOfTrack 元事件"),
                });
            }
        }
    }

    if expected_channel_events != actual_channel_events {
        return Err(SmfSplitError::InvariantViolation {
            reason: format!(
                "通道事件不守恒：预期 {expected_channel_events} 条，实际 {actual_channel_events} 条"
            ),
        });
    }
    Ok(())
}

pub fn summarize_split_zh(result: &SplitResult) -> String {
    format!(
        "拆轨完成：源轨 {} 条 -> 输出 Type 1 共 {} 条（元事件 {} 条，通道轨 {} 条，迁移通道事件 {} 条，丢弃 {} 条，去重元事件 {} 条，解决冲突 {} 处，未闭合音符 {} 个，告警 {} 条）",
        result.stats.source_track_count,
        result.stats.output_track_count,
        result.stats.conductor_meta_count,
        result.stats.channel_track_count,
        result.stats.moved_channel_events,
        result.stats.dropped_channel_events,
        result.stats.deduplicated_meta_count,
        result.stats.resolved_conflict_count,
        result.stats.unclosed_note_count,
        result.warnings.len()
    )
}

#[cfg(test)]
mod tests;
