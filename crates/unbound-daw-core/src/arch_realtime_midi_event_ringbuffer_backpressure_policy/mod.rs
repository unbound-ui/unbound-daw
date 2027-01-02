#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

pub type PolicyResult<T> = Result<T, MidiRingBufferError>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MidiRingBufferError {
    ZeroCapacity,
    CapacityTooSmall {
        capacity: usize,
        minimum: usize,
    },
    CapacityNotPowerOfTwo {
        capacity: usize,
    },
    InvalidReserveSlots(usize, usize),
    InvalidWatermarkOrder(u8, u8, u8, u8),
    InvalidHysteresis(u8, u8),
    InvalidChannel {
        channel: u8,
    },
    InvalidData7(&'static str, u8),
    InvalidData14(&'static str, u16),
    InvalidProducerLimit {
        limit: usize,
    },
    InvalidSysExChunkSize(usize),
    InvalidSysExPayloadSize(usize),
    SysExStreamBudgetExceeded {
        requested_bytes: usize,
        remaining_bytes: usize,
    },
    InvalidAuditCapacity(usize),
    InvalidStuckTimeout(u64),
    SpscProducerViolation {
        allowed: u16,
        actual: u16,
    },
    MpscProducerLimitExceeded {
        limit: usize,
        producer: u16,
    },
    FrameRegression {
        previous: u64,
        current: u64,
    },
    EmptyQueue,
    InvalidReleaseRate(usize),
}

impl fmt::Display for MidiRingBufferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroCapacity => write!(f, "环形缓冲区容量不能为零"),
            Self::CapacityTooSmall { capacity, minimum } => {
                write!(f, "环形缓冲区容量过小：当前 {capacity}，最小要求 {minimum}")
            }
            Self::CapacityNotPowerOfTwo { capacity } => {
                write!(f, "环形缓冲区容量必须为 2 的幂次：当前 {capacity}")
            }
            Self::InvalidReserveSlots(r, c) => {
                write!(f, "紧急保活保留槽位无效：保留 {r}，总容量 {c}")
            }
            Self::InvalidWatermarkOrder(e, h, c, o) => {
                write!(f, "水位阈值顺序无效：{e}/{h}/{c}/{o}")
            }
            Self::InvalidHysteresis(h, e) => {
                write!(f, "水位迟滞阈值无效：hysteresis={h}，elevated={e}")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号越界：{channel}，有效范围为 0..=15")
            }
            Self::InvalidData7(l, v) => {
                write!(f, "MIDI 7 位参数 {l} 越界：{v}，有效范围为 0..=127")
            }
            Self::InvalidData14(l, v) => {
                write!(f, "MIDI 14 位参数 {l} 越界：{v}，有效范围为 0..=16383")
            }
            Self::InvalidProducerLimit { limit } => write!(f, "生产者数量上限无效：{limit}"),
            Self::InvalidSysExChunkSize(n) => write!(f, "SysEx 分片字节数无效：{n}"),
            Self::InvalidSysExPayloadSize(total_bytes) => {
                write!(f, "SysEx 负载字节数无效：{total_bytes}")
            }
            Self::SysExStreamBudgetExceeded {
                requested_bytes,
                remaining_bytes,
            } => write!(
                f,
                "SysEx 块预算不足：请求 {requested_bytes} 字节，剩余 {remaining_bytes} 字节"
            ),
            Self::InvalidAuditCapacity(capacity) => write!(f, "审计日志容量无效：{capacity}"),
            Self::InvalidStuckTimeout(frames) => write!(f, "挂音超时帧阈值无效：{frames}"),
            Self::SpscProducerViolation { allowed, actual } => write!(
                f,
                "SPSC 模式仅允许单一生产者：预期 {allowed}，实际 {actual}"
            ),
            Self::MpscProducerLimitExceeded { limit, producer } => write!(
                f,
                "MPSC 模式生产者数量超限：上限 {limit}，拒绝生产者 {producer}"
            ),
            Self::FrameRegression { previous, current } => {
                write!(f, "采样帧时间戳倒退：上一帧 {previous}，当前帧 {current}")
            }
            Self::EmptyQueue => write!(f, "环形缓冲区为空，无法执行出队"),
            Self::InvalidReleaseRate(max_per_block) => {
                write!(f, "防挂音每块最大释放事件数无效：{max_per_block}")
            }
        }
    }
}

