use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SYSEX_CHUNK_BYTES: usize = 32;
const DEFAULT_MAX_SYSEX_FRAGMENTS: u16 = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlabError {
    PoolExhausted,
    InvalidHandle,
    DoubleFree,
    InvalidCapacity,
    InvalidChannel(u8),
    InvalidDataByte(u8),
    InvalidPitchBend(u16),
    BlockQueueFull,
    TimestampOutOfBlock {
        sample_offset: u32,
        block_frames: u32,
    },
    SysExInvalidFrame(&'static str),
    SysExTooLarge {
        total_fragments: u16,
        max_fragments: u16,
    },
    SysExSequenceMismatch {
        stream_id: u32,
        required_index: u16,
        actual_index: u16,
    },
    SysExIncomplete {
        stream_id: u32,
        received: u16,
        total: u16,
    },
}

impl fmt::Display for SlabError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PoolExhausted => write!(f, "MIDI 事件 Slab 槽位池已耗尽"),
            Self::InvalidHandle => write!(f, "无效的 Slab 句柄索引或世代不匹配"),
            Self::DoubleFree => write!(f, "检测到对已释放 Slab 槽位的重复释放"),
            Self::InvalidCapacity => write!(f, "Slab 槽位容量与块队列容量必须大于零"),
            Self::InvalidChannel(ch) => write!(f, "MIDI 通道编号超出有效范围 0..=15：{ch}"),
            Self::InvalidDataByte(b) => write!(f, "MIDI 数据字节最高位必须为零：0x{b:02X}"),
            Self::InvalidPitchBend(v) => write!(f, "弯音轮数值超出 14 位有效范围：{v}"),
            Self::BlockQueueFull => write!(f, "音频回调固定容量块队列已满且无可驱逐低优先级事件"),
            Self::TimestampOutOfBlock {
                sample_offset,
                block_frames,
            } => write!(
                f,
                "事件采样偏移 {sample_offset} 超出当前音频块帧长 {block_frames}"
            ),
            Self::SysExInvalidFrame(reason) => write!(f, "SysEx 负载分片校验失败：{reason}"),
            Self::SysExTooLarge {
                total_fragments,
                max_fragments,
            } => write!(
                f,
                "SysEx 分片总数 {total_fragments} 超出单消息重组上限 {max_fragments}"
            ),
            Self::SysExSequenceMismatch {
                stream_id,
                required_index,
                actual_index,
            } => write!(
                f,
                "SysEx 会话 {stream_id} 分片序号不连续：需要 {required_index}，实际 {actual_index}"
            ),
            Self::SysExIncomplete {
                stream_id,
                received,
                total,
            } => write!(
                f,
                "SysEx 会话 {stream_id} 重组未完成：已收 {received}/{total} 片"
            ),
        }
    }
}

impl std::error::Error for SlabError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlabHandle {
    index: usize,
    epoch: u64,
}

impl SlabHandle {
    pub fn index(self) -> usize {
        self.index
    }

