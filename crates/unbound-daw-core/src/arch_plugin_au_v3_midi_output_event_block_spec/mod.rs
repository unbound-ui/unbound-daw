use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiOutputBlockError {
    InvalidBufferConfig(&'static str),
    InvalidCableIndex {
        cable: u8,
        max_cable: u8,
    },
    EmptyMidiPayload,
    PayloadTooLarge {
        length: usize,
        max_length: usize,
    },
    MalformedMidiStatus {
        status: u8,
    },
    DataByteOutOfRange {
        index: usize,
        value: u8,
    },
    InvalidPayloadLength {
        status: u8,
        required: usize,
        actual: usize,
    },
    TimestampBeforeBlock {
        event_time: i64,
        block_start: i64,
    },
    TimestampAfterBlock {
        event_time: i64,
        block_end: i64,
    },
    BufferCapacityExceeded {
        capacity: usize,
        attempted: usize,
    },
    SysexLimitExceeded {
        max_bytes: usize,
        actual_bytes: usize,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBlockFrames {
        frames: u32,
    },
    BlockNotActive,
    OverflowDetected(&'static str),
}

impl fmt::Display for MidiOutputBlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBufferConfig(reason) => write!(f, "缓冲区配置无效：{reason}"),
            Self::InvalidCableIndex { cable, max_cable } => {
                write!(f, "线缆编号越界：实际为 {cable}，允许范围为 0..{max_cable}")
            }
            Self::EmptyMidiPayload => write!(f, "MIDI 输出事件载荷不能为空"),
            Self::PayloadTooLarge { length, max_length } => {
                write!(
                    f,
                    "MIDI 事件长度超出上限：实际 {length} 字节，上限 {max_length} 字节"
                )
            }
            Self::MalformedMidiStatus { status } => {
                write!(f, "非法的 MIDI 状态字节：0x{status:02X}")
            }
            Self::DataByteOutOfRange { index, value } => {
                write!(f, "MIDI 数据字节越界：索引 {index} 处值为 0x{value:02X}")
            }
            Self::InvalidPayloadLength {
                status,
                required,
                actual,
            } => write!(
                f,
                "MIDI 消息长度不匹配：状态 0x{status:02X} 期望 {required} 字节，实际 {actual} 字节"
            ),
            Self::TimestampBeforeBlock {
                event_time,
                block_start,
            } => write!(
                f,
                "事件时间戳早于当前块起点：事件 {event_time}，块起点 {block_start}"
            ),
            Self::TimestampAfterBlock {
                event_time,
                block_end,
            } => write!(
                f,
                "事件时间戳超出当前块终点：事件 {event_time}，块终点 {block_end}"
            ),
            Self::BufferCapacityExceeded {
                capacity,
                attempted,
            } => write!(
                f,
                "事件缓冲区已满：容量 {capacity}，尝试写入第 {attempted} 条"
            ),
            Self::SysexLimitExceeded {
                max_bytes,
                actual_bytes,
            } => write!(
                f,
                "SysEx 消息超出上限：实际 {actual_bytes} 字节，上限 {max_bytes} 字节"
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "无效的采样率：{sample_rate_hz} Hz")
            }
            Self::InvalidBlockFrames { frames } => write!(f, "无效的块帧数：{frames}"),
            Self::BlockNotActive => write!(f, "当前没有激活的音频处理块窗口"),
            Self::OverflowDetected(context) => write!(f, "时间戳或计数运算溢出：{context}"),
        }
    }
}

