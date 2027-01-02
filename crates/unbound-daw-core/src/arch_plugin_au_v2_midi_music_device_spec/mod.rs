use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuV2MidiError {
    InvalidConfig(String),
    OffsetOutOfRange {
        offset: u32,
        block_frames: u32,
    },
    ChannelOutOfRange {
        channel: u8,
    },
    DataByteOutOfRange {
        field: &'static str,
        value: u8,
    },
    PitchBendOutOfRange {
        value: u16,
    },
    QueueCapacityExceeded {
        max_events: usize,
    },
    OffsetBucketExceeded {
        offset: u32,
        max_per_offset: usize,
    },
    UnsupportedStatusByte {
        status: u8,
    },
    InvalidSysExFrame(String),
    SysExLengthExceeded {
        length: usize,
        max_bytes: usize,
    },
    SysExChunkTooLarge {
        length: usize,
        max_chunk: usize,
    },
    SysExUnexpectedContinuation {
        session_id: u64,
    },
    SysExSequenceMismatch {
        session_id: u64,
        expected: u32,
        actual: u32,
    },
    SysExSessionConflict {
        session_id: u64,
    },
    SysExIncomplete {
        session_id: u64,
    },
    ActiveVoiceLimitExceeded {
        max_voices: usize,
    },
    DuplicateActiveNote {
        channel: u8,
        note: u8,
    },
    NoteNotActive {
        channel: u8,
        note: u8,
    },
    InvalidSliceRange {
        start: u32,
        end: u32,
    },
}

impl fmt::Display for AuV2MidiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "无效队列配置：{msg}"),
            Self::OffsetOutOfRange {
                offset,
                block_frames,
            } => write!(f, "采样偏移 {offset} 超出渲染块范围 0..{block_frames}"),
            Self::ChannelOutOfRange { channel } => {
                write!(f, "MIDI 通道编号 {channel} 超出有效范围 0..=15")
            }
            Self::DataByteOutOfRange { field, value } => {
                write!(f, "字段 {field} 的数值 {value} 超出 7 位范围 0..=127")
            }
            Self::PitchBendOutOfRange { value } => {
                write!(f, "弯音轮数值 {value} 超出 14 位范围 0..=16383")
            }
            Self::QueueCapacityExceeded { max_events } => {
                write!(f, "队列事件数量已达渲染块上限 {max_events}")
            }
            Self::OffsetBucketExceeded {
                offset,
                max_per_offset,
            } => write!(f, "采样偏移 {offset} 的事件数量已达上限 {max_per_offset}"),
            Self::UnsupportedStatusByte { status } => {
                write!(f, "不支持的 MIDI 状态字节 0x{status:02X}")
            }
            Self::InvalidSysExFrame(msg) => write!(f, "SysEx 帧格式错误：{msg}"),
            Self::SysExLengthExceeded { length, max_bytes } => {
                write!(f, "SysEx 负载长度 {length} 超出上限 {max_bytes}")
            }
            Self::SysExChunkTooLarge { length, max_chunk } => {
                write!(f, "SysEx 分片长度 {length} 超出上限 {max_chunk}")
            }
            Self::SysExUnexpectedContinuation { session_id } => {
                write!(f, "收到未开启的 SysEx 续传分片，会话编号 {session_id}")
            }
            Self::SysExSequenceMismatch {
                session_id,
                expected,
                actual,
            } => write!(
                f,
                "SysEx 会话 {session_id} 分片序号不连续，预期 {expected}，实际 {actual}"
            ),
            Self::SysExSessionConflict { session_id } => {
                write!(f, "SysEx 会话 {session_id} 已存在未完成的传输")
            }
            Self::SysExIncomplete { session_id } => {
                write!(f, "SysEx 会话 {session_id} 分片尚未闭合")
            }
            Self::ActiveVoiceLimitExceeded { max_voices } => {
                write!(f, "同时激活的音符数量超出上限 {max_voices}")
            }
            Self::DuplicateActiveNote { channel, note } => {
                write!(f, "通道 {channel} 音符 {note} 处于重复触发状态")
            }
            Self::NoteNotActive { channel, note } => {
                write!(f, "通道 {channel} 音符 {note} 未处于激活状态")
            }
            Self::InvalidSliceRange { start, end } => {
                write!(f, "采样切片区间无效：起始 {start}，结束 {end}")
            }
        }
    }
}