    pub fn epoch(self) -> u64 {
        self.epoch
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiPriority {
    NonCritical = 0,
    SysExChunk = 1,
    NoteOn = 2,
    NoteOff = 3,
    PanicControl = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiMessageKind {
    NoteOff {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
    },
    PolyAftertouch {
        channel: u8,
        note: u8,
        pressure: u8,
    },
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    ProgramChange {
        channel: u8,
        program: u8,
    },
    ChannelPressure {
        channel: u8,
        pressure: u8,
    },
    PitchBend {
        channel: u8,
        value: u16,
    },
    SysExFragment {
        stream_id: u32,
        fragment_index: u16,
        total_fragments: u16,
        len: u8,
        data: [u8; SYSEX_CHUNK_BYTES],
    },
    SystemReset,
}

fn check_channel(channel: u8) -> Result<(), SlabError> {
    if channel > 15 {
        return Err(SlabError::InvalidChannel(channel));
    }
    Ok(())
}

fn check_data_byte(byte: u8) -> Result<(), SlabError> {
    if byte > 0x7F {
        return Err(SlabError::InvalidDataByte(byte));
    }
    Ok(())
}

impl MidiMessageKind {
    pub fn validate(&self) -> Result<(), SlabError> {
        match *self {
            Self::NoteOff {
                channel,
                note,
                velocity,
            }
            | Self::NoteOn {
                channel,
                note,
                velocity,
            } => {
                check_channel(channel)?;
                check_data_byte(note)?;
                check_data_byte(velocity)?;
                Ok(())
            }
            Self::PolyAftertouch {
                channel,
                note,
                pressure,
            } => {
                check_channel(channel)?;
                check_data_byte(note)?;
                check_data_byte(pressure)?;
                Ok(())
            }
            Self::ControlChange {
                channel,
                controller,
                value,
            } => {
                check_channel(channel)?;
                check_data_byte(controller)?;
                check_data_byte(value)?;
                Ok(())
            }
            Self::ProgramChange { channel, program } => {
                check_channel(channel)?;
                check_data_byte(program)?;
                Ok(())
            }
            Self::ChannelPressure { channel, pressure } => {
                check_channel(channel)?;
                check_data_byte(pressure)?;
                Ok(())
            }
            Self::PitchBend { channel, value } => {
                check_channel(channel)?;
                if value > 0x3FFF {
                    return Err(SlabError::InvalidPitchBend(value));
                }
                Ok(())
            }
            Self::SysExFragment {
                fragment_index,
                total_fragments,
                len,
                ..
            } => {
                if total_fragments == 0 {
                    return Err(SlabError::SysExInvalidFrame("分片总数不能为零"));
                }
                if fragment_index >= total_fragments {
                    return Err(SlabError::SysExInvalidFrame("分片序号超出分片总数"));
                }
                if usize::from(len) > SYSEX_CHUNK_BYTES {
                    return Err(SlabError::SysExInvalidFrame("单分片长度超出固定缓冲区上限"));
                }
                Ok(())
            }
            Self::SystemReset => Ok(()),
        }
    }

    pub fn priority(&self) -> MidiPriority {
        match *self {
            Self::SystemReset => MidiPriority::PanicControl,
            Self::ControlChange {
                controller: 120, ..
            }
            | Self::ControlChange {
                controller: 123, ..
            } => MidiPriority::PanicControl,
            Self::NoteOff { .. } | Self::NoteOn { velocity: 0, .. } => MidiPriority::NoteOff,
            Self::NoteOn { .. } => MidiPriority::NoteOn,
            Self::SysExFragment { .. } => MidiPriority::SysExChunk,
            Self::PolyAftertouch { .. }
            | Self::ControlChange { .. }
            | Self::ProgramChange { .. }
            | Self::ChannelPressure { .. }
            | Self::PitchBend { .. } => MidiPriority::NonCritical,
        }
    }

    pub fn is_protected(&self) -> bool {
        matches!(
            self.priority(),
            MidiPriority::NoteOff | MidiPriority::PanicControl
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiEvent {
    pub sample_offset: u32,
    pub port: u16,
    pub kind: MidiMessageKind,
}

impl MidiEvent {
    pub fn new(sample_offset: u32, port: u16, kind: MidiMessageKind) -> Result<Self, SlabError> {
        kind.validate()?;
        Ok(Self {
            sample_offset,
            port,
            kind,
        })
    }

    pub fn priority(&self) -> MidiPriority {
        self.kind.priority()
    }
}

#[derive(Debug, Clone, Copy)]
struct SlabSlot {
    epoch: u64,
    occupied: bool,
    next_free: Option<usize>,
    payload: Option<MidiEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlabStats {
    pub capacity: usize,
    pub active_slots: usize,
    pub free_slots: usize,
    pub high_water_mark: usize,
    pub total_allocs: u64,
    pub total_frees: u64,
    pub stale_handle_rejects: u64,
    pub pool_exhausted_count: u64,
}

#[derive(Debug, Clone)]
pub struct MidiEventSlab {
    slots: Vec<SlabSlot>,
    free_head: Option<usize>,
    active_slots: usize,
    high_water_mark: usize,
    total_allocs: u64,
    total_frees: u64,
    stale_handle_rejects: u64,
    pool_exhausted_count: u64,
}

impl MidiEventSlab {
    pub fn with_capacity(capacity: usize) -> Result<Self, SlabError> {
        if capacity == 0 {
            return Err(SlabError::InvalidCapacity);
        }
        let mut slots = Vec::with_capacity(capacity);
        for idx in 0..capacity {
            let next_free = if idx + 1 < capacity {
                Some(idx + 1)
            } else {
                None
            };
            slots.push(SlabSlot {
                epoch: 1,
                occupied: false,
                next_free,
                payload: None,
            });
        }
        Ok(Self {
            slots,
            free_head: Some(0),
            active_slots: 0,
            high_water_mark: 0,
            total_allocs: 0,
            total_frees: 0,
            stale_handle_rejects: 0,
            pool_exhausted_count: 0,
        })
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    pub fn active_count(&self) -> usize {
        self.active_slots
    }

    pub fn backing_capacity(&self) -> usize {
        self.slots.capacity()
    }

    pub fn alloc(&mut self, event: MidiEvent) -> Result<SlabHandle, SlabError> {
        event.kind.validate()?;
        let Some(index) = self.free_head else {
            self.pool_exhausted_count = self.pool_exhausted_count.saturating_add(1);
            return Err(SlabError::PoolExhausted);
        };
        let slot = &mut self.slots[index];
        self.free_head = slot.next_free;
        slot.next_free = None;
        slot.occupied = true;
        slot.payload = Some(event);
        let handle = SlabHandle {
            index,
            epoch: slot.epoch,
        };
        self.active_slots = self.active_slots.saturating_add(1);
        if self.active_slots > self.high_water_mark {
            self.high_water_mark = self.active_slots;
        }
        self.total_allocs = self.total_allocs.saturating_add(1);
        Ok(handle)
    }

    pub fn get(&self, handle: SlabHandle) -> Result<&MidiEvent, SlabError> {
        let slot = self
            .slots
            .get(handle.index)
            .ok_or(SlabError::InvalidHandle)?;
        if !slot.occupied || slot.epoch != handle.epoch {
            return Err(SlabError::InvalidHandle);
        }
        slot.payload.as_ref().ok_or(SlabError::InvalidHandle)
    }

    pub fn get_mut(&mut self, handle: SlabHandle) -> Result<&mut MidiEvent, SlabError> {
        let slot = self
            .slots
            .get_mut(handle.index)
            .ok_or(SlabError::InvalidHandle)?;
        if !slot.occupied || slot.epoch != handle.epoch {
            return Err(SlabError::InvalidHandle);
        }
        slot.payload.as_mut().ok_or(SlabError::InvalidHandle)
    }

    pub fn free(&mut self, handle: SlabHandle) -> Result<MidiEvent, SlabError> {
        let Some(slot) = self.slots.get_mut(handle.index) else {
            self.stale_handle_rejects = self.stale_handle_rejects.saturating_add(1);
            return Err(SlabError::InvalidHandle);
        };
        if !slot.occupied {
            self.stale_handle_rejects = self.stale_handle_rejects.saturating_add(1);
            return Err(SlabError::DoubleFree);
        }
        if slot.epoch != handle.epoch {
            self.stale_handle_rejects = self.stale_handle_rejects.saturating_add(1);
            return Err(SlabError::InvalidHandle);
        }
        let payload = slot.payload.take().ok_or(SlabError::InvalidHandle)?;
        slot.occupied = false;
        let next_epoch = slot.epoch.wrapping_add(1);
        slot.epoch = if next_epoch == 0 { 1 } else { next_epoch };
        slot.next_free = self.free_head;
        self.free_head = Some(handle.index);
        self.active_slots = self.active_slots.saturating_sub(1);
        self.total_frees = self.total_frees.saturating_add(1);
        Ok(payload)
    }

    pub fn stats(&self) -> SlabStats {
        let capacity = self.slots.len();
        SlabStats {
            capacity,
            active_slots: self.active_slots,
            free_slots: capacity.saturating_sub(self.active_slots),
            high_water_mark: self.high_water_mark,
            total_allocs: self.total_allocs,
            total_frees: self.total_frees,
            stale_handle_rejects: self.stale_handle_rejects,
            pool_exhausted_count: self.pool_exhausted_count,
        }
    }

    pub fn active_indices(&self) -> BTreeSet<usize> {
        let mut set = BTreeSet::new();
        for (idx, slot) in self.slots.iter().enumerate() {
            if slot.occupied {
                set.insert(idx);
            }
        }
        set
    }

    pub fn validate_invariants(&self) -> Result<(), SlabError> {
        let mut seen_free = BTreeSet::new();
        let mut cursor = self.free_head;
        while let Some(idx) = cursor {
            if idx >= self.slots.len() || !seen_free.insert(idx) {
                return Err(SlabError::InvalidHandle);
            }
            if self.slots[idx].occupied {
                return Err(SlabError::InvalidHandle);
            }
            cursor = self.slots[idx].next_free;
        }
        let active = self.active_indices();
        if active.len() != self.active_slots {
            return Err(SlabError::InvalidHandle);
        }
        if active.len() + seen_free.len() != self.slots.len() {
            return Err(SlabError::InvalidHandle);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct QueuedEventRef {
    sample_offset: u32,
    sequence: u64,
    priority: MidiPriority,
    handle: SlabHandle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverflowMetrics {
    pub dropped_evicted: u64,
    pub dropped_incoming: u64,
    pub protected_retained: usize,
    pub high_water_mark: usize,
}

#[derive(Debug, Clone)]
pub struct AudioBlockMidiQueue {
    entries: Vec<QueuedEventRef>,
    capacity: usize,
    block_frames: u32,
    next_sequence: u64,
    dropped_evicted: u64,
    dropped_incoming: u64,
    high_water_mark: usize,
}

impl AudioBlockMidiQueue {
    pub fn with_capacity(capacity: usize, block_frames: u32) -> Result<Self, SlabError> {
        if capacity == 0 || block_frames == 0 {
            return Err(SlabError::InvalidCapacity);
        }
        Ok(Self {
            entries: Vec::with_capacity(capacity),
            capacity,
            block_frames,
            next_sequence: 0,
            dropped_evicted: 0,
            dropped_incoming: 0,
            high_water_mark: 0,
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn backing_capacity(&self) -> usize {
        self.entries.capacity()
    }

    pub fn push_event(
        &mut self,
        slab: &mut MidiEventSlab,
        event: MidiEvent,
    ) -> Result<SlabHandle, SlabError> {
        if event.sample_offset >= self.block_frames {
            return Err(SlabError::TimestampOutOfBlock {
                sample_offset: event.sample_offset,
                block_frames: self.block_frames,
            });
        }
        event.kind.validate()?;
        let priority = event.priority();

        if self.entries.len() == self.capacity {
            let victim_pos = self.select_eviction_victim(priority);
            let Some(pos) = victim_pos else {
                self.dropped_incoming = self.dropped_incoming.saturating_add(1);
                return Err(SlabError::BlockQueueFull);
            };
            let evicted = self.entries.remove(pos);
            let _ = slab.free(evicted.handle);
            self.dropped_evicted = self.dropped_evicted.saturating_add(1);
        }

        let handle = slab.alloc(event)?;
        let seq = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        let item = QueuedEventRef {
            sample_offset: event.sample_offset,
            sequence: seq,
            priority,
            handle,
        };
        let insert_pos = self.find_insert_pos(item.sample_offset, item.sequence);
        self.entries.insert(insert_pos, item);
        if self.entries.len() > self.high_water_mark {
            self.high_water_mark = self.entries.len();
        }
        Ok(handle)
    }

    fn find_insert_pos(&self, sample_offset: u32, sequence: u64) -> usize {
        let mut idx = self.entries.len();
        while idx > 0 {
            let prev = self.entries[idx - 1];
            if prev.sample_offset < sample_offset
                || (prev.sample_offset == sample_offset && prev.sequence <= sequence)
            {
                break;
            }
            idx -= 1;
        }
        idx
    }

    fn select_eviction_victim(&self, incoming: MidiPriority) -> Option<usize> {
        let mut best: Option<(usize, MidiPriority, u64)> = None;
        for (idx, item) in self.entries.iter().enumerate() {
            if matches!(
                item.priority,
                MidiPriority::NoteOff | MidiPriority::PanicControl
            ) {
                continue;
            }
            let can_evict = incoming > item.priority
                || matches!(incoming, MidiPriority::NoteOff | MidiPriority::PanicControl);
            if !can_evict {
                continue;
            }
            match best {
                None => best = Some((idx, item.priority, item.sequence)),
                Some((_, best_prio, best_seq)) => {
                    if item.priority < best_prio
                        || (item.priority == best_prio && item.sequence < best_seq)
                    {
                        best = Some((idx, item.priority, item.sequence));
                    }
                }
            }
        }
        best.map(|(idx, _, _)| idx)
    }

    pub fn pop_next(&mut self, slab: &mut MidiEventSlab) -> Result<Option<MidiEvent>, SlabError> {
        if self.entries.is_empty() {
            return Ok(None);
        }
        let item = self.entries.remove(0);
        let event = slab.free(item.handle)?;
        Ok(Some(event))
    }

    pub fn drain_sorted(&mut self, slab: &mut MidiEventSlab) -> Result<Vec<MidiEvent>, SlabError> {
        let mut out = Vec::with_capacity(self.entries.len());
        while let Some(event) = self.pop_next(slab)? {
            out.push(event);
        }
        Ok(out)
    }

    pub fn overflow_metrics(&self) -> OverflowMetrics {
        let protected_retained = self
            .entries
            .iter()
            .filter(|e| {
                matches!(
                    e.priority,
                    MidiPriority::NoteOff | MidiPriority::PanicControl
                )
            })
            .count();
        OverflowMetrics {
            dropped_evicted: self.dropped_evicted,
            dropped_incoming: self.dropped_incoming,
            protected_retained,
            high_water_mark: self.high_water_mark,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SysExAssemblyState {
    total_fragments: u16,
    received_fragments: u16,
    buffer: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysExReassemblyResult {
    Pending {
        stream_id: u32,
        received: u16,
        total: u16,
    },
    Complete {
        stream_id: u32,
        payload: Vec<u8>,
    },
}

#[derive(Debug, Clone)]
pub struct SysExReassembler {
    max_fragments: u16,
    streams: BTreeMap<u32, SysExAssemblyState>,
}

impl SysExReassembler {
    pub fn new(max_fragments: u16) -> Result<Self, SlabError> {
        if max_fragments == 0 {
            return Err(SlabError::InvalidCapacity);
        }
        Ok(Self {
            max_fragments,
            streams: BTreeMap::new(),
        })
    }

    pub fn with_default_limit() -> Self {
        Self {
            max_fragments: DEFAULT_MAX_SYSEX_FRAGMENTS,
            streams: BTreeMap::new(),
        }
    }

    pub fn push_fragment(
        &mut self,
        kind: MidiMessageKind,
    ) -> Result<SysExReassemblyResult, SlabError> {
        kind.validate()?;
        let MidiMessageKind::SysExFragment {
            stream_id,
            fragment_index,
            total_fragments,
            len,
            data,
        } = kind
        else {
            return Err(SlabError::SysExInvalidFrame("输入事件不是 SysEx 分片"));
        };
        if total_fragments > self.max_fragments {
            return Err(SlabError::SysExTooLarge {
                total_fragments,
                max_fragments: self.max_fragments,
            });
        }
        let slice = &data[..usize::from(len)];

        if let Some(state) = self.streams.get(&stream_id) {
            if state.total_fragments != total_fragments {
                return Err(SlabError::SysExInvalidFrame("同一会话分片总数不一致"));
            }
            if fragment_index != state.received_fragments {
                return Err(SlabError::SysExSequenceMismatch {
                    stream_id,
                    required_index: state.received_fragments,
                    actual_index: fragment_index,
                });
            }
        } else if fragment_index != 0 {
            return Err(SlabError::SysExSequenceMismatch {
                stream_id,
                required_index: 0,
                actual_index: fragment_index,
            });
        }

        let state = self
            .streams
            .entry(stream_id)
            .or_insert_with(|| SysExAssemblyState {
                total_fragments,
                received_fragments: 0,
                buffer: Vec::with_capacity(usize::from(total_fragments) * SYSEX_CHUNK_BYTES),
            });
        state.buffer.extend_from_slice(slice);
        state.received_fragments = state.received_fragments.saturating_add(1);

        if state.received_fragments < state.total_fragments {
            return Ok(SysExReassemblyResult::Pending {
                stream_id,
                received: state.received_fragments,
                total: state.total_fragments,
            });
        }

        let finished = self
            .streams
            .remove(&stream_id)
            .ok_or(SlabError::SysExInvalidFrame("会话状态丢失"))?;
        validate_sysex_payload(&finished.buffer)?;
        Ok(SysExReassemblyResult::Complete {
            stream_id,
            payload: finished.buffer,
        })
    }

    pub fn pending_summary(&self) -> BTreeMap<u32, (u16, u16)> {
        let mut summary = BTreeMap::new();
        for (&stream_id, state) in &self.streams {
            summary.insert(stream_id, (state.received_fragments, state.total_fragments));
        }
        summary
    }

    pub fn finish_all_check(&self) -> Result<(), SlabError> {
        if let Some((&stream_id, state)) = self.streams.iter().next() {
            return Err(SlabError::SysExIncomplete {
                stream_id,
                received: state.received_fragments,
                total: state.total_fragments,
            });
        }
        Ok(())
    }

    pub fn abort_incomplete_streams(&mut self) -> Vec<u32> {
        let ids: Vec<u32> = self.streams.keys().copied().collect();
        self.streams.clear();
        ids
    }
}

pub fn validate_sysex_payload(payload: &[u8]) -> Result<(), SlabError> {
    if payload.len() < 2 {
        return Err(SlabError::SysExInvalidFrame("负载长度不足，缺少起止字节"));
    }
    if payload[0] != 0xF0 {
        return Err(SlabError::SysExInvalidFrame("缺少起始标记 0xF0"));
    }
    if payload[payload.len() - 1] != 0xF7 {
        return Err(SlabError::SysExInvalidFrame("缺少结束标记 0xF7"));
    }
    for &byte in &payload[1..payload.len() - 1] {
        if byte > 0x7F {
            return Err(SlabError::InvalidDataByte(byte));
        }
    }
    Ok(())
}

pub fn split_sysex_payload(
    stream_id: u32,
    payload: &[u8],
) -> Result<Vec<MidiMessageKind>, SlabError> {
    validate_sysex_payload(payload)?;
    let chunk_count = payload.len().div_ceil(SYSEX_CHUNK_BYTES);
    let total_fragments = u16::try_from(chunk_count).map_err(|_| SlabError::SysExTooLarge {
        total_fragments: u16::MAX,
        max_fragments: DEFAULT_MAX_SYSEX_FRAGMENTS,
    })?;
    let mut fragments = Vec::with_capacity(chunk_count);
    for (idx, chunk) in payload.chunks(SYSEX_CHUNK_BYTES).enumerate() {
        let fragment_index = u16::try_from(idx).map_err(|_| SlabError::SysExTooLarge {
            total_fragments,
            max_fragments: DEFAULT_MAX_SYSEX_FRAGMENTS,
        })?;
        let len =
            u8::try_from(chunk.len()).map_err(|_| SlabError::SysExInvalidFrame("分片长度溢出"))?;
        let mut data = [0u8; SYSEX_CHUNK_BYTES];
        data[..chunk.len()].copy_from_slice(chunk);
        fragments.push(MidiMessageKind::SysExFragment {
            stream_id,
            fragment_index,
            total_fragments,
            len,
            data,
        });
    }
    Ok(fragments)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlabAuditReport {
    pub stats: SlabStats,
    pub overflow: OverflowMetrics,
    pub active_indices: BTreeSet<usize>,
    pub pending_sysex_streams: BTreeMap<u32, (u16, u16)>,
}

pub fn build_audit_report(
    slab: &MidiEventSlab,
    queue: &AudioBlockMidiQueue,
    reassembler: &SysExReassembler,
) -> Result<SlabAuditReport, SlabError> {
    slab.validate_invariants()?;
    Ok(SlabAuditReport {
        stats: slab.stats(),
        overflow: queue.overflow_metrics(),
        active_indices: slab.active_indices(),
        pending_sysex_streams: reassembler.pending_summary(),
    })
}

#[cfg(test)]
mod tests;