impl Error for MidiOutputBlockError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimestampPolicy {
    ClampToBlock,
    RejectOutOfRange,
    CarryLateToNextBlock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverflowPolicy {
    RejectNew,
    DropOldest,
    DropLowestPriority,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunningStatusPolicy {
    RejectRunningStatus,
    ExpandWithLastStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiMessageKind {
    NoteOff,
    NoteOn,
    PolyAftertouch,
    ControlChange,
    ProgramChange,
    ChannelAftertouch,
    PitchBend,
    SysEx,
    SystemCommon,
    SystemRealTime,
}

impl MidiMessageKind {
    pub fn code(self) -> u8 {
        match self {
            Self::NoteOff => 0,
            Self::NoteOn => 1,
            Self::PolyAftertouch => 2,
            Self::ControlChange => 3,
            Self::ProgramChange => 4,
            Self::ChannelAftertouch => 5,
            Self::PitchBend => 6,
            Self::SysEx => 7,
            Self::SystemCommon => 8,
            Self::SystemRealTime => 9,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiEventPriority {
    Critical,
    High,
    Normal,
    Low,
}

impl MidiEventPriority {
    pub fn rank(self) -> u8 {
        match self {
            Self::Critical => 0,
            Self::High => 1,
            Self::Normal => 2,
            Self::Low => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffsetDecision {
    WithinBlock { offset_frames: u32, clamped: bool },
    CarryOverToNextBlock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiOutputBlockConfig {
    pub max_cables: u8,
    pub max_events_per_block: usize,
    pub max_event_bytes: usize,
    pub max_sysex_bytes: usize,
    pub timestamp_policy: TimestampPolicy,
    pub overflow_policy: OverflowPolicy,
    pub running_status_policy: RunningStatusPolicy,
    pub preserve_note_off_on_overflow: bool,
    pub deduplicate_identical_realtime: bool,
    pub sample_rate_hz: u32,
}

impl Default for MidiOutputBlockConfig {
    fn default() -> Self {
        Self {
            max_cables: 16,
            max_events_per_block: 1024,
            max_event_bytes: 1024,
            max_sysex_bytes: 4096,
            timestamp_policy: TimestampPolicy::ClampToBlock,
            overflow_policy: OverflowPolicy::DropLowestPriority,
            running_status_policy: RunningStatusPolicy::RejectRunningStatus,
            preserve_note_off_on_overflow: true,
            deduplicate_identical_realtime: true,
            sample_rate_hz: 48_000,
        }
    }
}

impl MidiOutputBlockConfig {
    pub fn validate(&self) -> Result<(), MidiOutputBlockError> {
        if self.max_cables == 0 || self.max_cables > 16 {
            return Err(MidiOutputBlockError::InvalidBufferConfig(
                "max_cables 必须在 1..=16 之间",
            ));
        }
        if self.max_events_per_block == 0 {
            return Err(MidiOutputBlockError::InvalidBufferConfig(
                "max_events_per_block 必须大于 0",
            ));
        }
        if self.max_event_bytes < 3 || self.max_event_bytes > 65_536 {
            return Err(MidiOutputBlockError::InvalidBufferConfig(
                "max_event_bytes 必须在 3..=65536 之间",
            ));
        }
        if self.max_sysex_bytes < 2 || self.max_sysex_bytes > 65_536 {
            return Err(MidiOutputBlockError::InvalidBufferConfig(
                "max_sysex_bytes 必须在 2..=65536 之间",
            ));
        }
        if self.sample_rate_hz == 0 {
            return Err(MidiOutputBlockError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockWindow {
    pub start_sample_time: i64,
    pub frame_count: u32,
}

impl BlockWindow {
    pub fn new(start_sample_time: i64, frame_count: u32) -> Result<Self, MidiOutputBlockError> {
        if frame_count == 0 {
            return Err(MidiOutputBlockError::InvalidBlockFrames {
                frames: frame_count,
            });
        }
        let _ = start_sample_time
            .checked_add(i64::from(frame_count))
            .ok_or(MidiOutputBlockError::OverflowDetected("计算块结束采样点"))?;
        Ok(Self {
            start_sample_time,
            frame_count,
        })
    }

    pub fn end_sample_time(self) -> Result<i64, MidiOutputBlockError> {
        self.start_sample_time
            .checked_add(i64::from(self.frame_count))
            .ok_or(MidiOutputBlockError::OverflowDetected("计算块结束采样点"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawMidiOutputEvent {
    pub event_sample_time: i64,
    pub cable: u8,
    pub bytes: Vec<u8>,
    pub source_sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedMidiEvent {
    pub block_offset_frames: u32,
    pub original_sample_time: i64,
    pub cable: u8,
    pub kind: MidiMessageKind,
    pub channel: Option<u8>,
    pub priority: MidiEventPriority,
    pub bytes: Vec<u8>,
    pub sequence: u64,
    pub was_clamped: bool,
    pub expanded_running_status: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MidiOutputBlockStats {
    pub received_count: u64,
    pub emitted_count: u64,
    pub carried_over_count: u64,
    pub clamped_count: u64,
    pub dropped_count: u64,
    pub deduped_realtime_count: u64,
    pub running_status_expanded_count: u64,
    pub by_cable_counts: BTreeMap<u8, u64>,
    pub by_kind_counts: BTreeMap<u8, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockFlushReport {
    pub window: BlockWindow,
    pub events: Vec<NormalizedMidiEvent>,
    pub stats: MidiOutputBlockStats,
    pub active_cables: BTreeSet<u8>,
}

pub fn channel_message_len(status: u8) -> Option<usize> {
    match status & 0xF0 {
        0x80 | 0x90 | 0xA0 | 0xB0 | 0xE0 => Some(3),
        0xC0 | 0xD0 => Some(2),
        _ => None,
    }
}

fn system_common_len(status: u8) -> Option<usize> {
    match status {
        0xF1 | 0xF3 => Some(2),
        0xF2 => Some(3),
        0xF6 => Some(1),
        _ => None,
    }
}

fn is_all_notes_or_sound_off(bytes: &[u8]) -> bool {
    bytes.len() == 3 && (bytes[0] & 0xF0) == 0xB0 && (bytes[1] == 120 || bytes[1] == 123)
}

pub fn classify_midi_message(
    bytes: &[u8],
) -> Result<(MidiMessageKind, Option<u8>, MidiEventPriority), MidiOutputBlockError> {
    if bytes.is_empty() {
        return Err(MidiOutputBlockError::EmptyMidiPayload);
    }
    let status = bytes[0];
    if status < 0x80 {
        return Err(MidiOutputBlockError::MalformedMidiStatus { status });
    }
    if status >= 0xF8 {
        if bytes.len() != 1 {
            return Err(MidiOutputBlockError::InvalidPayloadLength {
                status,
                required: 1,
                actual: bytes.len(),
            });
        }
        return Ok((
            MidiMessageKind::SystemRealTime,
            None,
            MidiEventPriority::Critical,
        ));
    }
    if status == 0xF0 {
        if bytes.len() < 2 || bytes[bytes.len() - 1] != 0xF7 {
            return Err(MidiOutputBlockError::MalformedMidiStatus { status });
        }
        for (idx, byte) in bytes[1..bytes.len() - 1].iter().enumerate() {
            if *byte >= 0x80 {
                return Err(MidiOutputBlockError::DataByteOutOfRange {
                    index: idx + 1,
                    value: *byte,
                });
            }
        }
        return Ok((MidiMessageKind::SysEx, None, MidiEventPriority::Low));
    }
    if status >= 0xF1 {
        let Some(required) = system_common_len(status) else {
            return Err(MidiOutputBlockError::MalformedMidiStatus { status });
        };
        if bytes.len() != required {
            return Err(MidiOutputBlockError::InvalidPayloadLength {
                status,
                required,
                actual: bytes.len(),
            });
        }
        for (idx, byte) in bytes[1..].iter().enumerate() {
            if *byte >= 0x80 {
                return Err(MidiOutputBlockError::DataByteOutOfRange {
                    index: idx + 1,
                    value: *byte,
                });
            }
        }
        return Ok((MidiMessageKind::SystemCommon, None, MidiEventPriority::High));
    }
    let Some(required) = channel_message_len(status) else {
        return Err(MidiOutputBlockError::MalformedMidiStatus { status });
    };
    if bytes.len() != required {
        return Err(MidiOutputBlockError::InvalidPayloadLength {
            status,
            required,
            actual: bytes.len(),
        });
    }
    for (idx, byte) in bytes[1..].iter().enumerate() {
        if *byte >= 0x80 {
            return Err(MidiOutputBlockError::DataByteOutOfRange {
                index: idx + 1,
                value: *byte,
            });
        }
    }
    let channel = Some(status & 0x0F);
    let kind_and_priority = match status & 0xF0 {
        0x80 => (MidiMessageKind::NoteOff, MidiEventPriority::Critical),
        0x90 => {
            if bytes[2] == 0 {
                (MidiMessageKind::NoteOff, MidiEventPriority::Critical)
            } else {
                (MidiMessageKind::NoteOn, MidiEventPriority::High)
            }
        }
        0xA0 => (MidiMessageKind::PolyAftertouch, MidiEventPriority::Low),
        0xB0 => {
            if is_all_notes_or_sound_off(bytes) {
                (MidiMessageKind::ControlChange, MidiEventPriority::Critical)
            } else {
                (MidiMessageKind::ControlChange, MidiEventPriority::Normal)
            }
        }
        0xC0 => (MidiMessageKind::ProgramChange, MidiEventPriority::High),
        0xD0 => (MidiMessageKind::ChannelAftertouch, MidiEventPriority::Low),
        0xE0 => (MidiMessageKind::PitchBend, MidiEventPriority::Normal),
        _ => return Err(MidiOutputBlockError::MalformedMidiStatus { status }),
    };
    Ok((kind_and_priority.0, channel, kind_and_priority.1))
}

pub fn compute_event_offset(
    event_time: i64,
    window: BlockWindow,
    policy: TimestampPolicy,
) -> Result<OffsetDecision, MidiOutputBlockError> {
    let block_end = window.end_sample_time()?;
    if event_time < window.start_sample_time {
        return match policy {
            TimestampPolicy::RejectOutOfRange => Err(MidiOutputBlockError::TimestampBeforeBlock {
                event_time,
                block_start: window.start_sample_time,
            }),
            TimestampPolicy::ClampToBlock | TimestampPolicy::CarryLateToNextBlock => {
                Ok(OffsetDecision::WithinBlock {
                    offset_frames: 0,
                    clamped: true,
                })
            }
        };
    }
    if event_time >= block_end {
        return match policy {
            TimestampPolicy::RejectOutOfRange => Err(MidiOutputBlockError::TimestampAfterBlock {
                event_time,
                block_end,
            }),
            TimestampPolicy::ClampToBlock => Ok(OffsetDecision::WithinBlock {
                offset_frames: window.frame_count - 1,
                clamped: true,
            }),
            TimestampPolicy::CarryLateToNextBlock => Ok(OffsetDecision::CarryOverToNextBlock),
        };
    }
    let delta = event_time
        .checked_sub(window.start_sample_time)
        .ok_or(MidiOutputBlockError::OverflowDetected("计算块内偏移量"))?;
    let offset_frames = u32::try_from(delta)
        .map_err(|_| MidiOutputBlockError::OverflowDetected("块内偏移量超出 u32"))?;
    Ok(OffsetDecision::WithinBlock {
        offset_frames,
        clamped: false,
    })
}

pub fn sort_normalized_events(events: &mut [NormalizedMidiEvent]) {
    events.sort_by(|left, right| {
        left.block_offset_frames
            .cmp(&right.block_offset_frames)
            .then_with(|| left.cable.cmp(&right.cable))
            .then_with(|| left.priority.rank().cmp(&right.priority.rank()))
            .then_with(|| left.sequence.cmp(&right.sequence))
    });
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01B3);
    }
    hash
}

#[derive(Debug, Clone)]
pub struct AuV3MidiOutputBuffer {
    config: MidiOutputBlockConfig,
    next_sequence: u64,
    last_status_by_cable: BTreeMap<u8, u8>,
    current_window: Option<BlockWindow>,
    staged_events: Vec<NormalizedMidiEvent>,
    carry_over_events: Vec<RawMidiOutputEvent>,
    stats: MidiOutputBlockStats,
}

impl AuV3MidiOutputBuffer {
    pub fn new(config: MidiOutputBlockConfig) -> Result<Self, MidiOutputBlockError> {
        config.validate()?;
        Ok(Self {
            config,
            next_sequence: 0,
            last_status_by_cable: BTreeMap::new(),
            current_window: None,
            staged_events: Vec::new(),
            carry_over_events: Vec::new(),
            stats: MidiOutputBlockStats::default(),
        })
    }

    pub fn config(&self) -> &MidiOutputBlockConfig {
        &self.config
    }

    pub fn pending_carry_over_len(&self) -> usize {
        self.carry_over_events.len()
    }

    pub fn staged_len(&self) -> usize {
        self.staged_events.len()
    }

    pub fn clear_all(&mut self) {
        self.last_status_by_cable.clear();
        self.current_window = None;
        self.staged_events.clear();
        self.carry_over_events.clear();
        self.stats = MidiOutputBlockStats::default();
    }

    pub fn begin_block(&mut self, window: BlockWindow) -> Result<usize, MidiOutputBlockError> {
        let _ = window.end_sample_time()?;
        self.current_window = Some(window);
        self.staged_events.clear();
        self.stats = MidiOutputBlockStats::default();

        let pending = std::mem::take(&mut self.carry_over_events);
        let mut drained = 0usize;
        for raw in pending {
            let decision =
                compute_event_offset(raw.event_sample_time, window, self.config.timestamp_policy)?;
            match decision {
                OffsetDecision::CarryOverToNextBlock => {
                    self.carry_over_events.push(raw);
                }
                OffsetDecision::WithinBlock {
                    offset_frames,
                    clamped,
                } => {
                    let (bytes, expanded) = self.normalize_payload(raw.cable, &raw.bytes)?;
                    let (kind, channel, priority) = classify_midi_message(&bytes)?;
                    let event = NormalizedMidiEvent {
                        block_offset_frames: offset_frames,
                        original_sample_time: raw.event_sample_time,
                        cable: raw.cable,
                        kind,
                        channel,
                        priority,
                        bytes,
                        sequence: raw.source_sequence,
                        was_clamped: clamped,
                        expanded_running_status: expanded,
                    };
                    if self.admit_event(event)? {
                        if clamped {
                            self.stats.clamped_count = self.stats.clamped_count.saturating_add(1);
                        }
                        if expanded {
                            self.stats.running_status_expanded_count =
                                self.stats.running_status_expanded_count.saturating_add(1);
                        }
                        drained += 1;
                    }
                }
            }
        }
        Ok(drained)
    }

    pub fn push_raw(
        &mut self,
        event_sample_time: i64,
        cable: u8,
        bytes: &[u8],
    ) -> Result<bool, MidiOutputBlockError> {
        let window = self
            .current_window
            .ok_or(MidiOutputBlockError::BlockNotActive)?;
        if cable >= self.config.max_cables {
            return Err(MidiOutputBlockError::InvalidCableIndex {
                cable,
                max_cable: self.config.max_cables,
            });
        }
        if bytes.is_empty() {
            return Err(MidiOutputBlockError::EmptyMidiPayload);
        }
        let is_sysex = bytes[0] == 0xF0;
        if is_sysex {
            if bytes.len() > self.config.max_sysex_bytes {
                return Err(MidiOutputBlockError::SysexLimitExceeded {
                    max_bytes: self.config.max_sysex_bytes,
                    actual_bytes: bytes.len(),
                });
            }
        } else if bytes.len() > self.config.max_event_bytes {
            return Err(MidiOutputBlockError::PayloadTooLarge {
                length: bytes.len(),
                max_length: self.config.max_event_bytes,
            });
        }

        let seq = self.next_sequence;
        self.next_sequence = self
            .next_sequence
            .checked_add(1)
            .ok_or(MidiOutputBlockError::OverflowDetected("事件序号溢出"))?;
        self.stats.received_count = self.stats.received_count.saturating_add(1);

        let (normalized_bytes, expanded) = self.normalize_payload(cable, bytes)?;
        let (kind, channel, priority) = classify_midi_message(&normalized_bytes)?;

        if normalized_bytes[0] < 0xF0 {
            self.last_status_by_cable.insert(cable, normalized_bytes[0]);
        } else if normalized_bytes[0] < 0xF8 {
            self.last_status_by_cable.remove(&cable);
        }

        let decision =
            compute_event_offset(event_sample_time, window, self.config.timestamp_policy)?;
        match decision {
            OffsetDecision::CarryOverToNextBlock => {
                self.carry_over_events.push(RawMidiOutputEvent {
                    event_sample_time,
                    cable,
                    bytes: normalized_bytes,
                    source_sequence: seq,
                });
                self.stats.carried_over_count = self.stats.carried_over_count.saturating_add(1);
                Ok(false)
            }
            OffsetDecision::WithinBlock {
                offset_frames,
                clamped,
            } => {
                let event = NormalizedMidiEvent {
                    block_offset_frames: offset_frames,
                    original_sample_time: event_sample_time,
                    cable,
                    kind,
                    channel,
                    priority,
                    bytes: normalized_bytes,
                    sequence: seq,
                    was_clamped: clamped,
                    expanded_running_status: expanded,
                };
                if self.admit_event(event)? {
                    if clamped {
                        self.stats.clamped_count = self.stats.clamped_count.saturating_add(1);
                    }
                    if expanded {
                        self.stats.running_status_expanded_count =
                            self.stats.running_status_expanded_count.saturating_add(1);
                    }
                    Ok(true)
                } else {
                    Ok(false)
                }
            }
        }
    }

    pub fn flush_sorted(&mut self) -> Result<BlockFlushReport, MidiOutputBlockError> {
        let window = self
            .current_window
            .take()
            .ok_or(MidiOutputBlockError::BlockNotActive)?;
        let mut events = std::mem::take(&mut self.staged_events);
        sort_normalized_events(&mut events);

        let mut deduped = Vec::with_capacity(events.len());
        let mut seen_realtime: BTreeSet<(u32, u8, u8)> = BTreeSet::new();
        for event in events {
            if self.config.deduplicate_identical_realtime
                && event.kind == MidiMessageKind::SystemRealTime
                && event.bytes.len() == 1
            {
                let key = (event.block_offset_frames, event.cable, event.bytes[0]);
                if !seen_realtime.insert(key) {
                    self.stats.deduped_realtime_count =
                        self.stats.deduped_realtime_count.saturating_add(1);
                    continue;
                }
            }
            deduped.push(event);
        }

        let mut active_cables = BTreeSet::new();
        let mut by_cable_counts = BTreeMap::new();
        let mut by_kind_counts = BTreeMap::new();
        for event in &deduped {
            active_cables.insert(event.cable);
            let cable_entry = by_cable_counts.entry(event.cable).or_insert(0u64);
            *cable_entry = cable_entry.saturating_add(1);
            let kind_entry = by_kind_counts.entry(event.kind.code()).or_insert(0u64);
            *kind_entry = kind_entry.saturating_add(1);
        }

        let mut stats = std::mem::take(&mut self.stats);
        stats.emitted_count = u64::try_from(deduped.len())
            .map_err(|_| MidiOutputBlockError::OverflowDetected("输出事件计数溢出"))?;
        stats.by_cable_counts = by_cable_counts;
        stats.by_kind_counts = by_kind_counts;

        Ok(BlockFlushReport {
            window,
            events: deduped,
            stats,
            active_cables,
        })
    }

    pub fn block_audit_fingerprint(&self, report: &BlockFlushReport) -> u64 {
        let mut hash = 0xCBF2_9CE4_8422_2325u64;
        hash = fnv1a_update(hash, &report.window.start_sample_time.to_le_bytes());
        hash = fnv1a_update(hash, &report.window.frame_count.to_le_bytes());
        for event in &report.events {
            hash = fnv1a_update(hash, &event.block_offset_frames.to_le_bytes());
            hash = fnv1a_update(
                hash,
                &[event.cable, event.kind.code(), event.priority.rank()],
            );
            hash = fnv1a_update(hash, &event.bytes);
        }
        hash
    }

    fn normalize_payload(
        &self,
        cable: u8,
        bytes: &[u8],
    ) -> Result<(Vec<u8>, bool), MidiOutputBlockError> {
        if bytes.is_empty() {
            return Err(MidiOutputBlockError::EmptyMidiPayload);
        }
        if bytes[0] >= 0x80 {
            return Ok((bytes.to_vec(), false));
        }
        match self.config.running_status_policy {
            RunningStatusPolicy::RejectRunningStatus => {
                Err(MidiOutputBlockError::MalformedMidiStatus { status: bytes[0] })
            }
            RunningStatusPolicy::ExpandWithLastStatus => {
                let Some(last_status) = self.last_status_by_cable.get(&cable).copied() else {
                    return Err(MidiOutputBlockError::MalformedMidiStatus { status: bytes[0] });
                };
                let mut expanded = Vec::with_capacity(bytes.len() + 1);
                expanded.push(last_status);
                expanded.extend_from_slice(bytes);
                Ok((expanded, true))
            }
        }
    }

    fn admit_event(&mut self, event: NormalizedMidiEvent) -> Result<bool, MidiOutputBlockError> {
        if self.staged_events.len() < self.config.max_events_per_block {
            self.staged_events.push(event);
            return Ok(true);
        }
        match self.config.overflow_policy {
            OverflowPolicy::RejectNew => Err(MidiOutputBlockError::BufferCapacityExceeded {
                capacity: self.config.max_events_per_block,
                attempted: self.staged_events.len() + 1,
            }),
            OverflowPolicy::DropOldest => {
                if let Some(pos) = self.find_oldest_droppable_index() {
                    self.staged_events.remove(pos);
                    self.stats.dropped_count = self.stats.dropped_count.saturating_add(1);
                    self.staged_events.push(event);
                    Ok(true)
                } else {
                    self.stats.dropped_count = self.stats.dropped_count.saturating_add(1);
                    Ok(false)
                }
            }
            OverflowPolicy::DropLowestPriority => {
                if let Some(pos) = self.find_lowest_priority_droppable_index() {
                    let candidate_rank = self.staged_events[pos].priority.rank();
                    if event.priority.rank() <= candidate_rank {
                        self.staged_events.remove(pos);
                        self.stats.dropped_count = self.stats.dropped_count.saturating_add(1);
                        self.staged_events.push(event);
                        Ok(true)
                    } else {
                        self.stats.dropped_count = self.stats.dropped_count.saturating_add(1);
                        Ok(false)
                    }
                } else {
                    self.stats.dropped_count = self.stats.dropped_count.saturating_add(1);
                    Ok(false)
                }
            }
        }
    }

    fn is_protected_on_overflow(&self, event: &NormalizedMidiEvent) -> bool {
        self.config.preserve_note_off_on_overflow && event.kind == MidiMessageKind::NoteOff
    }

    fn find_oldest_droppable_index(&self) -> Option<usize> {
        let mut best: Option<(usize, u64)> = None;
        for (idx, event) in self.staged_events.iter().enumerate() {
            if self.is_protected_on_overflow(event) {
                continue;
            }
            match best {
                None => best = Some((idx, event.sequence)),
                Some((_, best_seq)) if event.sequence < best_seq => {
                    best = Some((idx, event.sequence));
                }
                _ => {}
            }
        }
        best.map(|(idx, _)| idx)
    }

    fn find_lowest_priority_droppable_index(&self) -> Option<usize> {
        let mut best: Option<(usize, u8, u64)> = None;
        for (idx, event) in self.staged_events.iter().enumerate() {
            if self.is_protected_on_overflow(event) {
                continue;
            }
            let rank = event.priority.rank();
            match best {
                None => best = Some((idx, rank, event.sequence)),
                Some((_, best_rank, best_seq))
                    if rank > best_rank || (rank == best_rank && event.sequence < best_seq) =>
                {
                    best = Some((idx, rank, event.sequence));
                }
                _ => {}
            }
        }
        best.map(|(idx, _, _)| idx)
    }
}

#[cfg(test)]
mod tests;