impl std::error::Error for AuV2MidiError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuV2QueueConfig {
    pub block_frames: u32,
    pub max_events_per_block: usize,
    pub max_events_per_offset: usize,
    pub max_sysex_bytes: usize,
    pub max_sysex_chunk_bytes: usize,
    pub max_active_voices: usize,
    pub allow_note_retrigger: bool,
    pub sample_rate_hz: u32,
}

impl Default for AuV2QueueConfig {
    fn default() -> Self {
        Self {
            block_frames: 512,
            max_events_per_block: 1024,
            max_events_per_offset: 64,
            max_sysex_bytes: 4096,
            max_sysex_chunk_bytes: 256,
            max_active_voices: 128,
            allow_note_retrigger: true,
            sample_rate_hz: 48_000,
        }
    }
}

impl AuV2QueueConfig {
    pub fn validate(&self) -> Result<(), AuV2MidiError> {
        if self.block_frames == 0 {
            return Err(AuV2MidiError::InvalidConfig(
                "渲染块帧数必须大于 0".to_string(),
            ));
        }
        if self.max_events_per_block == 0 {
            return Err(AuV2MidiError::InvalidConfig(
                "单渲染块最大事件数必须大于 0".to_string(),
            ));
        }
        if self.max_events_per_offset == 0 {
            return Err(AuV2MidiError::InvalidConfig(
                "单采样偏移最大事件数必须大于 0".to_string(),
            ));
        }
        if self.max_events_per_offset > self.max_events_per_block {
            return Err(AuV2MidiError::InvalidConfig(
                "单采样偏移最大事件数不得超过单渲染块上限".to_string(),
            ));
        }
        if self.max_sysex_bytes < 2 {
            return Err(AuV2MidiError::InvalidConfig(
                "SysEx 最大长度至少为 2 字节".to_string(),
            ));
        }
        if self.max_sysex_chunk_bytes == 0 {
            return Err(AuV2MidiError::InvalidConfig(
                "SysEx 分片上限必须大于 0".to_string(),
            ));
        }
        if self.max_sysex_chunk_bytes > self.max_sysex_bytes {
            return Err(AuV2MidiError::InvalidConfig(
                "SysEx 分片上限不得超过总长度上限".to_string(),
            ));
        }
        if self.max_active_voices == 0 {
            return Err(AuV2MidiError::InvalidConfig(
                "最大同时发声数必须大于 0".to_string(),
            ));
        }
        if self.sample_rate_hz == 0 {
            return Err(AuV2MidiError::InvalidConfig("采样率必须大于 0".to_string()));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuV2MidiKind {
    NoteOff {
        note: u8,
        velocity: u8,
    },
    NoteOn {
        note: u8,
        velocity: u8,
    },
    PolyPressure {
        note: u8,
        pressure: u8,
    },
    ControlChange {
        controller: u8,
        value: u8,
    },
    ProgramChange {
        program: u8,
    },
    ChannelPressure {
        pressure: u8,
    },
    PitchBend {
        value: u16,
    },
    AllNotesOff,
    AllSoundOff,
    ResetAllControllers,
    SysExChunk {
        session_id: u64,
        seq: u32,
        payload: Vec<u8>,
        is_last: bool,
    },
}

impl AuV2MidiKind {
    pub fn validate(&self, max_sysex_chunk_bytes: usize) -> Result<(), AuV2MidiError> {
        match self {
            Self::NoteOff { note, velocity } => {
                check_7bit("音符编号", *note)?;
                check_7bit("释放力度", *velocity)?;
            }
            Self::NoteOn { note, velocity } => {
                check_7bit("音符编号", *note)?;
                check_7bit("触发力度", *velocity)?;
            }
            Self::PolyPressure { note, pressure } => {
                check_7bit("音符编号", *note)?;
                check_7bit("复音触后", *pressure)?;
            }
            Self::ControlChange { controller, value } => {
                check_7bit("控制器编号", *controller)?;
                check_7bit("控制器数值", *value)?;
            }
            Self::ProgramChange { program } => {
                check_7bit("音色编号", *program)?;
            }
            Self::ChannelPressure { pressure } => {
                check_7bit("通道触后", *pressure)?;
            }
            Self::PitchBend { value } => {
                if *value > 16_383 {
                    return Err(AuV2MidiError::PitchBendOutOfRange { value: *value });
                }
            }
            Self::AllNotesOff | Self::AllSoundOff | Self::ResetAllControllers => {}
            Self::SysExChunk { payload, .. } => {
                if payload.is_empty() {
                    return Err(AuV2MidiError::InvalidSysExFrame(
                        "SysEx 分片负载不能为空".to_string(),
                    ));
                }
                if payload.len() > max_sysex_chunk_bytes {
                    return Err(AuV2MidiError::SysExChunkTooLarge {
                        length: payload.len(),
                        max_chunk: max_sysex_chunk_bytes,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn status_byte(&self, channel: u8) -> Result<u8, AuV2MidiError> {
        check_channel(channel)?;
        let high = match self {
            Self::NoteOff { .. } => 0x80,
            Self::NoteOn { .. } => 0x90,
            Self::PolyPressure { .. } => 0xA0,
            Self::ControlChange { .. }
            | Self::AllNotesOff
            | Self::AllSoundOff
            | Self::ResetAllControllers => 0xB0,
            Self::ProgramChange { .. } => 0xC0,
            Self::ChannelPressure { .. } => 0xD0,
            Self::PitchBend { .. } => 0xE0,
            Self::SysExChunk { .. } => 0xF0,
        };
        if high == 0xF0 {
            Ok(0xF0)
        } else {
            Ok(high | channel)
        }
    }

    pub fn data_bytes(&self) -> (u8, u8) {
        match self {
            Self::NoteOff { note, velocity } => (*note, *velocity),
            Self::NoteOn { note, velocity } => (*note, *velocity),
            Self::PolyPressure { note, pressure } => (*note, *pressure),
            Self::ControlChange { controller, value } => (*controller, *value),
            Self::ProgramChange { program } => (*program, 0),
            Self::ChannelPressure { pressure } => (*pressure, 0),
            Self::PitchBend { value } => ((*value & 0x7F) as u8, ((*value >> 7) & 0x7F) as u8),
            Self::AllNotesOff => (123, 0),
            Self::AllSoundOff => (120, 0),
            Self::ResetAllControllers => (121, 0),
            Self::SysExChunk { .. } => (0, 0),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuV2MusicDeviceEvent {
    pub sample_offset: u32,
    pub sequence: u64,
    pub channel: u8,
    pub kind: AuV2MidiKind,
}

impl AuV2MusicDeviceEvent {
    pub fn to_music_device_args(&self) -> Result<(u32, u32, u32, u32), AuV2MidiError> {
        if matches!(self.kind, AuV2MidiKind::SysExChunk { .. }) {
            return Err(AuV2MidiError::InvalidSysExFrame(
                "SysEx 分片不可直接映射为短消息参数".to_string(),
            ));
        }
        let status = self.kind.status_byte(self.channel)?;
        let (d1, d2) = self.kind.data_bytes();
        Ok((
            u32::from(status),
            u32::from(d1),
            u32::from(d2),
            self.sample_offset,
        ))
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct AuV2NoteKey {
    pub channel: u8,
    pub note: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuV2ActiveNote {
    pub velocity: u8,
    pub onset_offset: u32,
    pub sequence: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuV2SysExFrame {
    pub session_id: u64,
    pub sample_offset: u32,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuV2ScheduledDispatch {
    pub sample_offset: u32,
    pub events: Vec<AuV2MusicDeviceEvent>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuV2BlockSummary {
    pub total_events: usize,
    pub distinct_offsets: usize,
    pub note_on_count: usize,
    pub note_off_count: usize,
    pub sysex_chunk_count: usize,
    pub sysex_completed_count: usize,
    pub active_voice_peak: usize,
    pub active_voices_remaining: usize,
    pub pending_sysex_sessions: usize,
    pub retrigger_count: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuV2QueueMetrics {
    pub pending_events: usize,
    pub distinct_offsets: usize,
    pub active_voices: usize,
    pub active_channels: usize,
    pub pending_sysex_sessions: usize,
    pub total_enqueued: u64,
    pub total_dispatched: u64,
    pub total_sysex_completed: u64,
}

#[derive(Clone, Debug)]
struct SysExAssembly {
    next_seq: u32,
    start_offset: u32,
    buffer: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct AuV2MusicDeviceQueue {
    config: AuV2QueueConfig,
    buckets: BTreeMap<u32, Vec<AuV2MusicDeviceEvent>>,
    active_notes: BTreeMap<AuV2NoteKey, AuV2ActiveNote>,
    active_channels: BTreeSet<u8>,
    sysex_sessions: BTreeMap<u64, SysExAssembly>,
    pending_events: usize,
    next_sequence: u64,
    total_enqueued: u64,
    total_dispatched: u64,
    total_sysex_completed: u64,
}

impl AuV2MusicDeviceQueue {
    pub fn new(config: AuV2QueueConfig) -> Result<Self, AuV2MidiError> {
        config.validate()?;
        Ok(Self {
            config,
            buckets: BTreeMap::new(),
            active_notes: BTreeMap::new(),
            active_channels: BTreeSet::new(),
            sysex_sessions: BTreeMap::new(),
            pending_events: 0,
            next_sequence: 1,
            total_enqueued: 0,
            total_dispatched: 0,
            total_sysex_completed: 0,
        })
    }

    pub fn config(&self) -> &AuV2QueueConfig {
        &self.config
    }

    pub fn active_notes(&self) -> &BTreeMap<AuV2NoteKey, AuV2ActiveNote> {
        &self.active_notes
    }

    pub fn active_channels(&self) -> &BTreeSet<u8> {
        &self.active_channels
    }

    pub fn pending_event_count(&self) -> usize {
        self.pending_events
    }

    pub fn pending_sysex_count(&self) -> usize {
        self.sysex_sessions.len()
    }

    pub fn metrics(&self) -> AuV2QueueMetrics {
        AuV2QueueMetrics {
            pending_events: self.pending_events,
            distinct_offsets: self.buckets.len(),
            active_voices: self.active_notes.len(),
            active_channels: self.active_channels.len(),
            pending_sysex_sessions: self.sysex_sessions.len(),
            total_enqueued: self.total_enqueued,
            total_dispatched: self.total_dispatched,
            total_sysex_completed: self.total_sysex_completed,
        }
    }

    pub fn enqueue(
        &mut self,
        sample_offset: u32,
        channel: u8,
        kind: AuV2MidiKind,
    ) -> Result<u64, AuV2MidiError> {
        if sample_offset >= self.config.block_frames {
            return Err(AuV2MidiError::OffsetOutOfRange {
                offset: sample_offset,
                block_frames: self.config.block_frames,
            });
        }
        check_channel(channel)?;
        kind.validate(self.config.max_sysex_chunk_bytes)?;
        if self.pending_events >= self.config.max_events_per_block {
            return Err(AuV2MidiError::QueueCapacityExceeded {
                max_events: self.config.max_events_per_block,
            });
        }
        if let Some(bucket) = self.buckets.get(&sample_offset) {
            if bucket.len() >= self.config.max_events_per_offset {
                return Err(AuV2MidiError::OffsetBucketExceeded {
                    offset: sample_offset,
                    max_per_offset: self.config.max_events_per_offset,
                });
            }
        }
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        let event = AuV2MusicDeviceEvent {
            sample_offset,
            sequence: seq,
            channel,
            kind,
        };
        self.buckets.entry(sample_offset).or_default().push(event);
        self.pending_events += 1;
        self.total_enqueued = self.total_enqueued.saturating_add(1);
        Ok(seq)
    }

    pub fn enqueue_sysex_message(
        &mut self,
        sample_offset: u32,
        channel: u8,
        session_id: u64,
        message: &[u8],
    ) -> Result<Vec<u64>, AuV2MidiError> {
        validate_complete_sysex(message, self.config.max_sysex_bytes)?;
        let chunks = split_sysex_payload(message, self.config.max_sysex_chunk_bytes)?;
        if self.pending_events.saturating_add(chunks.len()) > self.config.max_events_per_block {
            return Err(AuV2MidiError::QueueCapacityExceeded {
                max_events: self.config.max_events_per_block,
            });
        }
        let current_bucket_len = self.buckets.get(&sample_offset).map_or(0, Vec::len);
        if current_bucket_len.saturating_add(chunks.len()) > self.config.max_events_per_offset {
            return Err(AuV2MidiError::OffsetBucketExceeded {
                offset: sample_offset,
                max_per_offset: self.config.max_events_per_offset,
            });
        }
        let mut seqs = Vec::with_capacity(chunks.len());
        let last_idx = chunks.len().saturating_sub(1);
        for (idx, chunk) in chunks.into_iter().enumerate() {
            let kind = AuV2MidiKind::SysExChunk {
                session_id,
                seq: idx as u32,
                payload: chunk,
                is_last: idx == last_idx,
            };
            let id = self.enqueue(sample_offset, channel, kind)?;
            seqs.push(id);
        }
        Ok(seqs)
    }

    pub fn drain_slice(
        &mut self,
        start_offset: u32,
        end_offset_exclusive: u32,
    ) -> Result<Vec<AuV2MusicDeviceEvent>, AuV2MidiError> {
        if start_offset >= end_offset_exclusive || end_offset_exclusive > self.config.block_frames {
            return Err(AuV2MidiError::InvalidSliceRange {
                start: start_offset,
                end: end_offset_exclusive,
            });
        }
        let keys: Vec<u32> = self
            .buckets
            .range(start_offset..end_offset_exclusive)
            .map(|(k, _)| *k)
            .collect();
        let mut out = Vec::new();
        for key in keys {
            if let Some(mut bucket) = self.buckets.remove(&key) {
                bucket.sort_by_key(|ev| ev.sequence);
                self.pending_events = self.pending_events.saturating_sub(bucket.len());
                self.total_dispatched = self.total_dispatched.saturating_add(bucket.len() as u64);
                out.extend(bucket);
            }
        }
        Ok(out)
    }

    pub fn drain_ordered(
        &mut self,
    ) -> Result<
        (
            Vec<AuV2ScheduledDispatch>,
            Vec<AuV2SysExFrame>,
            AuV2BlockSummary,
        ),
        AuV2MidiError,
    > {
        let offsets: Vec<u32> = self.buckets.keys().copied().collect();
        let mut dispatches = Vec::with_capacity(offsets.len());
        let mut completed_sysex = Vec::new();
        let mut total_events = 0usize;
        let mut note_on_count = 0usize;
        let mut note_off_count = 0usize;
        let mut sysex_chunk_count = 0usize;
        let mut active_voice_peak = self.active_notes.len();
        let mut retrigger_count = 0usize;

        for offset in offsets {
            let mut bucket = match self.buckets.remove(&offset) {
                Some(b) => b,
                None => continue,
            };
            bucket.sort_by_key(|ev| (event_priority(&ev.kind), ev.sequence));
            self.pending_events = self.pending_events.saturating_sub(bucket.len());
            self.total_dispatched = self.total_dispatched.saturating_add(bucket.len() as u64);
            total_events += bucket.len();

            let mut offset_events = Vec::with_capacity(bucket.len());
            for ev in bucket {
                match &ev.kind {
                    AuV2MidiKind::NoteOn { note, velocity } => {
                        if *velocity == 0 {
                            self.apply_note_off(ev.channel, *note)?;
                            note_off_count += 1;
                        } else {
                            let retriggered = self.apply_note_on(
                                ev.channel,
                                *note,
                                *velocity,
                                ev.sample_offset,
                                ev.sequence,
                            )?;
                            if retriggered {
                                retrigger_count += 1;
                            }
                            note_on_count += 1;
                        }
                    }
                    AuV2MidiKind::NoteOff { note, .. } => {
                        self.apply_note_off(ev.channel, *note)?;
                        note_off_count += 1;
                    }
                    AuV2MidiKind::AllNotesOff | AuV2MidiKind::AllSoundOff => {
                        self.clear_channel_notes(ev.channel);
                    }
                    AuV2MidiKind::SysExChunk {
                        session_id,
                        seq,
                        payload,
                        is_last,
                    } => {
                        sysex_chunk_count += 1;
                        if let Some(frame) = self.ingest_sysex_chunk(
                            *session_id,
                            *seq,
                            ev.sample_offset,
                            payload,
                            *is_last,
                        )? {
                            completed_sysex.push(frame);
                            self.total_sysex_completed =
                                self.total_sysex_completed.saturating_add(1);
                        }
                    }
                    AuV2MidiKind::PolyPressure { .. }
                    | AuV2MidiKind::ControlChange { .. }
                    | AuV2MidiKind::ProgramChange { .. }
                    | AuV2MidiKind::ChannelPressure { .. }
                    | AuV2MidiKind::PitchBend { .. }
                    | AuV2MidiKind::ResetAllControllers => {}
                }
                if self.active_notes.len() > active_voice_peak {
                    active_voice_peak = self.active_notes.len();
                }
                offset_events.push(ev);
            }
            dispatches.push(AuV2ScheduledDispatch {
                sample_offset: offset,
                events: offset_events,
            });
        }

        let summary = AuV2BlockSummary {
            total_events,
            distinct_offsets: dispatches.len(),
            note_on_count,
            note_off_count,
            sysex_chunk_count,
            sysex_completed_count: completed_sysex.len(),
            active_voice_peak,
            active_voices_remaining: self.active_notes.len(),
            pending_sysex_sessions: self.sysex_sessions.len(),
            retrigger_count,
        };
        Ok((dispatches, completed_sysex, summary))
    }

    pub fn validate_block_invariants(&self) -> Result<(), AuV2MidiError> {
        let mut counted = 0usize;
        for (offset, bucket) in &self.buckets {
            if *offset >= self.config.block_frames {
                return Err(AuV2MidiError::OffsetOutOfRange {
                    offset: *offset,
                    block_frames: self.config.block_frames,
                });
            }
            if bucket.len() > self.config.max_events_per_offset {
                return Err(AuV2MidiError::OffsetBucketExceeded {
                    offset: *offset,
                    max_per_offset: self.config.max_events_per_offset,
                });
            }
            counted += bucket.len();
        }
        if counted != self.pending_events {
            return Err(AuV2MidiError::InvalidConfig(
                "内部待处理事件计数不一致".to_string(),
            ));
        }
        if self.active_notes.len() > self.config.max_active_voices {
            return Err(AuV2MidiError::ActiveVoiceLimitExceeded {
                max_voices: self.config.max_active_voices,
            });
        }
        Ok(())
    }

    pub fn finalize_sysex_check(&self) -> Result<(), AuV2MidiError> {
        if let Some((session_id, _)) = self.sysex_sessions.iter().next() {
            return Err(AuV2MidiError::SysExIncomplete {
                session_id: *session_id,
            });
        }
        Ok(())
    }

    pub fn reset_block(&mut self) {
        self.buckets.clear();
        self.pending_events = 0;
    }

    pub fn reset_all(&mut self) {
        self.buckets.clear();
        self.active_notes.clear();
        self.active_channels.clear();
        self.sysex_sessions.clear();
        self.pending_events = 0;
        self.next_sequence = 1;
        self.total_enqueued = 0;
        self.total_dispatched = 0;
        self.total_sysex_completed = 0;
    }

    fn apply_note_on(
        &mut self,
        channel: u8,
        note: u8,
        velocity: u8,
        onset_offset: u32,
        sequence: u64,
    ) -> Result<bool, AuV2MidiError> {
        let key = AuV2NoteKey { channel, note };
        let exists = self.active_notes.contains_key(&key);
        if exists && !self.config.allow_note_retrigger {
            return Err(AuV2MidiError::DuplicateActiveNote { channel, note });
        }
        if !exists && self.active_notes.len() >= self.config.max_active_voices {
            return Err(AuV2MidiError::ActiveVoiceLimitExceeded {
                max_voices: self.config.max_active_voices,
            });
        }
        self.active_notes.insert(
            key,
            AuV2ActiveNote {
                velocity,
                onset_offset,
                sequence,
            },
        );
        self.active_channels.insert(channel);
        Ok(exists)
    }

    fn apply_note_off(&mut self, channel: u8, note: u8) -> Result<(), AuV2MidiError> {
        let key = AuV2NoteKey { channel, note };
        if self.active_notes.remove(&key).is_none() {
            return Err(AuV2MidiError::NoteNotActive { channel, note });
        }
        let channel_still_active = self.active_notes.keys().any(|k| k.channel == channel);
        if !channel_still_active {
            self.active_channels.remove(&channel);
        }
        Ok(())
    }

    fn clear_channel_notes(&mut self, channel: u8) {
        self.active_notes.retain(|k, _| k.channel != channel);
        self.active_channels.remove(&channel);
    }

    fn ingest_sysex_chunk(
        &mut self,
        session_id: u64,
        seq: u32,
        sample_offset: u32,
        payload: &[u8],
        is_last: bool,
    ) -> Result<Option<AuV2SysExFrame>, AuV2MidiError> {
        if seq == 0 {
            if self.sysex_sessions.contains_key(&session_id) {
                return Err(AuV2MidiError::SysExSessionConflict { session_id });
            }
            if payload.first().copied() != Some(0xF0) {
                return Err(AuV2MidiError::InvalidSysExFrame(
                    "首片必须以 0xF0 起始".to_string(),
                ));
            }
            if payload.len() > self.config.max_sysex_bytes {
                return Err(AuV2MidiError::SysExLengthExceeded {
                    length: payload.len(),
                    max_bytes: self.config.max_sysex_bytes,
                });
            }
            if is_last {
                validate_complete_sysex(payload, self.config.max_sysex_bytes)?;
                return Ok(Some(AuV2SysExFrame {
                    session_id,
                    sample_offset,
                    bytes: payload.to_vec(),
                }));
            }
            if payload[1..].iter().any(|b| *b & 0x80 != 0) {
                return Err(AuV2MidiError::InvalidSysExFrame(
                    "SysEx 中间负载字节不得设置最高位".to_string(),
                ));
            }
            self.sysex_sessions.insert(
                session_id,
                SysExAssembly {
                    next_seq: 1,
                    start_offset: sample_offset,
                    buffer: payload.to_vec(),
                },
            );
            return Ok(None);
        }

        let assembly = match self.sysex_sessions.get_mut(&session_id) {
            Some(s) => s,
            None => {
                return Err(AuV2MidiError::SysExUnexpectedContinuation { session_id });
            }
        };
        if seq != assembly.next_seq {
            return Err(AuV2MidiError::SysExSequenceMismatch {
                session_id,
                expected: assembly.next_seq,
                actual: seq,
            });
        }
        let new_len = assembly.buffer.len().saturating_add(payload.len());
        if new_len > self.config.max_sysex_bytes {
            return Err(AuV2MidiError::SysExLengthExceeded {
                length: new_len,
                max_bytes: self.config.max_sysex_bytes,
            });
        }
        if is_last {
            if payload.last().copied() != Some(0xF7) {
                return Err(AuV2MidiError::InvalidSysExFrame(
                    "末片必须以 0xF7 结束".to_string(),
                ));
            }
            let body = &payload[..payload.len().saturating_sub(1)];
            if body.iter().any(|b| *b & 0x80 != 0) {
                return Err(AuV2MidiError::InvalidSysExFrame(
                    "SysEx 末片数据字节不得设置最高位".to_string(),
                ));
            }
            assembly.buffer.extend_from_slice(payload);
            let finished = match self.sysex_sessions.remove(&session_id) {
                Some(s) => s,
                None => {
                    return Err(AuV2MidiError::SysExUnexpectedContinuation { session_id });
                }
            };
            validate_complete_sysex(&finished.buffer, self.config.max_sysex_bytes)?;
            return Ok(Some(AuV2SysExFrame {
                session_id,
                sample_offset: finished.start_offset,
                bytes: finished.buffer,
            }));
        }
        if payload.iter().any(|b| *b & 0x80 != 0) {
            return Err(AuV2MidiError::InvalidSysExFrame(
                "SysEx 续传分片不得包含高位字节".to_string(),
            ));
        }
        assembly.buffer.extend_from_slice(payload);
        assembly.next_seq = assembly.next_seq.saturating_add(1);
        Ok(None)
    }
}

pub fn split_sysex_payload(bytes: &[u8], chunk_size: usize) -> Result<Vec<Vec<u8>>, AuV2MidiError> {
    if chunk_size == 0 {
        return Err(AuV2MidiError::InvalidConfig(
            "SysEx 分片大小必须大于 0".to_string(),
        ));
    }
    if bytes.is_empty() {
        return Err(AuV2MidiError::InvalidSysExFrame(
            "SysEx 数据不能为空".to_string(),
        ));
    }
    Ok(bytes.chunks(chunk_size).map(|c| c.to_vec()).collect())
}

pub fn validate_complete_sysex(bytes: &[u8], max_bytes: usize) -> Result<(), AuV2MidiError> {
    if bytes.len() < 2 {
        return Err(AuV2MidiError::InvalidSysExFrame(
            "完整 SysEx 至少需要 2 字节".to_string(),
        ));
    }
    if bytes.len() > max_bytes {
        return Err(AuV2MidiError::SysExLengthExceeded {
            length: bytes.len(),
            max_bytes,
        });
    }
    if bytes.first().copied() != Some(0xF0) || bytes.last().copied() != Some(0xF7) {
        return Err(AuV2MidiError::InvalidSysExFrame(
            "完整 SysEx 必须以 0xF0 开头并以 0xF7 结尾".to_string(),
        ));
    }
    if bytes[1..bytes.len() - 1].iter().any(|b| *b & 0x80 != 0) {
        return Err(AuV2MidiError::InvalidSysExFrame(
            "SysEx 数据区内存在非法高位字节".to_string(),
        ));
    }
    Ok(())
}

pub fn parse_raw_midi_message(
    status: u8,
    data1: u8,
    data2: u8,
) -> Result<(u8, AuV2MidiKind), AuV2MidiError> {
    let channel = status & 0x0F;
    let kind = match status & 0xF0 {
        0x80 => {
            check_7bit("音符编号", data1)?;
            check_7bit("释放力度", data2)?;
            AuV2MidiKind::NoteOff {
                note: data1,
                velocity: data2,
            }
        }
        0x90 => {
            check_7bit("音符编号", data1)?;
            check_7bit("触发力度", data2)?;
            AuV2MidiKind::NoteOn {
                note: data1,
                velocity: data2,
            }
        }
        0xA0 => {
            check_7bit("音符编号", data1)?;
            check_7bit("复音触后", data2)?;
            AuV2MidiKind::PolyPressure {
                note: data1,
                pressure: data2,
            }
        }
        0xB0 => {
            check_7bit("控制器编号", data1)?;
            check_7bit("控制器数值", data2)?;
            match data1 {
                120 => AuV2MidiKind::AllSoundOff,
                121 => AuV2MidiKind::ResetAllControllers,
                123 => AuV2MidiKind::AllNotesOff,
                _ => AuV2MidiKind::ControlChange {
                    controller: data1,
                    value: data2,
                },
            }
        }
        0xC0 => {
            check_7bit("音色编号", data1)?;
            AuV2MidiKind::ProgramChange { program: data1 }
        }
        0xD0 => {
            check_7bit("通道触后", data1)?;
            AuV2MidiKind::ChannelPressure { pressure: data1 }
        }
        0xE0 => {
            check_7bit("弯音低字节", data1)?;
            check_7bit("弯音高字节", data2)?;
            let value = u16::from(data1) | (u16::from(data2) << 7);
            AuV2MidiKind::PitchBend { value }
        }
        _ => {
            return Err(AuV2MidiError::UnsupportedStatusByte { status });
        }
    };
    Ok((channel, kind))
}

fn event_priority(kind: &AuV2MidiKind) -> u8 {
    match kind {
        AuV2MidiKind::SysExChunk { .. } => 0,
        AuV2MidiKind::AllSoundOff
        | AuV2MidiKind::AllNotesOff
        | AuV2MidiKind::ResetAllControllers => 1,
        AuV2MidiKind::ProgramChange { .. } => 2,
        AuV2MidiKind::ControlChange { .. } => 3,
        AuV2MidiKind::PitchBend { .. }
        | AuV2MidiKind::ChannelPressure { .. }
        | AuV2MidiKind::PolyPressure { .. } => 4,
        AuV2MidiKind::NoteOff { .. } => 5,
        AuV2MidiKind::NoteOn { velocity: 0, .. } => 5,
        AuV2MidiKind::NoteOn { .. } => 6,
    }
}

fn check_channel(channel: u8) -> Result<(), AuV2MidiError> {
    if channel > 15 {
        return Err(AuV2MidiError::ChannelOutOfRange { channel });
    }
    Ok(())
}

fn check_7bit(field: &'static str, value: u8) -> Result<(), AuV2MidiError> {
    if value > 127 {
        return Err(AuV2MidiError::DataByteOutOfRange { field, value });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