impl std::error::Error for MidiRingBufferError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueueTopology {
    Spsc,
    Mpsc,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProducerId(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SampleFrame(pub u64);

impl SampleFrame {
    pub fn saturating_sub(self, other: Self) -> u64 {
        self.0.saturating_sub(other.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct QueueEpoch(pub u64);

impl QueueEpoch {
    pub fn initial() -> Self {
        Self(1)
    }
    pub fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub fn new(raw: u8) -> PolicyResult<Self> {
        if raw > 15 {
            return Err(MidiRingBufferError::InvalidChannel { channel: raw });
        }
        Ok(Self(raw))
    }
    pub fn raw(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiData7(u8);

impl MidiData7 {
    pub fn new(raw: u8, label: &'static str) -> PolicyResult<Self> {
        if raw > 127 {
            return Err(MidiRingBufferError::InvalidData7(label, raw));
        }
        Ok(Self(raw))
    }
    pub fn raw(self) -> u8 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiData14(u16);

impl MidiData14 {
    pub fn new(raw: u16, label: &'static str) -> PolicyResult<Self> {
        if raw > 16383 {
            return Err(MidiRingBufferError::InvalidData14(label, raw));
        }
        Ok(Self(raw))
    }
    pub fn raw(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiPriorityTier {
    BulkSysEx,
    StateTransition,
    ControlCoalescible,
    PerformanceNoteOn,
    EmergencyKeepAlive,
}

impl MidiPriorityTier {
    pub fn rank(self) -> u8 {
        match self {
            Self::BulkSysEx => 0,
            Self::StateTransition => 1,
            Self::ControlCoalescible => 2,
            Self::PerformanceNoteOn => 3,
            Self::EmergencyKeepAlive => 4,
        }
    }

    pub fn can_use_reserve(self) -> bool {
        matches!(self, Self::EmergencyKeepAlive)
    }

    pub fn droppable_at(self, level: WatermarkLevel) -> bool {
        match level {
            WatermarkLevel::Normal => false,
            WatermarkLevel::Elevated => matches!(self, Self::BulkSysEx),
            WatermarkLevel::High => matches!(self, Self::BulkSysEx | Self::StateTransition),
            WatermarkLevel::Critical => matches!(
                self,
                Self::BulkSysEx | Self::StateTransition | Self::ControlCoalescible
            ),
            WatermarkLevel::Overflow => !matches!(self, Self::EmergencyKeepAlive),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoalesceKey {
    ControlChange { channel: u8, controller: u8 },
    PolyAftertouch { channel: u8, note: u8 },
    ChannelAftertouch { channel: u8 },
    PitchBend { channel: u8 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MidiMessagePayload {
    NoteOff {
        channel: MidiChannel,
        note: MidiData7,
        velocity: MidiData7,
    },
    NoteOn {
        channel: MidiChannel,
        note: MidiData7,
        velocity: MidiData7,
    },
    PolyAftertouch {
        channel: MidiChannel,
        note: MidiData7,
        pressure: MidiData7,
    },
    ControlChange {
        channel: MidiChannel,
        controller: MidiData7,
        value: MidiData7,
    },
    ProgramChange {
        channel: MidiChannel,
        program: MidiData7,
    },
    ChannelAftertouch {
        channel: MidiChannel,
        pressure: MidiData7,
    },
    PitchBend {
        channel: MidiChannel,
        value: MidiData14,
    },
    AllNotesOff {
        channel: MidiChannel,
    },
    AllSoundOff {
        channel: MidiChannel,
    },
    ResetAllControllers {
        channel: MidiChannel,
    },
    SysExChunk {
        stream_id: u32,
        chunk_index: u16,
        chunk_count: u16,
        payload_len: usize,
        is_final: bool,
    },
    TimingClock,
    ActiveSensing,
}

impl MidiMessagePayload {
    pub fn priority_tier(&self) -> MidiPriorityTier {
        match self {
            Self::NoteOff { .. }
            | Self::AllNotesOff { .. }
            | Self::AllSoundOff { .. }
            | Self::ResetAllControllers { .. } => MidiPriorityTier::EmergencyKeepAlive,
            Self::NoteOn { velocity, .. } if velocity.raw() == 0 => {
                MidiPriorityTier::EmergencyKeepAlive
            }
            Self::NoteOn { .. } => MidiPriorityTier::PerformanceNoteOn,
            Self::ControlChange { .. }
            | Self::PolyAftertouch { .. }
            | Self::ChannelAftertouch { .. }
            | Self::PitchBend { .. } => MidiPriorityTier::ControlCoalescible,
            Self::ProgramChange { .. } | Self::TimingClock | Self::ActiveSensing => {
                MidiPriorityTier::StateTransition
            }
            Self::SysExChunk { .. } => MidiPriorityTier::BulkSysEx,
        }
    }

    pub fn channel(&self) -> Option<u8> {
        match self {
            Self::NoteOff { channel, .. }
            | Self::NoteOn { channel, .. }
            | Self::PolyAftertouch { channel, .. }
            | Self::ControlChange { channel, .. }
            | Self::ProgramChange { channel, .. }
            | Self::ChannelAftertouch { channel, .. }
            | Self::PitchBend { channel, .. }
            | Self::AllNotesOff { channel }
            | Self::AllSoundOff { channel }
            | Self::ResetAllControllers { channel } => Some(channel.raw()),
            Self::SysExChunk { .. } | Self::TimingClock | Self::ActiveSensing => None,
        }
    }

    pub fn coalesce_key(&self) -> Option<CoalesceKey> {
        match self {
            Self::ControlChange {
                channel,
                controller,
                ..
            } => Some(CoalesceKey::ControlChange {
                channel: channel.raw(),
                controller: controller.raw(),
            }),
            Self::PolyAftertouch { channel, note, .. } => Some(CoalesceKey::PolyAftertouch {
                channel: channel.raw(),
                note: note.raw(),
            }),
            Self::ChannelAftertouch { channel, .. } => Some(CoalesceKey::ChannelAftertouch {
                channel: channel.raw(),
            }),
            Self::PitchBend { channel, .. } => Some(CoalesceKey::PitchBend {
                channel: channel.raw(),
            }),
            _ => None,
        }
    }

    pub fn is_keep_alive(&self) -> bool {
        self.priority_tier().can_use_reserve()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MidiEnvelope {
    pub seq: u64,
    pub producer: ProducerId,
    pub frame: SampleFrame,
    pub epoch: QueueEpoch,
    pub payload: MidiMessagePayload,
    pub priority: MidiPriorityTier,
    pub is_synthetic: bool,
    pub overwrite_count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WatermarkLevel {
    Normal,
    Elevated,
    High,
    Critical,
    Overflow,
}

impl WatermarkLevel {
    pub fn rank(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::Elevated => 1,
            Self::High => 2,
            Self::Critical => 3,
            Self::Overflow => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WatermarkThresholds {
    pub elevated_pct: u8,
    pub high_pct: u8,
    pub critical_pct: u8,
    pub overflow_pct: u8,
    pub hysteresis_pct: u8,
    pub emergency_reserve_slots: usize,
}

impl WatermarkThresholds {
    pub fn new(
        elevated_pct: u8,
        high_pct: u8,
        critical_pct: u8,
        overflow_pct: u8,
        hysteresis_pct: u8,
        emergency_reserve_slots: usize,
        capacity: usize,
    ) -> PolicyResult<Self> {
        if !(elevated_pct > 0
            && elevated_pct < high_pct
            && high_pct < critical_pct
            && critical_pct <= overflow_pct
            && overflow_pct <= 100)
        {
            return Err(MidiRingBufferError::InvalidWatermarkOrder(
                elevated_pct,
                high_pct,
                critical_pct,
                overflow_pct,
            ));
        }
        if hysteresis_pct >= elevated_pct {
            return Err(MidiRingBufferError::InvalidHysteresis(
                hysteresis_pct,
                elevated_pct,
            ));
        }
        if emergency_reserve_slots == 0 || emergency_reserve_slots >= capacity {
            return Err(MidiRingBufferError::InvalidReserveSlots(
                emergency_reserve_slots,
                capacity,
            ));
        }
        Ok(Self {
            elevated_pct,
            high_pct,
            critical_pct,
            overflow_pct,
            hysteresis_pct,
            emergency_reserve_slots,
        })
    }

    pub fn standard_for_capacity(capacity: usize) -> PolicyResult<Self> {
        if capacity < 8 {
            return Err(MidiRingBufferError::CapacityTooSmall {
                capacity,
                minimum: 8,
            });
        }
        Self::new(50, 70, 85, 95, 5, (capacity / 8).max(2), capacity)
    }

    pub fn evaluate_instant(self, occupancy_pct: u8) -> WatermarkLevel {
        if occupancy_pct >= self.overflow_pct {
            WatermarkLevel::Overflow
        } else if occupancy_pct >= self.critical_pct {
            WatermarkLevel::Critical
        } else if occupancy_pct >= self.high_pct {
            WatermarkLevel::High
        } else if occupancy_pct >= self.elevated_pct {
            WatermarkLevel::Elevated
        } else {
            WatermarkLevel::Normal
        }
    }

    fn downgrade_floor(self, level: WatermarkLevel) -> u8 {
        match level {
            WatermarkLevel::Overflow => self.overflow_pct.saturating_sub(self.hysteresis_pct),
            WatermarkLevel::Critical => self.critical_pct.saturating_sub(self.hysteresis_pct),
            WatermarkLevel::High => self.high_pct.saturating_sub(self.hysteresis_pct),
            WatermarkLevel::Elevated => self.elevated_pct.saturating_sub(self.hysteresis_pct),
            WatermarkLevel::Normal => 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatermarkLadderState {
    pub current: WatermarkLevel,
    pub transitions_up: u64,
    pub transitions_down: u64,
}

impl WatermarkLadderState {
    pub fn new() -> Self {
        Self {
            current: WatermarkLevel::Normal,
            transitions_up: 0,
            transitions_down: 0,
        }
    }

    pub fn update(
        &mut self,
        thresholds: WatermarkThresholds,
        occupancy_pct: u8,
    ) -> Option<(WatermarkLevel, WatermarkLevel)> {
        let instant = thresholds.evaluate_instant(occupancy_pct);
        if instant.rank() > self.current.rank() {
            let prev = self.current;
            self.current = instant;
            self.transitions_up = self.transitions_up.saturating_add(1);
            return Some((prev, instant));
        }
        let mut next = self.current;
        while next.rank() > instant.rank() && occupancy_pct <= thresholds.downgrade_floor(next) {
            next = match next {
                WatermarkLevel::Overflow => WatermarkLevel::Critical,
                WatermarkLevel::Critical => WatermarkLevel::High,
                WatermarkLevel::High => WatermarkLevel::Elevated,
                WatermarkLevel::Elevated | WatermarkLevel::Normal => WatermarkLevel::Normal,
            };
        }
        if next != self.current {
            let prev = self.current;
            self.current = next;
            self.transitions_down = self.transitions_down.saturating_add(1);
            return Some((prev, next));
        }
        None
    }

    pub fn force_reset(&mut self) {
        if self.current != WatermarkLevel::Normal {
            self.transitions_down = self.transitions_down.saturating_add(1);
        }
        self.current = WatermarkLevel::Normal;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DropReason {
    QueueFullLowPriority,
    BackpressureHighThrottle,
    SysExRateLimited,
    SysExOversized,
    CoalescedByNewerValue,
    ActiveSensingSuppressed,
    ClockDecimated,
    ConsumerStalledGuardTriggered,
    ProducerLimitRejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackpressureAction {
    AcceptDirect,
    AcceptIntoReserve,
    CoalesceOverwrite { existing_seq: u64 },
    ThrottleSysEx,
    DropByPriority { reason: DropReason },
    RejectAndTriggerGuard { reason: DropReason },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatermarkLadderConfig {
    pub capacity: usize,
    pub topology: QueueTopology,
    pub max_producers: usize,
    pub thresholds: WatermarkThresholds,
    pub cc_coalesce_enabled: bool,
    pub aftertouch_coalesce_enabled: bool,
    pub pitch_bend_coalesce_enabled: bool,
    pub sysex_max_bytes_per_block: usize,
    pub sysex_chunk_bytes: usize,
    pub max_frames_before_stuck_alert: u64,
    pub max_release_events_per_block: usize,
    pub audit_capacity: usize,
    pub protected_controllers: BTreeSet<u8>,
}

impl WatermarkLadderConfig {
    pub fn default_spsc(capacity: usize) -> PolicyResult<Self> {
        Self::build(capacity, QueueTopology::Spsc, 1)
    }

    pub fn default_mpsc(capacity: usize, max_producers: usize) -> PolicyResult<Self> {
        if max_producers == 0 {
            return Err(MidiRingBufferError::InvalidProducerLimit {
                limit: max_producers,
            });
        }
        Self::build(capacity, QueueTopology::Mpsc, max_producers)
    }

    fn build(capacity: usize, topology: QueueTopology, max_producers: usize) -> PolicyResult<Self> {
        if capacity == 0 {
            return Err(MidiRingBufferError::ZeroCapacity);
        }
        if capacity < 8 {
            return Err(MidiRingBufferError::CapacityTooSmall {
                capacity,
                minimum: 8,
            });
        }
        if !capacity.is_power_of_two() {
            return Err(MidiRingBufferError::CapacityNotPowerOfTwo { capacity });
        }
        let thresholds = WatermarkThresholds::standard_for_capacity(capacity)?;
        let protected_controllers = BTreeSet::from([0_u8, 32, 64, 66, 67]);
        Ok(Self {
            capacity,
            topology,
            max_producers,
            thresholds,
            cc_coalesce_enabled: true,
            aftertouch_coalesce_enabled: true,
            pitch_bend_coalesce_enabled: true,
            sysex_max_bytes_per_block: 256,
            sysex_chunk_bytes: 64,
            max_frames_before_stuck_alert: 48000 * 4,
            max_release_events_per_block: 32,
            audit_capacity: 256,
            protected_controllers,
        })
    }

    pub fn with_stuck_timeout_frames(mut self, frames: u64) -> PolicyResult<Self> {
        if frames == 0 {
            return Err(MidiRingBufferError::InvalidStuckTimeout(frames));
        }
        self.max_frames_before_stuck_alert = frames;
        Ok(self)
    }

    pub fn with_release_rate(mut self, max_per_block: usize) -> PolicyResult<Self> {
        if max_per_block == 0 {
            return Err(MidiRingBufferError::InvalidReleaseRate(max_per_block));
        }
        self.max_release_events_per_block = max_per_block;
        Ok(self)
    }

    pub fn with_audit_capacity(mut self, capacity: usize) -> PolicyResult<Self> {
        if capacity == 0 {
            return Err(MidiRingBufferError::InvalidAuditCapacity(capacity));
        }
        self.audit_capacity = capacity;
        Ok(self)
    }

    pub fn general_capacity(&self) -> usize {
        self.capacity
            .saturating_sub(self.thresholds.emergency_reserve_slots)
    }

    pub fn is_coalesce_allowed(&self, key: CoalesceKey) -> bool {
        match key {
            CoalesceKey::ControlChange { .. } => self.cc_coalesce_enabled,
            CoalesceKey::PolyAftertouch { .. } | CoalesceKey::ChannelAftertouch { .. } => {
                self.aftertouch_coalesce_enabled
            }
            CoalesceKey::PitchBend { .. } => self.pitch_bend_coalesce_enabled,
        }
    }
}

pub type CoalesceEntry = (usize, u64);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CoalesceTable {
    entries: BTreeMap<CoalesceKey, CoalesceEntry>,
}

impl CoalesceTable {
    pub fn insert(&mut self, key: CoalesceKey, slot_index: usize, seq: u64) {
        self.entries.insert(key, (slot_index, seq));
    }
    pub fn mark_overwrite(&mut self, key: &CoalesceKey) -> Option<u64> {
        let entry = self.entries.get(key)?;
        Some(entry.1)
    }
    pub fn remove_if_seq(&mut self, key: &CoalesceKey, seq: u64) -> bool {
        let matched = matches!(self.entries.get(key), Some(entry) if entry.1 == seq);
        if matched {
            self.entries.remove(key);
        }
        matched
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SysExFragmentPlan {
    pub stream_id: u32,
    pub total_bytes: usize,
    pub chunks: Vec<MidiMessagePayload>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SysExRateLimiter {
    max_bytes_per_block: usize,
    chunk_bytes: usize,
    pub bytes_remaining: usize,
    active_streams: BTreeSet<u32>,
    next_stream_id: u32,
    pub dropped_chunks: u64,
    pub completed_streams: u64,
}

impl SysExRateLimiter {
    pub fn new(max_bytes_per_block: usize, chunk_bytes: usize) -> PolicyResult<Self> {
        if chunk_bytes == 0 || chunk_bytes > max_bytes_per_block {
            return Err(MidiRingBufferError::InvalidSysExChunkSize(chunk_bytes));
        }
        Ok(Self {
            max_bytes_per_block,
            chunk_bytes,
            bytes_remaining: max_bytes_per_block,
            active_streams: BTreeSet::new(),
            next_stream_id: 1,
            dropped_chunks: 0,
            completed_streams: 0,
        })
    }

    pub fn refill_block(&mut self) {
        self.bytes_remaining = self.max_bytes_per_block;
    }

    pub fn active_stream_count(&self) -> usize {
        self.active_streams.len()
    }

    pub fn plan_fragments(&mut self, total_bytes: usize) -> PolicyResult<SysExFragmentPlan> {
        if total_bytes == 0 {
            return Err(MidiRingBufferError::InvalidSysExPayloadSize(total_bytes));
        }
        let stream_id = self.next_stream_id;
        self.next_stream_id = self.next_stream_id.saturating_add(1);
        let chunk_count_usize = total_bytes.div_ceil(self.chunk_bytes);
        let chunk_count = u16::try_from(chunk_count_usize)
            .map_err(|_| MidiRingBufferError::InvalidSysExPayloadSize(total_bytes))?;
        let mut chunks = Vec::with_capacity(chunk_count_usize);
        let mut remaining = total_bytes;
        for idx in 0..chunk_count {
            let payload_len = remaining.min(self.chunk_bytes);
            remaining = remaining.saturating_sub(payload_len);
            chunks.push(MidiMessagePayload::SysExChunk {
                stream_id,
                chunk_index: idx,
                chunk_count,
                payload_len,
                is_final: idx + 1 == chunk_count,
            });
        }
        Ok(SysExFragmentPlan {
            stream_id,
            total_bytes,
            chunks,
        })
    }

    pub fn try_consume_chunk(
        &mut self,
        stream_id: u32,
        payload_len: usize,
        is_final: bool,
    ) -> PolicyResult<()> {
        if payload_len == 0 || payload_len > self.chunk_bytes {
            self.dropped_chunks = self.dropped_chunks.saturating_add(1);
            return Err(MidiRingBufferError::InvalidSysExChunkSize(payload_len));
        }
        if payload_len > self.bytes_remaining {
            self.dropped_chunks = self.dropped_chunks.saturating_add(1);
            return Err(MidiRingBufferError::SysExStreamBudgetExceeded {
                requested_bytes: payload_len,
                remaining_bytes: self.bytes_remaining,
            });
        }
        self.bytes_remaining = self.bytes_remaining.saturating_sub(payload_len);
        if is_final {
            self.active_streams.remove(&stream_id);
            self.completed_streams = self.completed_streams.saturating_add(1);
        } else {
            self.active_streams.insert(stream_id);
        }
        Ok(())
    }
}

pub type ActiveNoteKey = (u8, u8);

pub type ActiveNoteState = (u32, SampleFrame);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GuardSeverity {
    Nominal,
    Watch,
    Warning,
    EmergencyPanic,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntheticReleasePlan {
    pub epoch: QueueEpoch,
    pub frame: SampleFrame,
    pub severity: GuardSeverity,
    pub affected_channels: BTreeSet<u8>,
    pub events: Vec<MidiEnvelope>,
    pub reason: &'static str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StuckNoteGuard {
    active_notes: BTreeMap<ActiveNoteKey, ActiveNoteState>,
    sustained_channels: BTreeSet<u8>,
    max_frames_before_alert: u64,
    max_release_events_per_block: usize,
    pub total_guard_triggers: u64,
    pub total_synthetic_releases: u64,
}

impl StuckNoteGuard {
    pub fn new(max_frames_before_alert: u64, max_release_events_per_block: usize) -> Self {
        Self {
            active_notes: BTreeMap::new(),
            sustained_channels: BTreeSet::new(),
            max_frames_before_alert,
            max_release_events_per_block,
            total_guard_triggers: 0,
            total_synthetic_releases: 0,
        }
    }

    pub fn active_note_count(&self) -> usize {
        self.active_notes.len()
    }
    pub fn sustained_channel_count(&self) -> usize {
        self.sustained_channels.len()
    }

    pub fn observe_payload(&mut self, payload: &MidiMessagePayload, frame: SampleFrame) {
        match payload {
            MidiMessagePayload::NoteOn {
                channel,
                note,
                velocity,
            } if velocity.raw() > 0 => {
                let key = (channel.raw(), note.raw());
                if let Some(state) = self.active_notes.get_mut(&key) {
                    state.0 = state.0.saturating_add(1);
                } else {
                    self.active_notes.insert(key, (1, frame));
                }
            }
            MidiMessagePayload::NoteOff { channel, note, .. }
            | MidiMessagePayload::NoteOn { channel, note, .. } => {
                let key = (channel.raw(), note.raw());
                if let Some(state) = self.active_notes.get_mut(&key) {
                    if state.0 <= 1 {
                        self.active_notes.remove(&key);
                    } else {
                        state.0 -= 1;
                    }
                }
            }
            MidiMessagePayload::AllNotesOff { channel }
            | MidiMessagePayload::AllSoundOff { channel } => {
                let ch = channel.raw();
                self.active_notes.retain(|k, _| k.0 != ch);
                self.sustained_channels.remove(&ch);
            }
            MidiMessagePayload::ControlChange {
                channel,
                controller,
                value,
            } if controller.raw() == 64 => {
                if value.raw() >= 64 {
                    self.sustained_channels.insert(channel.raw());
                } else {
                    self.sustained_channels.remove(&channel.raw());
                }
            }
            _ => {}
        }
    }

    pub fn detect_stale_notes(&self, current_frame: SampleFrame) -> Vec<ActiveNoteKey> {
        self.active_notes
            .iter()
            .filter(|(_, state)| {
                current_frame.saturating_sub(state.1) >= self.max_frames_before_alert
            })
            .map(|(key, _)| *key)
            .collect()
    }

    fn push_synth(
        events: &mut Vec<MidiEnvelope>,
        next_seq: &mut u64,
        frame: SampleFrame,
        epoch: QueueEpoch,
        payload: MidiMessagePayload,
    ) {
        let seq = *next_seq;
        *next_seq = next_seq.saturating_add(1);
        events.push(MidiEnvelope {
            seq,
            producer: ProducerId(0),
            frame,
            epoch,
            payload,
            priority: MidiPriorityTier::EmergencyKeepAlive,
            is_synthetic: true,
            overwrite_count: 0,
        });
    }

    pub fn build_release_plan(
        &mut self,
        epoch: QueueEpoch,
        frame: SampleFrame,
        next_seq: &mut u64,
        emergency: bool,
    ) -> SyntheticReleasePlan {
        let mut affected_channels = BTreeSet::new();
        let mut events = Vec::new();
        let (severity, reason) = if emergency {
            (
                GuardSeverity::EmergencyPanic,
                "队列极端溢出触发全通道紧急防挂音释音",
            )
        } else {
            (
                GuardSeverity::Warning,
                "检测到超时活跃音符触发定向防挂音释放",
            )
        };

        if emergency {
            for key in self.active_notes.keys() {
                affected_channels.insert(key.0);
            }
            for ch in &self.sustained_channels {
                affected_channels.insert(*ch);
            }
            for &ch in &affected_channels {
                if events.len() >= self.max_release_events_per_block {
                    break;
                }
                if let Ok(channel) = MidiChannel::new(ch) {
                    Self::push_synth(
                        &mut events,
                        next_seq,
                        frame,
                        epoch,
                        MidiMessagePayload::AllNotesOff { channel },
                    );
                    if events.len() < self.max_release_events_per_block {
                        Self::push_synth(
                            &mut events,
                            next_seq,
                            frame,
                            epoch,
                            MidiMessagePayload::AllSoundOff { channel },
                        );
                    }
                }
            }
            self.active_notes.clear();
            self.sustained_channels.clear();
        } else {
            for key in self.detect_stale_notes(frame) {
                if events.len() >= self.max_release_events_per_block {
                    break;
                }
                affected_channels.insert(key.0);
                if let (Ok(channel), Ok(note), Ok(velocity)) = (
                    MidiChannel::new(key.0),
                    MidiData7::new(key.1, "note"),
                    MidiData7::new(0, "velocity"),
                ) {
                    Self::push_synth(
                        &mut events,
                        next_seq,
                        frame,
                        epoch,
                        MidiMessagePayload::NoteOff {
                            channel,
                            note,
                            velocity,
                        },
                    );
                }
                self.active_notes.remove(&key);
            }
        }

        if !events.is_empty() {
            self.total_guard_triggers = self.total_guard_triggers.saturating_add(1);
            self.total_synthetic_releases = self
                .total_synthetic_releases
                .saturating_add(events.len() as u64);
        }

        SyntheticReleasePlan {
            epoch,
            frame,
            severity,
            affected_channels,
            events,
            reason,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditEventKind {
    Enqueued,
    Dequeued,
    Coalesced,
    Dropped,
    ReserveUsed,
    SysExThrottled,
    WatermarkChanged,
    GuardTriggered,
    EpochReset,
    ProducerRejected,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditEntry {
    pub audit_seq: u64,
    pub frame: SampleFrame,
    pub epoch: QueueEpoch,
    pub kind: AuditEventKind,
    pub drop_reason: Option<DropReason>,
    pub watermark_after: WatermarkLevel,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TelemetryCounters {
    pub total_enqueued: u64,
    pub total_dequeued: u64,
    pub total_coalesced: u64,
    pub total_dropped: u64,
    pub total_reserve_used: u64,
    pub total_keep_alive_seen: u64,
    pub total_keep_alive_preserved: u64,
    pub peak_occupancy: usize,
    pub enqueued_by_tier: BTreeMap<MidiPriorityTier, u64>,
    pub dropped_by_tier: BTreeMap<MidiPriorityTier, u64>,
    pub dropped_by_reason: BTreeMap<DropReason, u64>,
    pub dropped_by_channel: BTreeMap<u8, u64>,
}

impl TelemetryCounters {
    pub fn record_enqueued(
        &mut self,
        tier: MidiPriorityTier,
        used_reserve: bool,
        occupancy: usize,
    ) {
        self.total_enqueued = self.total_enqueued.saturating_add(1);
        if used_reserve {
            self.total_reserve_used = self.total_reserve_used.saturating_add(1);
        }
        if tier.can_use_reserve() {
            self.total_keep_alive_seen = self.total_keep_alive_seen.saturating_add(1);
            self.total_keep_alive_preserved = self.total_keep_alive_preserved.saturating_add(1);
        }
        if occupancy > self.peak_occupancy {
            self.peak_occupancy = occupancy;
        }
        *self.enqueued_by_tier.entry(tier).or_insert(0) += 1;
    }

    pub fn record_coalesced(&mut self, tier: MidiPriorityTier) {
        self.total_coalesced = self.total_coalesced.saturating_add(1);
        *self
            .dropped_by_reason
            .entry(DropReason::CoalescedByNewerValue)
            .or_insert(0) += 1;
        *self.enqueued_by_tier.entry(tier).or_insert(0) += 1;
    }

    pub fn record_dropped(
        &mut self,
        tier: MidiPriorityTier,
        channel: Option<u8>,
        reason: DropReason,
    ) {
        self.total_dropped = self.total_dropped.saturating_add(1);
        if tier.can_use_reserve() {
            self.total_keep_alive_seen = self.total_keep_alive_seen.saturating_add(1);
        }
        *self.dropped_by_tier.entry(tier).or_insert(0) += 1;
        *self.dropped_by_reason.entry(reason).or_insert(0) += 1;
        if let Some(ch) = channel {
            *self.dropped_by_channel.entry(ch).or_insert(0) += 1;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TelemetryAuditLog {
    capacity: usize,
    next_seq: u64,
    pub entries: VecDeque<AuditEntry>,
    pub counters: TelemetryCounters,
}

impl TelemetryAuditLog {
    pub fn new(capacity: usize) -> PolicyResult<Self> {
        if capacity == 0 {
            return Err(MidiRingBufferError::InvalidAuditCapacity(capacity));
        }
        Ok(Self {
            capacity,
            next_seq: 1,
            entries: VecDeque::with_capacity(capacity.min(64)),
            counters: TelemetryCounters::default(),
        })
    }

    pub fn push_event(
        &mut self,
        frame: SampleFrame,
        epoch: QueueEpoch,
        kind: AuditEventKind,
        drop_reason: Option<DropReason>,
        watermark_after: WatermarkLevel,
    ) {
        let audit_seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        if self.entries.len() == self.capacity {
            self.entries.pop_front();
        }
        self.entries.push_back(AuditEntry {
            audit_seq,
            frame,
            epoch,
            kind,
            drop_reason,
            watermark_after,
        });
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditReport {
    pub drop_rate_bp: u32,
    pub coalesce_efficiency_bp: u32,
    pub keep_alive_preservation_bp: u32,
    pub health_score: u8,
    pub peak_occupancy: usize,
    pub watermark_upgrades: u64,
    pub watermark_downgrades: u64,
    pub guard_triggers: u64,
    pub synthetic_releases: u64,
    pub diagnostics: Vec<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingQueueStatsSnapshot {
    pub occupancy: usize,
    pub capacity: usize,
    pub occupancy_pct: u8,
    pub available_general_slots: usize,
    pub available_reserve_slots: usize,
    pub watermark_level: WatermarkLevel,
    pub active_notes: usize,
    pub coalesced_entries: usize,
    pub current_epoch: QueueEpoch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnqueueDecision {
    pub action: BackpressureAction,
    pub enqueued_seq: Option<u64>,
    pub coalesced_key: Option<CoalesceKey>,
    pub watermark_after: WatermarkLevel,
    pub guard_triggered: bool,
}

#[derive(Clone, Debug)]
pub struct MidiRingBufferPolicyEngine {
    pub config: WatermarkLadderConfig,
    slots: Vec<Option<MidiEnvelope>>,
    head: usize,
    tail: usize,
    count: usize,
    next_seq: u64,
    pub current_epoch: QueueEpoch,
    last_frame: SampleFrame,
    registered_producers: BTreeSet<ProducerId>,
    pub ladder: WatermarkLadderState,
    coalesce_table: CoalesceTable,
    pub sysex_limiter: SysExRateLimiter,
    pub stuck_guard: StuckNoteGuard,
    pub audit_log: TelemetryAuditLog,
    clock_counter: u64,
}

impl MidiRingBufferPolicyEngine {
    pub fn new(config: WatermarkLadderConfig) -> PolicyResult<Self> {
        let capacity = config.capacity;
        let sysex_limiter =
            SysExRateLimiter::new(config.sysex_max_bytes_per_block, config.sysex_chunk_bytes)?;
        let audit_log = TelemetryAuditLog::new(config.audit_capacity)?;
        let stuck_guard = StuckNoteGuard::new(
            config.max_frames_before_stuck_alert,
            config.max_release_events_per_block,
        );
        Ok(Self {
            config,
            slots: vec![None; capacity],
            head: 0,
            tail: 0,
            count: 0,
            next_seq: 1,
            current_epoch: QueueEpoch::initial(),
            last_frame: SampleFrame(0),
            registered_producers: BTreeSet::new(),
            ladder: WatermarkLadderState::new(),
            coalesce_table: CoalesceTable::default(),
            sysex_limiter,
            stuck_guard,
            audit_log,
            clock_counter: 0,
        })
    }

    pub fn snapshot(&self) -> RingQueueStatsSnapshot {
        let capacity = self.config.capacity;
        let general_cap = self.config.general_capacity();
        RingQueueStatsSnapshot {
            occupancy: self.count,
            capacity,
            occupancy_pct: self.occupancy_pct(),
            available_general_slots: general_cap.saturating_sub(self.count),
            available_reserve_slots: capacity.saturating_sub(self.count.max(general_cap)),
            watermark_level: self.ladder.current,
            active_notes: self.stuck_guard.active_note_count(),
            coalesced_entries: self.coalesce_table.entries.len(),
            current_epoch: self.current_epoch,
        }
    }

    fn occupancy_pct(&self) -> u8 {
        ((self.count.saturating_mul(100)) / self.config.capacity).min(100) as u8
    }

    fn validate_producer(&mut self, producer: ProducerId) -> PolicyResult<()> {
        if self.config.topology == QueueTopology::Spsc {
            if let Some(&existing) = self.registered_producers.first()
                && existing != producer
            {
                return Err(MidiRingBufferError::SpscProducerViolation {
                    allowed: existing.0,
                    actual: producer.0,
                });
            }
        } else if !self.registered_producers.contains(&producer)
            && self.registered_producers.len() >= self.config.max_producers
        {
            return Err(MidiRingBufferError::MpscProducerLimitExceeded {
                limit: self.config.max_producers,
                producer: producer.0,
            });
        }
        self.registered_producers.insert(producer);
        Ok(())
    }

    fn advance_frame(&mut self, frame: SampleFrame) -> PolicyResult<()> {
        if frame.0 < self.last_frame.0 {
            return Err(MidiRingBufferError::FrameRegression {
                previous: self.last_frame.0,
                current: frame.0,
            });
        }
        self.last_frame = frame;
        Ok(())
    }

    fn sync_watermark(&mut self) {
        let pct = self.occupancy_pct();
        if let Some((_, next)) = self.ladder.update(self.config.thresholds, pct) {
            self.audit_log.push_event(
                self.last_frame,
                self.current_epoch,
                AuditEventKind::WatermarkChanged,
                None,
                next,
            );
        }
    }

    fn log(&mut self, frame: SampleFrame, kind: AuditEventKind, drop_reason: Option<DropReason>) {
        self.audit_log.push_event(
            frame,
            self.current_epoch,
            kind,
            drop_reason,
            self.ladder.current,
        );
    }

    fn finish(
        &self,
        action: BackpressureAction,
        enqueued_seq: Option<u64>,
        coalesced_key: Option<CoalesceKey>,
        guard_triggered: bool,
    ) -> PolicyResult<EnqueueDecision> {
        Ok(EnqueueDecision {
            action,
            enqueued_seq,
            coalesced_key,
            watermark_after: self.ladder.current,
            guard_triggered,
        })
    }

    fn drop_event(
        &mut self,
        frame: SampleFrame,
        priority: MidiPriorityTier,
        channel: Option<u8>,
        kind: AuditEventKind,
        reason: DropReason,
        action: BackpressureAction,
        guard: bool,
    ) -> PolicyResult<EnqueueDecision> {
        self.audit_log
            .counters
            .record_dropped(priority, channel, reason);
        self.log(frame, kind, Some(reason));
        self.finish(action, None, None, guard)
    }

    pub fn try_enqueue(
        &mut self,
        producer: ProducerId,
        frame: SampleFrame,
        payload: MidiMessagePayload,
    ) -> PolicyResult<EnqueueDecision> {
        self.advance_frame(frame)?;
        let priority = payload.priority_tier();
        let channel = payload.channel();
        if let Err(err) = self.validate_producer(producer) {
            self.audit_log.counters.record_dropped(
                priority,
                channel,
                DropReason::ProducerLimitRejected,
            );
            self.log(
                frame,
                AuditEventKind::ProducerRejected,
                Some(DropReason::ProducerLimitRejected),
            );
            return Err(err);
        }
        let level = self.ladder.current;

        if matches!(payload, MidiMessagePayload::ActiveSensing)
            && level.rank() >= WatermarkLevel::Elevated.rank()
        {
            let reason = DropReason::ActiveSensingSuppressed;
            return self.drop_event(
                frame,
                priority,
                channel,
                AuditEventKind::Dropped,
                reason,
                BackpressureAction::DropByPriority { reason },
                false,
            );
        }
        if matches!(payload, MidiMessagePayload::TimingClock) {
            self.clock_counter = self.clock_counter.saturating_add(1);
            if level.rank() >= WatermarkLevel::High.rank() && !self.clock_counter.is_multiple_of(2)
            {
                let reason = DropReason::ClockDecimated;
                return self.drop_event(
                    frame,
                    priority,
                    channel,
                    AuditEventKind::Dropped,
                    reason,
                    BackpressureAction::DropByPriority { reason },
                    false,
                );
            }
        }
        if let Some(key) = payload.coalesce_key()
            && self.config.is_coalesce_allowed(key)
            && level.rank() >= WatermarkLevel::Elevated.rank()
            && let Some(entry) = self.coalesce_table.entries.get(&key).copied()
            && let Some(slot_env) = self.slots.get_mut(entry.0).and_then(|s| s.as_mut())
            && slot_env.seq == entry.1
        {
            slot_env.frame = frame;
            slot_env.producer = producer;
            slot_env.payload = payload.clone();
            slot_env.overwrite_count = slot_env.overwrite_count.saturating_add(1);
            self.coalesce_table.mark_overwrite(&key);
            self.stuck_guard.observe_payload(&payload, frame);
            self.audit_log.counters.record_coalesced(priority);
            self.log(
                frame,
                AuditEventKind::Coalesced,
                Some(DropReason::CoalescedByNewerValue),
            );
            return self.finish(
                BackpressureAction::CoalesceOverwrite {
                    existing_seq: entry.1,
                },
                Some(entry.1),
                Some(key),
                false,
            );
        }
        if let MidiMessagePayload::SysExChunk {
            stream_id,
            payload_len,
            is_final,
            ..
        } = payload
        {
            if level.rank() >= WatermarkLevel::Elevated.rank() {
                return self.drop_event(
                    frame,
                    priority,
                    channel,
                    AuditEventKind::SysExThrottled,
                    DropReason::BackpressureHighThrottle,
                    BackpressureAction::ThrottleSysEx,
                    false,
                );
            }
            if let Err(err) = self
                .sysex_limiter
                .try_consume_chunk(stream_id, payload_len, is_final)
            {
                let reason = if matches!(err, MidiRingBufferError::InvalidSysExChunkSize(_)) {
                    DropReason::SysExOversized
                } else {
                    DropReason::SysExRateLimited
                };
                return self.drop_event(
                    frame,
                    priority,
                    channel,
                    AuditEventKind::SysExThrottled,
                    reason,
                    BackpressureAction::ThrottleSysEx,
                    false,
                );
            }
        }

        let is_critical_cc = matches!(&payload, MidiMessagePayload::ControlChange { controller, .. } if self.config.protected_controllers.contains(&controller.raw()));
        let general_full = self.count >= self.config.general_capacity();
        if self.count >= self.config.capacity {
            let reason = DropReason::ConsumerStalledGuardTriggered;
            return self.drop_event(
                frame,
                priority,
                channel,
                AuditEventKind::GuardTriggered,
                reason,
                BackpressureAction::RejectAndTriggerGuard { reason },
                true,
            );
        }
        if general_full
            && !priority.can_use_reserve()
            && (!is_critical_cc || priority.droppable_at(level))
        {
            let reason = DropReason::QueueFullLowPriority;
            return self.drop_event(
                frame,
                priority,
                channel,
                AuditEventKind::Dropped,
                reason,
                BackpressureAction::DropByPriority { reason },
                false,
            );
        }

        let used_reserve = general_full && priority.can_use_reserve();
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let slot_index = self.tail;
        let coalesce_key = payload.coalesce_key();
        self.stuck_guard.observe_payload(&payload, frame);
        self.slots[slot_index] = Some(MidiEnvelope {
            seq,
            producer,
            frame,
            epoch: self.current_epoch,
            payload,
            priority,
            is_synthetic: false,
            overwrite_count: 0,
        });
        self.tail = (self.tail + 1) & (self.config.capacity - 1);
        self.count = self.count.saturating_add(1);
        if let Some(key) = coalesce_key
            && self.config.is_coalesce_allowed(key)
        {
            self.coalesce_table.insert(key, slot_index, seq);
        }
        self.sync_watermark();
        self.audit_log
            .counters
            .record_enqueued(priority, used_reserve, self.count);
        self.log(
            frame,
            if used_reserve {
                AuditEventKind::ReserveUsed
            } else {
                AuditEventKind::Enqueued
            },
            None,
        );
        self.finish(
            if used_reserve {
                BackpressureAction::AcceptIntoReserve
            } else {
                BackpressureAction::AcceptDirect
            },
            Some(seq),
            None,
            false,
        )
    }

    pub fn try_dequeue(&mut self) -> PolicyResult<MidiEnvelope> {
        if self.count == 0 {
            return Err(MidiRingBufferError::EmptyQueue);
        }
        let env = self.slots[self.head]
            .take()
            .ok_or(MidiRingBufferError::EmptyQueue)?;
        self.head = (self.head + 1) & (self.config.capacity - 1);
        self.count = self.count.saturating_sub(1);
        if let Some(key) = env.payload.coalesce_key() {
            self.coalesce_table.remove_if_seq(&key, env.seq);
        }
        self.sync_watermark();
        self.audit_log.counters.total_dequeued =
            self.audit_log.counters.total_dequeued.saturating_add(1);
        self.audit_log.push_event(
            env.frame,
            env.epoch,
            AuditEventKind::Dequeued,
            None,
            self.ladder.current,
        );
        Ok(env)
    }

    pub fn drain_up_to(&mut self, max_count: usize) -> Vec<MidiEnvelope> {
        let mut out = Vec::with_capacity(max_count.min(self.count));
        while out.len() < max_count
            && let Ok(env) = self.try_dequeue()
        {
            out.push(env);
        }
        out
    }

    pub fn advance_block(&mut self, frame: SampleFrame) -> PolicyResult<()> {
        self.advance_frame(frame)?;
        self.sysex_limiter.refill_block();
        Ok(())
    }

    fn run_guard(
        &mut self,
        frame: SampleFrame,
        emergency: bool,
    ) -> PolicyResult<SyntheticReleasePlan> {
        self.advance_frame(frame)?;
        let plan = self.stuck_guard.build_release_plan(
            self.current_epoch,
            frame,
            &mut self.next_seq,
            emergency,
        );
        if emergency || !plan.events.is_empty() {
            self.log(
                frame,
                AuditEventKind::GuardTriggered,
                Some(DropReason::ConsumerStalledGuardTriggered),
            );
        }
        Ok(plan)
    }

    pub fn trigger_emergency_panic(
        &mut self,
        frame: SampleFrame,
    ) -> PolicyResult<SyntheticReleasePlan> {
        self.run_guard(frame, true)
    }

    pub fn build_stale_note_release_plan(
        &mut self,
        frame: SampleFrame,
    ) -> PolicyResult<SyntheticReleasePlan> {
        self.run_guard(frame, false)
    }

    pub fn recover_with_new_epoch(&mut self, frame: SampleFrame) -> PolicyResult<QueueEpoch> {
        self.advance_frame(frame)?;
        self.slots.fill(None);
        self.head = 0;
        self.tail = 0;
        self.count = 0;
        self.coalesce_table.entries.clear();
        self.sysex_limiter.refill_block();
        self.sysex_limiter.active_streams.clear();
        self.ladder.force_reset();
        self.current_epoch = self.current_epoch.next();
        self.log(frame, AuditEventKind::EpochReset, None);
        Ok(self.current_epoch)
    }

    pub fn audit_report(&self) -> AuditReport {
        let c = &self.audit_log.counters;
        let attempts = c.total_enqueued.saturating_add(c.total_dropped);
        let drop_rate_bp = if attempts == 0 {
            0
        } else {
            ((c.total_dropped * 10000) / attempts) as u32
        };
        let cbase = c.total_enqueued.saturating_add(c.total_coalesced);
        let coalesce_efficiency_bp = if cbase == 0 {
            0
        } else {
            ((c.total_coalesced * 10000) / cbase) as u32
        };
        let keep_alive_preservation_bp = if c.total_keep_alive_seen == 0 {
            10000
        } else {
            ((c.total_keep_alive_preserved * 10000) / c.total_keep_alive_seen) as u32
        };
        let penalty = (drop_rate_bp / 250)
            + if keep_alive_preservation_bp < 10000 {
                40
            } else {
                0
            }
            + if self.stuck_guard.total_guard_triggers > 0 {
                15
            } else {
                0
            };
        let health_score = 100_u8.saturating_sub(penalty.min(100) as u8);
        let mut diagnostics = Vec::new();
        if drop_rate_bp > 500 {
            diagnostics.push("丢包率偏高，建议提高环形缓冲区容量或降低低优先级突发流量");
        }
        if keep_alive_preservation_bp < 10000 {
            diagnostics.push("检测到保活释音事件丢失，需立即扩大紧急保留区槽位");
        }
        if self.stuck_guard.total_guard_triggers > 0 {
            diagnostics.push("防挂音保护已触发，建议排查消费端音频回调阻塞问题");
        }
        if diagnostics.is_empty() {
            diagnostics.push("实时 MIDI 环形缓冲区运行健康，无异常背压与挂音风险");
        }
        AuditReport {
            drop_rate_bp,
            coalesce_efficiency_bp,
            keep_alive_preservation_bp,
            health_score,
            peak_occupancy: c.peak_occupancy,
            watermark_upgrades: self.ladder.transitions_up,
            watermark_downgrades: self.ladder.transitions_down,
            guard_triggers: self.stuck_guard.total_guard_triggers,
            synthetic_releases: self.stuck_guard.total_synthetic_releases,
            diagnostics,
        }
    }
}
