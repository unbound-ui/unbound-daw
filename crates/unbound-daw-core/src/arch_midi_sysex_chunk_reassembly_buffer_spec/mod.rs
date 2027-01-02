use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const REALTIME_MIN: u8 = 0xF8;
const DATA_BYTE_MAX: u8 = 0x7F;
const EXTENDED_MFR_PREFIX: u8 = 0x00;
const UNIVERSAL_NON_REALTIME_ID: u8 = 0x7E;
const UNIVERSAL_REALTIME_ID: u8 = 0x7F;
const EDUCATIONAL_MFR_ID: u8 = 0x7D;
const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x00000100000001b3;
const FNV1A_32_OFFSET_BASIS: u32 = 0x811c9dc5;
const FNV1A_32_PRIME: u32 = 0x01000193;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RealtimeMessageKind {
    TimingClock,
    UndefinedF9,
    Start,
    Continue,
    Stop,
    UndefinedFd,
    ActiveSensing,
    SystemReset,
}

impl RealtimeMessageKind {
    pub fn from_status_byte(byte: u8) -> Option<Self> {
        match byte {
            0xF8 => Some(Self::TimingClock),
            0xF9 => Some(Self::UndefinedF9),
            0xFA => Some(Self::Start),
            0xFB => Some(Self::Continue),
            0xFC => Some(Self::Stop),
            0xFD => Some(Self::UndefinedFd),
            0xFE => Some(Self::ActiveSensing),
            0xFF => Some(Self::SystemReset),
            _ => None,
        }
    }

    pub fn as_byte(&self) -> u8 {
        match self {
            Self::TimingClock => 0xF8,
            Self::UndefinedF9 => 0xF9,
            Self::Start => 0xFA,
            Self::Continue => 0xFB,
            Self::Stop => 0xFC,
            Self::UndefinedFd => 0xFD,
            Self::ActiveSensing => 0xFE,
            Self::SystemReset => 0xFF,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::TimingClock => "实时时钟",
            Self::UndefinedF9 => "保留实时消息0xF9",
            Self::Start => "实时开始",
            Self::Continue => "实时继续",
            Self::Stop => "实时停止",
            Self::UndefinedFd => "保留实时消息0xFD",
            Self::ActiveSensing => "主动传感心跳",
            Self::SystemReset => "系统复位",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealtimePassthroughEvent {
    pub kind: RealtimeMessageKind,
    pub raw_byte: u8,
    pub block_index: u64,
    pub sample_offset: u32,
    pub timestamp_us: u64,
    pub interleaved_in_sysex: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ManufacturerId {
    Standard(u8),
    Extended([u8; 3]),
    UniversalNonRealtime,
    UniversalRealtime,
    Educational,
}

impl ManufacturerId {
    pub fn parse_from_payload(payload: &[u8]) -> Result<(Self, usize), SysExSpecError> {
        let Some(&first) = payload.first() else {
            return Err(SysExSpecError::MalformedManufacturerId { payload_len: 0 });
        };
        if first == EXTENDED_MFR_PREFIX {
            if payload.len() < 3 {
                return Err(SysExSpecError::MalformedManufacturerId {
                    payload_len: payload.len(),
                });
            }
            return Ok((Self::Extended([payload[0], payload[1], payload[2]]), 3));
        }
        let parsed = match first {
            UNIVERSAL_NON_REALTIME_ID => Self::UniversalNonRealtime,
            UNIVERSAL_REALTIME_ID => Self::UniversalRealtime,
            EDUCATIONAL_MFR_ID => Self::Educational,
            id => Self::Standard(id),
        };
        Ok((parsed, 1))
    }

    pub fn header_len(&self) -> usize {
        match self {
            Self::Extended(_) => 3,
            Self::Standard(_)
            | Self::UniversalNonRealtime
            | Self::UniversalRealtime
            | Self::Educational => 1,
        }
    }

    pub fn as_bytes(&self) -> Vec<u8> {
        match self {
            Self::Standard(id) => vec![*id],
            Self::Extended(bytes) => bytes.to_vec(),
            Self::UniversalNonRealtime => vec![UNIVERSAL_NON_REALTIME_ID],
            Self::UniversalRealtime => vec![UNIVERSAL_REALTIME_ID],
            Self::Educational => vec![EDUCATIONAL_MFR_ID],
        }
    }

    pub fn category_zh(&self) -> &'static str {
        match self {
            Self::Standard(_) => "标准单字节制造商",
            Self::Extended(_) => "扩展三字节制造商",
            Self::UniversalNonRealtime => "通用非实时系统专属",
            Self::UniversalRealtime => "通用实时系统专属",
            Self::Educational => "教育与研发专用",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RouteTarget {
    pub route_id: String,
    pub lane_priority: u8,
    pub require_fingerprint_match: bool,
}

impl RouteTarget {
    pub fn new(route_id: impl Into<String>, lane_priority: u8) -> Self {
        Self {
            route_id: route_id.into(),
            lane_priority,
            require_fingerprint_match: false,
        }
    }

    pub fn with_fingerprint_requirement(mut self, required: bool) -> Self {
        self.require_fingerprint_match = required;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoutingDecision {
    Matched { target: RouteTarget },
    Fallback { target: RouteTarget },
    Unrouted,
    BlockedByPolicy,
}

#[derive(Debug, Clone, Default)]
pub struct ManufacturerRouter {
    routes: BTreeMap<ManufacturerId, RouteTarget>,
    blocked: BTreeSet<ManufacturerId>,
    fallback: Option<RouteTarget>,
}

impl ManufacturerRouter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_route(
        &mut self,
        manufacturer: ManufacturerId,
        target: RouteTarget,
    ) -> Option<RouteTarget> {
        self.routes.insert(manufacturer, target)
    }

    pub fn remove_route(&mut self, manufacturer: ManufacturerId) -> Option<RouteTarget> {
        self.routes.remove(&manufacturer)
    }

    pub fn block_manufacturer(&mut self, manufacturer: ManufacturerId) -> bool {
        self.blocked.insert(manufacturer)
    }

    pub fn unblock_manufacturer(&mut self, manufacturer: ManufacturerId) -> bool {
        self.blocked.remove(&manufacturer)
    }

    pub fn set_fallback(&mut self, fallback: Option<RouteTarget>) {
        self.fallback = fallback;
    }

    pub fn resolve(&self, manufacturer: ManufacturerId) -> RoutingDecision {
        if self.blocked.contains(&manufacturer) {
            return RoutingDecision::BlockedByPolicy;
        }
        if let Some(target) = self.routes.get(&manufacturer) {
            return RoutingDecision::Matched {
                target: target.clone(),
            };
        }
        if let Some(target) = &self.fallback {
            return RoutingDecision::Fallback {
                target: target.clone(),
            };
        }
        RoutingDecision::Unrouted
    }

    pub fn route_count(&self) -> usize {
        self.routes.len()
    }

    pub fn blocked_count(&self) -> usize {
        self.blocked.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackpressurePolicy {
    RejectIncoming,
    DropOldestCompleted,
    AbortActiveFrame,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressureLevel {
    Normal,
    HighWatermark,
    Saturated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysExBufferConfig {
    pub ring_capacity_bytes: usize,
    pub max_frame_bytes: usize,
    pub max_completed_frames: usize,
    pub high_watermark_percent: u8,
    pub idle_timeout_us: u64,
    pub total_timeout_us: u64,
    pub backpressure_policy: BackpressurePolicy,
}

impl SysExBufferConfig {
    pub fn default_spec() -> Self {
        Self {
            ring_capacity_bytes: 65_536,
            max_frame_bytes: 16_384,
            max_completed_frames: 64,
            high_watermark_percent: 80,
            idle_timeout_us: 250_000,
            total_timeout_us: 2_000_000,
            backpressure_policy: BackpressurePolicy::DropOldestCompleted,
        }
    }

    pub fn validate(&self) -> Result<(), SysExSpecError> {
        if self.ring_capacity_bytes == 0 {
            return Err(SysExSpecError::InvalidConfig(
                "环形缓冲区容量必须大于零字节".to_string(),
            ));
        }
        if self.max_frame_bytes == 0 {
            return Err(SysExSpecError::InvalidConfig(
                "单帧最大载荷长度必须大于零字节".to_string(),
            ));
        }
        if self.max_frame_bytes > self.ring_capacity_bytes {
            return Err(SysExSpecError::InvalidConfig(
                "单帧最大载荷长度不能超过环形缓冲区总容量".to_string(),
            ));
        }
        if self.max_completed_frames == 0 {
            return Err(SysExSpecError::InvalidConfig(
                "已完成报文队列容量上限必须大于零".to_string(),
            ));
        }
        if self.high_watermark_percent == 0 || self.high_watermark_percent > 100 {
            return Err(SysExSpecError::InvalidConfig(
                "高水位百分比必须位于一至一百之间".to_string(),
            ));
        }
        if self.idle_timeout_us == 0 || self.total_timeout_us == 0 {
            return Err(SysExSpecError::InvalidConfig(
                "分片空闲超时与总装帧超时均必须大于零微秒".to_string(),
            ));
        }
        if self.idle_timeout_us > self.total_timeout_us {
            return Err(SysExSpecError::InvalidConfig(
                "分片空闲超时不能大于报文总装帧超时".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SysExSpecError {
    InvalidConfig(String),
    RingCapacityExhausted {
        required: usize,
        available: usize,
    },
    FrameSizeExceeded {
        limit: usize,
        attempted: usize,
    },
    CompletedQueueFull {
        limit: usize,
    },
    MalformedManufacturerId {
        payload_len: usize,
    },
    NonRealtimeStatusInFrame {
        status: u8,
        active_bytes: usize,
    },
    OrphanEndOfExclusive {
        block_index: u64,
        sample_offset: u32,
    },
    ActiveFrameTimedOut {
        reason_zh: &'static str,
        elapsed_us: u64,
        discarded_bytes: usize,
    },
    FingerprintMismatch {
        wanted_fnv64: u64,
        actual_fnv64: u64,
    },
    ChecksumMismatch {
        wanted_fnv32: u32,
        actual_fnv32: u32,
    },
}

impl fmt::Display for SysExSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(detail) => write!(f, "系统专属缓冲配置非法：{}", detail),
            Self::RingCapacityExhausted {
                required,
                available,
            } => write!(
                f,
                "环形缓冲区空间不足：需要 {} 字节，当前仅剩 {} 字节",
                required, available
            ),
            Self::FrameSizeExceeded { limit, attempted } => write!(
                f,
                "单帧系统专属报文超出长度上限：上限 {} 字节，尝试写入 {} 字节",
                limit, attempted
            ),
            Self::CompletedQueueFull { limit } => {
                write!(f, "已完成系统专属报文队列已满：上限 {} 帧", limit)
            }
            Self::MalformedManufacturerId { payload_len } => write!(
                f,
                "系统专属制造商标识不完整或非法：载荷仅 {} 字节",
                payload_len
            ),
            Self::NonRealtimeStatusInFrame {
                status,
                active_bytes,
            } => write!(
                f,
                "重组过程中遇到非实时状态字节 0x{:02X}，已中止当前 {} 字节未闭环报文",
                status, active_bytes
            ),
            Self::OrphanEndOfExclusive {
                block_index,
                sample_offset,
            } => write!(
                f,
                "在音频块 {} 采样偏移 {} 处收到孤立结束字节 0xF7",
                block_index, sample_offset
            ),
            Self::ActiveFrameTimedOut {
                reason_zh,
                elapsed_us,
                discarded_bytes,
            } => write!(
                f,
                "未闭环系统专属报文触发{}回收：耗时 {} 微秒，释放 {} 字节",
                reason_zh, elapsed_us, discarded_bytes
            ),
            Self::FingerprintMismatch {
                wanted_fnv64,
                actual_fnv64,
            } => write!(
                f,
                "报文六十四位指纹校验失败：目标 0x{:016X}，实际 0x{:016X}",
                wanted_fnv64, actual_fnv64
            ),
            Self::ChecksumMismatch {
                wanted_fnv32,
                actual_fnv32,
            } => write!(
                f,
                "报文三十二位校验和不一致：目标 0x{:08X}，实际 0x{:08X}",
                wanted_fnv32, actual_fnv32
            ),
        }
    }
}

impl std::error::Error for SysExSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SysExDiagnosticKind {
    NestedStartAbortedPrevious,
    InterruptedByStatusByte,
    OrphanEndOfExclusive,
    StrayDataByteIgnored,
    FrameSizeExceededAborted,
    BackpressureDroppedOldest,
    BackpressureRejectedIncoming,
    BackpressureAbortedActive,
    TimeoutReclaimedIdle,
    TimeoutReclaimedTotal,
    MalformedManufacturerDiscarded,
    BlockedManufacturerDiscarded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SysExDiagnostic {
    pub kind: SysExDiagnosticKind,
    pub block_index: u64,
    pub sample_offset: u32,
    pub timestamp_us: u64,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SysExFingerprint {
    pub fnv1a_64: u64,
    pub fnv1a_32: u32,
    pub payload_len: usize,
    pub framed_len: usize,
}

#[derive(Debug, Clone, Copy)]
struct Fnv1aIncremental {
    hash64: u64,
    hash32: u32,
}

impl Fnv1aIncremental {
    fn new() -> Self {
        Self {
            hash64: FNV1A_64_OFFSET_BASIS,
            hash32: FNV1A_32_OFFSET_BASIS,
        }
    }

    fn update_byte(&mut self, byte: u8) {
        self.hash64 ^= u64::from(byte);
        self.hash64 = self.hash64.wrapping_mul(FNV1A_64_PRIME);
        self.hash32 ^= u32::from(byte);
        self.hash32 = self.hash32.wrapping_mul(FNV1A_32_PRIME);
    }

    fn finish_64(&self) -> u64 {
        self.hash64
    }

    fn finish_32(&self) -> u32 {
        self.hash32
    }
}

pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hasher = Fnv1aIncremental::new();
    for &byte in bytes {
        hasher.update_byte(byte);
    }
    hasher.finish_64()
}

pub fn compute_fnv1a_32(bytes: &[u8]) -> u32 {
    let mut hasher = Fnv1aIncremental::new();
    for &byte in bytes {
        hasher.update_byte(byte);
    }
    hasher.finish_32()
}

pub fn verify_payload_fingerprint(
    frame: &ReassembledSysExFrame,
    wanted_fnv64: u64,
) -> Result<(), SysExSpecError> {
    let actual_fnv64 = compute_fnv1a_64(&frame.payload);
    if actual_fnv64 != wanted_fnv64 {
        return Err(SysExSpecError::FingerprintMismatch {
            wanted_fnv64,
            actual_fnv64,
        });
    }
    Ok(())
}

pub fn verify_payload_checksum(
    frame: &ReassembledSysExFrame,
    wanted_fnv32: u32,
) -> Result<(), SysExSpecError> {
    let actual_fnv32 = compute_fnv1a_32(&frame.payload);
    if actual_fnv32 != wanted_fnv32 {
        return Err(SysExSpecError::ChecksumMismatch {
            wanted_fnv32,
            actual_fnv32,
        });
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct ByteRingBuffer {
    storage: Vec<u8>,
    capacity: usize,
    read_pos: usize,
    write_pos: usize,
    len: usize,
    peak_len: usize,
}

impl ByteRingBuffer {
    pub fn new(capacity: usize) -> Result<Self, SysExSpecError> {
        if capacity == 0 {
            return Err(SysExSpecError::InvalidConfig(
                "字节环形缓冲区容量必须大于零".to_string(),
            ));
        }
        Ok(Self {
            storage: vec![0; capacity],
            capacity,
            read_pos: 0,
            write_pos: 0,
            len: 0,
            peak_len: 0,
        })
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn free_space(&self) -> usize {
        self.capacity.saturating_sub(self.len)
    }

    pub fn peak_len(&self) -> usize {
        self.peak_len
    }

    pub fn utilization_percent(&self) -> u8 {
        if self.capacity == 0 {
            return 100;
        }
        let pct = self.len.saturating_mul(100) / self.capacity;
        if pct > 100 { 100 } else { pct as u8 }
    }

    pub fn push_byte(&mut self, byte: u8) -> Result<(), SysExSpecError> {
        if self.len >= self.capacity {
            return Err(SysExSpecError::RingCapacityExhausted {
                required: 1,
                available: 0,
            });
        }
        self.storage[self.write_pos] = byte;
        self.write_pos = (self.write_pos + 1) % self.capacity;
        self.len += 1;
        if self.len > self.peak_len {
            self.peak_len = self.len;
        }
        Ok(())
    }

    pub fn pop_exact(&mut self, count: usize) -> Result<Vec<u8>, SysExSpecError> {
        if count > self.len {
            return Err(SysExSpecError::RingCapacityExhausted {
                required: count,
                available: self.len,
            });
        }
        let mut out = Vec::with_capacity(count);
        for _ in 0..count {
            out.push(self.storage[self.read_pos]);
            self.read_pos = (self.read_pos + 1) % self.capacity;
        }
        self.len -= count;
        Ok(out)
    }

    pub fn discard_head(&mut self, count: usize) -> usize {
        let actual = count.min(self.len);
        self.read_pos = (self.read_pos + actual) % self.capacity;
        self.len -= actual;
        actual
    }

    pub fn discard_tail(&mut self, count: usize) -> usize {
        let actual = count.min(self.len);
        if self.write_pos >= actual {
            self.write_pos -= actual;
        } else {
            self.write_pos = self.capacity - (actual - self.write_pos);
        }
        self.len -= actual;
        actual
    }

    pub fn copy_tail(&self, count: usize) -> Vec<u8> {
        let actual = count.min(self.len);
        let mut out = Vec::with_capacity(actual);
        let start = if self.write_pos >= actual {
            self.write_pos - actual
        } else {
            self.capacity - (actual - self.write_pos)
        };
        for offset in 0..actual {
            out.push(self.storage[(start + offset) % self.capacity]);
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioBlockChunk<'a> {
    pub block_index: u64,
    pub sample_offset: u32,
    pub timestamp_us: u64,
    pub bytes: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReassembledSysExFrame {
    pub sequence_id: u64,
    pub manufacturer: ManufacturerId,
    pub routing: RoutingDecision,
    pub payload: Vec<u8>,
    pub body_offset: usize,
    pub fingerprint: SysExFingerprint,
    pub start_block_index: u64,
    pub end_block_index: u64,
    pub started_at_us: u64,
    pub completed_at_us: u64,
    pub chunk_span_count: u32,
    pub interleaved_realtime_count: u32,
}

impl ReassembledSysExFrame {
    pub fn body(&self) -> &[u8] {
        if self.body_offset <= self.payload.len() {
            &self.payload[self.body_offset..]
        } else {
            &[]
        }
    }

    pub fn to_wire_bytes(&self) -> Vec<u8> {
        let mut wire = Vec::with_capacity(self.payload.len() + 2);
        wire.push(SYSEX_START);
        wire.extend_from_slice(&self.payload);
        wire.push(SYSEX_END);
        wire
    }

    pub fn verify_integrity(&self) -> Result<(), SysExSpecError> {
        verify_payload_fingerprint(self, self.fingerprint.fnv1a_64)?;
        verify_payload_checksum(self, self.fingerprint.fnv1a_32)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReclaimReport {
    pub reclaimed: bool,
    pub discarded_bytes: usize,
    pub elapsed_idle_us: u64,
    pub elapsed_total_us: u64,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkIngestSummary {
    pub bytes_processed: usize,
    pub frames_completed: usize,
    pub realtime_forwarded: usize,
    pub diagnostics_emitted: usize,
    pub pressure_level: PressureLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReassemblyTelemetry {
    pub total_bytes_ingested: u64,
    pub completed_frames: u64,
    pub realtime_passthrough_count: u64,
    pub aborted_frames: u64,
    pub timeout_reclaimed_frames: u64,
    pub timeout_reclaimed_bytes: u64,
    pub backpressure_events: u64,
    pub dropped_oldest_frames: u64,
    pub rejected_bytes: u64,
    pub orphan_eox_count: u64,
    pub stray_data_bytes: u64,
    pub blocked_manufacturer_frames: u64,
    pub malformed_manufacturer_frames: u64,
    pub peak_ring_bytes: usize,
    pub active_frame_bytes: usize,
    pub completed_queue_len: usize,
    pub pressure_level: PressureLevel,
}

#[derive(Debug, Clone)]
struct ActiveAssembly {
    payload_len: usize,
    hasher: Fnv1aIncremental,
    start_block_index: u64,
    last_block_index: u64,
    started_at_us: u64,
    last_chunk_at_us: u64,
    chunk_span_count: u32,
    interleaved_realtime_count: u32,
    dropped_due_to_overflow: bool,
}

#[derive(Debug, Clone)]
struct CompletedFrameMeta {
    sequence_id: u64,
    payload_len: usize,
    manufacturer: ManufacturerId,
    routing: RoutingDecision,
    body_offset: usize,
    fingerprint: SysExFingerprint,
    start_block_index: u64,
    end_block_index: u64,
    started_at_us: u64,
    completed_at_us: u64,
    chunk_span_count: u32,
    interleaved_realtime_count: u32,
}

#[derive(Debug, Clone)]
pub struct SysExChunkReassemblyBuffer {
    config: SysExBufferConfig,
    router: ManufacturerRouter,
    ring: ByteRingBuffer,
    active: Option<ActiveAssembly>,
    completed_meta: VecDeque<CompletedFrameMeta>,
    realtime_queue: VecDeque<RealtimePassthroughEvent>,
    diagnostics: VecDeque<SysExDiagnostic>,
    known_fingerprints: BTreeSet<u64>,
    next_sequence_id: u64,
    total_bytes_ingested: u64,
    completed_frames_total: u64,
    realtime_passthrough_count: u64,
    aborted_frames: u64,
    timeout_reclaimed_frames: u64,
    timeout_reclaimed_bytes: u64,
    backpressure_events: u64,
    dropped_oldest_frames: u64,
    rejected_bytes: u64,
    orphan_eox_count: u64,
    stray_data_bytes: u64,
    blocked_manufacturer_frames: u64,
    malformed_manufacturer_frames: u64,
}

impl SysExChunkReassemblyBuffer {
    pub fn new(
        config: SysExBufferConfig,
        router: ManufacturerRouter,
    ) -> Result<Self, SysExSpecError> {
        config.validate()?;
        let ring = ByteRingBuffer::new(config.ring_capacity_bytes)?;
        Ok(Self {
            config,
            router,
            ring,
            active: None,
            completed_meta: VecDeque::new(),
            realtime_queue: VecDeque::new(),
            diagnostics: VecDeque::new(),
            known_fingerprints: BTreeSet::new(),
            next_sequence_id: 1,
            total_bytes_ingested: 0,
            completed_frames_total: 0,
            realtime_passthrough_count: 0,
            aborted_frames: 0,
            timeout_reclaimed_frames: 0,
            timeout_reclaimed_bytes: 0,
            backpressure_events: 0,
            dropped_oldest_frames: 0,
            rejected_bytes: 0,
            orphan_eox_count: 0,
            stray_data_bytes: 0,
            blocked_manufacturer_frames: 0,
            malformed_manufacturer_frames: 0,
        })
    }

    pub fn config(&self) -> &SysExBufferConfig {
        &self.config
    }

    pub fn router_mut(&mut self) -> &mut ManufacturerRouter {
        &mut self.router
    }

    pub fn is_assembling(&self) -> bool {
        self.active.is_some()
    }

    pub fn register_known_fingerprint(&mut self, fnv1a_64: u64) -> bool {
        self.known_fingerprints.insert(fnv1a_64)
    }

    pub fn is_known_fingerprint(&self, fnv1a_64: u64) -> bool {
        self.known_fingerprints.contains(&fnv1a_64)
    }

    pub fn known_fingerprint_count(&self) -> usize {
        self.known_fingerprints.len()
    }

    pub fn pressure_level(&self) -> PressureLevel {
        if self.ring.free_space() == 0
            || self.completed_meta.len() >= self.config.max_completed_frames
        {
            return PressureLevel::Saturated;
        }
        if self.ring.utilization_percent() >= self.config.high_watermark_percent {
            return PressureLevel::HighWatermark;
        }
        PressureLevel::Normal
    }

    pub fn reap_expired(&mut self, now_us: u64) -> ReclaimReport {
        let Some(active) = &self.active else {
            return ReclaimReport {
                reclaimed: false,
                discarded_bytes: 0,
                elapsed_idle_us: 0,
                elapsed_total_us: 0,
                reason_zh: "当前无未闭环报文需要回收".to_string(),
            };
        };

        let elapsed_idle_us = now_us.saturating_sub(active.last_chunk_at_us);
        let elapsed_total_us = now_us.saturating_sub(active.started_at_us);
        let idle_expired = elapsed_idle_us >= self.config.idle_timeout_us;
        let total_expired = elapsed_total_us >= self.config.total_timeout_us;

        if !idle_expired && !total_expired {
            return ReclaimReport {
                reclaimed: false,
                discarded_bytes: 0,
                elapsed_idle_us,
                elapsed_total_us,
                reason_zh: "未闭环报文仍在有效时间窗口内".to_string(),
            };
        }

        let (kind, reason_zh, elapsed_us) = if idle_expired {
            (
                SysExDiagnosticKind::TimeoutReclaimedIdle,
                "分片空闲超时",
                elapsed_idle_us,
            )
        } else {
            (
                SysExDiagnosticKind::TimeoutReclaimedTotal,
                "总装帧超时",
                elapsed_total_us,
            )
        };

        let last_block_index = active.last_block_index;
        let discarded_bytes = self.abort_active_storage();
        self.timeout_reclaimed_frames += 1;
        self.timeout_reclaimed_bytes += discarded_bytes as u64;

        let err = SysExSpecError::ActiveFrameTimedOut {
            reason_zh,
            elapsed_us,
            discarded_bytes,
        };
        self.push_diagnostic(kind, last_block_index, 0, now_us, err.to_string());

        ReclaimReport {
            reclaimed: true,
            discarded_bytes,
            elapsed_idle_us,
            elapsed_total_us,
            reason_zh: err.to_string(),
        }
    }

    pub fn ingest_chunk(&mut self, chunk: AudioBlockChunk<'_>) -> ChunkIngestSummary {
        let diag_before = self.diagnostics.len();
        let completed_before = self.completed_frames_total;
        let realtime_before = self.realtime_passthrough_count;

        let _ = self.reap_expired(chunk.timestamp_us);

        if let Some(active) = &mut self.active
            && chunk.block_index != active.last_block_index
        {
            active.chunk_span_count = active.chunk_span_count.saturating_add(1);
            active.last_block_index = chunk.block_index;
        }

        for &byte in chunk.bytes {
            self.total_bytes_ingested += 1;
            if byte >= REALTIME_MIN {
                self.handle_realtime_byte(byte, chunk);
                continue;
            }
            if byte == SYSEX_START {
                self.handle_sysex_start(chunk);
                continue;
            }
            if byte == SYSEX_END {
                self.handle_sysex_end(chunk);
                continue;
            }
            if byte <= DATA_BYTE_MAX {
                self.handle_data_byte(byte, chunk);
            } else {
                self.handle_non_realtime_status(byte, chunk);
            }
        }

        ChunkIngestSummary {
            bytes_processed: chunk.bytes.len(),
            frames_completed: (self.completed_frames_total - completed_before) as usize,
            realtime_forwarded: (self.realtime_passthrough_count - realtime_before) as usize,
            diagnostics_emitted: self.diagnostics.len().saturating_sub(diag_before),
            pressure_level: self.pressure_level(),
        }
    }

    pub fn pop_completed_frame(&mut self) -> Option<ReassembledSysExFrame> {
        let meta = self.completed_meta.pop_front()?;
        let payload = match self.ring.pop_exact(meta.payload_len) {
            Ok(bytes) => bytes,
            Err(_) => return None,
        };
        Some(ReassembledSysExFrame {
            sequence_id: meta.sequence_id,
            manufacturer: meta.manufacturer,
            routing: meta.routing,
            payload,
            body_offset: meta.body_offset,
            fingerprint: meta.fingerprint,
            start_block_index: meta.start_block_index,
            end_block_index: meta.end_block_index,
            started_at_us: meta.started_at_us,
            completed_at_us: meta.completed_at_us,
            chunk_span_count: meta.chunk_span_count,
            interleaved_realtime_count: meta.interleaved_realtime_count,
        })
    }

    pub fn drain_realtime_events(&mut self) -> Vec<RealtimePassthroughEvent> {
        self.realtime_queue.drain(..).collect()
    }

    pub fn drain_diagnostics(&mut self) -> Vec<SysExDiagnostic> {
        self.diagnostics.drain(..).collect()
    }

    pub fn telemetry(&self) -> ReassemblyTelemetry {
        let active_frame_bytes = match &self.active {
            Some(active) => active.payload_len,
            None => 0,
        };
        ReassemblyTelemetry {
            total_bytes_ingested: self.total_bytes_ingested,
            completed_frames: self.completed_frames_total,
            realtime_passthrough_count: self.realtime_passthrough_count,
            aborted_frames: self.aborted_frames,
            timeout_reclaimed_frames: self.timeout_reclaimed_frames,
            timeout_reclaimed_bytes: self.timeout_reclaimed_bytes,
            backpressure_events: self.backpressure_events,
            dropped_oldest_frames: self.dropped_oldest_frames,
            rejected_bytes: self.rejected_bytes,
            orphan_eox_count: self.orphan_eox_count,
            stray_data_bytes: self.stray_data_bytes,
            blocked_manufacturer_frames: self.blocked_manufacturer_frames,
            malformed_manufacturer_frames: self.malformed_manufacturer_frames,
            peak_ring_bytes: self.ring.peak_len(),
            active_frame_bytes,
            completed_queue_len: self.completed_meta.len(),
            pressure_level: self.pressure_level(),
        }
    }

    fn handle_realtime_byte(&mut self, byte: u8, chunk: AudioBlockChunk<'_>) {
        let Some(kind) = RealtimeMessageKind::from_status_byte(byte) else {
            return;
        };
        let interleaved = if let Some(active) = &mut self.active {
            active.interleaved_realtime_count = active.interleaved_realtime_count.saturating_add(1);
            true
        } else {
            false
        };
        self.realtime_passthrough_count += 1;
        self.realtime_queue.push_back(RealtimePassthroughEvent {
            kind,
            raw_byte: byte,
            block_index: chunk.block_index,
            sample_offset: chunk.sample_offset,
            timestamp_us: chunk.timestamp_us,
            interleaved_in_sysex: interleaved,
        });
    }

    fn handle_sysex_start(&mut self, chunk: AudioBlockChunk<'_>) {
        if self.active.is_some() {
            let discarded = self.abort_active_storage();
            self.aborted_frames += 1;
            self.push_diagnostic(
                SysExDiagnosticKind::NestedStartAbortedPrevious,
                chunk.block_index,
                chunk.sample_offset,
                chunk.timestamp_us,
                format!(
                    "收到嵌套起始字节 0xF0，已中止并丢弃上一条未闭环报文的 {} 字节",
                    discarded
                ),
            );
        }
        self.active = Some(ActiveAssembly {
            payload_len: 0,
            hasher: Fnv1aIncremental::new(),
            start_block_index: chunk.block_index,
            last_block_index: chunk.block_index,
            started_at_us: chunk.timestamp_us,
            last_chunk_at_us: chunk.timestamp_us,
            chunk_span_count: 1,
            interleaved_realtime_count: 0,
            dropped_due_to_overflow: false,
        });
    }

    fn handle_data_byte(&mut self, byte: u8, chunk: AudioBlockChunk<'_>) {
        let Some(active_snapshot) = self
            .active
            .as_ref()
            .map(|a| (a.payload_len, a.dropped_due_to_overflow))
        else {
            self.stray_data_bytes += 1;
            self.push_diagnostic(
                SysExDiagnosticKind::StrayDataByteIgnored,
                chunk.block_index,
                chunk.sample_offset,
                chunk.timestamp_us,
                format!("忽略帧外游离数据字节 0x{:02X}", byte),
            );
            return;
        };

        let (current_len, already_overflowed) = active_snapshot;
        if already_overflowed {
            self.rejected_bytes += 1;
            return;
        }

        if current_len >= self.config.max_frame_bytes {
            let attempted = current_len + 1;
            let discarded = self.abort_active_storage();
            self.aborted_frames += 1;
            self.rejected_bytes += 1;
            let err = SysExSpecError::FrameSizeExceeded {
                limit: self.config.max_frame_bytes,
                attempted,
            };
            self.push_diagnostic(
                SysExDiagnosticKind::FrameSizeExceededAborted,
                chunk.block_index,
                chunk.sample_offset,
                chunk.timestamp_us,
                format!("{}，已释放 {} 字节", err, discarded),
            );
            return;
        }

        if !self.ensure_ring_byte_available(chunk) {
            return;
        }

        if self.ring.push_byte(byte).is_ok()
            && let Some(active) = &mut self.active
        {
            active.payload_len += 1;
            active.hasher.update_byte(byte);
            active.last_chunk_at_us = chunk.timestamp_us;
            active.last_block_index = chunk.block_index;
        }
    }

    fn handle_sysex_end(&mut self, chunk: AudioBlockChunk<'_>) {
        let Some(active) = self.active.take() else {
            self.orphan_eox_count += 1;
            let err = SysExSpecError::OrphanEndOfExclusive {
                block_index: chunk.block_index,
                sample_offset: chunk.sample_offset,
            };
            self.push_diagnostic(
                SysExDiagnosticKind::OrphanEndOfExclusive,
                chunk.block_index,
                chunk.sample_offset,
                chunk.timestamp_us,
                err.to_string(),
            );
            return;
        };

        if active.dropped_due_to_overflow {
            self.ring.discard_tail(active.payload_len);
            return;
        }

        let payload_copy = self.ring.copy_tail(active.payload_len);
        let parsed = ManufacturerId::parse_from_payload(&payload_copy);
        let (manufacturer, body_offset) = match parsed {
            Ok(pair) => pair,
            Err(err) => {
                self.ring.discard_tail(active.payload_len);
                self.malformed_manufacturer_frames += 1;
                self.push_diagnostic(
                    SysExDiagnosticKind::MalformedManufacturerDiscarded,
                    chunk.block_index,
                    chunk.sample_offset,
                    chunk.timestamp_us,
                    err.to_string(),
                );
                return;
            }
        };

        let routing = self.router.resolve(manufacturer);
        if routing == RoutingDecision::BlockedByPolicy {
            self.ring.discard_tail(active.payload_len);
            self.blocked_manufacturer_frames += 1;
            self.push_diagnostic(
                SysExDiagnosticKind::BlockedManufacturerDiscarded,
                chunk.block_index,
                chunk.sample_offset,
                chunk.timestamp_us,
                format!("制造商策略拦截并丢弃报文：{}", manufacturer.category_zh()),
            );
            return;
        }

        if !self.ensure_completed_slot_available(active.payload_len, chunk) {
            return;
        }

        let fingerprint = SysExFingerprint {
            fnv1a_64: active.hasher.finish_64(),
            fnv1a_32: active.hasher.finish_32(),
            payload_len: active.payload_len,
            framed_len: active.payload_len + 2,
        };

        let sequence_id = self.next_sequence_id;
        self.next_sequence_id += 1;
        self.completed_frames_total += 1;

        self.completed_meta.push_back(CompletedFrameMeta {
            sequence_id,
            payload_len: active.payload_len,
            manufacturer,
            routing,
            body_offset,
            fingerprint,
            start_block_index: active.start_block_index,
            end_block_index: chunk.block_index,
            started_at_us: active.started_at_us,
            completed_at_us: chunk.timestamp_us,
            chunk_span_count: active.chunk_span_count,
            interleaved_realtime_count: active.interleaved_realtime_count,
        });
    }

    fn handle_non_realtime_status(&mut self, status: u8, chunk: AudioBlockChunk<'_>) {
        if let Some(active) = &self.active {
            let active_bytes = active.payload_len;
            self.abort_active_storage();
            self.aborted_frames += 1;
            let err = SysExSpecError::NonRealtimeStatusInFrame {
                status,
                active_bytes,
            };
            self.push_diagnostic(
                SysExDiagnosticKind::InterruptedByStatusByte,
                chunk.block_index,
                chunk.sample_offset,
                chunk.timestamp_us,
                err.to_string(),
            );
        }
    }

    fn ensure_ring_byte_available(&mut self, chunk: AudioBlockChunk<'_>) -> bool {
        if self.ring.free_space() >= 1 {
            return true;
        }
        self.backpressure_events += 1;
        match self.config.backpressure_policy {
            BackpressurePolicy::DropOldestCompleted => {
                while self.ring.free_space() < 1 {
                    if let Some(oldest) = self.completed_meta.pop_front() {
                        let freed = self.ring.discard_head(oldest.payload_len);
                        self.dropped_oldest_frames += 1;
                        self.push_diagnostic(
                            SysExDiagnosticKind::BackpressureDroppedOldest,
                            chunk.block_index,
                            chunk.sample_offset,
                            chunk.timestamp_us,
                            format!(
                                "触发环形缓冲容量背压，已淘汰最早完成的序号 {} 报文并释放 {} 字节",
                                oldest.sequence_id, freed
                            ),
                        );
                    } else {
                        let discarded = self.abort_active_storage();
                        self.aborted_frames += 1;
                        self.rejected_bytes += 1;
                        self.push_diagnostic(
                            SysExDiagnosticKind::BackpressureAbortedActive,
                            chunk.block_index,
                            chunk.sample_offset,
                            chunk.timestamp_us,
                            format!(
                                "环形缓冲区已无已完成报文可淘汰，已中止当前活动报文并释放 {} 字节",
                                discarded
                            ),
                        );
                        return false;
                    }
                }
                true
            }
            BackpressurePolicy::RejectIncoming => {
                self.rejected_bytes += 1;
                if let Some(active) = &mut self.active {
                    active.dropped_due_to_overflow = true;
                }
                self.push_diagnostic(
                    SysExDiagnosticKind::BackpressureRejectedIncoming,
                    chunk.block_index,
                    chunk.sample_offset,
                    chunk.timestamp_us,
                    "环形缓冲区已满，按拒绝策略丢弃后续写入字节".to_string(),
                );
                false
            }
            BackpressurePolicy::AbortActiveFrame => {
                let discarded = self.abort_active_storage();
                self.aborted_frames += 1;
                self.rejected_bytes += 1;
                self.push_diagnostic(
                    SysExDiagnosticKind::BackpressureAbortedActive,
                    chunk.block_index,
                    chunk.sample_offset,
                    chunk.timestamp_us,
                    format!(
                        "环形缓冲区已满，按中止策略释放当前未闭环报文 {} 字节",
                        discarded
                    ),
                );
                false
            }
        }
    }

    fn ensure_completed_slot_available(
        &mut self,
        active_payload_len: usize,
        chunk: AudioBlockChunk<'_>,
    ) -> bool {
        if self.completed_meta.len() < self.config.max_completed_frames {
            return true;
        }
        self.backpressure_events += 1;
        match self.config.backpressure_policy {
            BackpressurePolicy::DropOldestCompleted => {
                if let Some(oldest) = self.completed_meta.pop_front() {
                    let freed = self.ring.discard_head(oldest.payload_len);
                    self.dropped_oldest_frames += 1;
                    self.push_diagnostic(
                        SysExDiagnosticKind::BackpressureDroppedOldest,
                        chunk.block_index,
                        chunk.sample_offset,
                        chunk.timestamp_us,
                        format!(
                            "已完成队列达到上限，已淘汰最早序号 {} 报文并释放 {} 字节",
                            oldest.sequence_id, freed
                        ),
                    );
                    true
                } else {
                    self.ring.discard_tail(active_payload_len);
                    false
                }
            }
            BackpressurePolicy::RejectIncoming => {
                self.ring.discard_tail(active_payload_len);
                self.rejected_bytes += active_payload_len as u64;
                let err = SysExSpecError::CompletedQueueFull {
                    limit: self.config.max_completed_frames,
                };
                self.push_diagnostic(
                    SysExDiagnosticKind::BackpressureRejectedIncoming,
                    chunk.block_index,
                    chunk.sample_offset,
                    chunk.timestamp_us,
                    err.to_string(),
                );
                false
            }
            BackpressurePolicy::AbortActiveFrame => {
                self.ring.discard_tail(active_payload_len);
                self.aborted_frames += 1;
                let err = SysExSpecError::CompletedQueueFull {
                    limit: self.config.max_completed_frames,
                };
                self.push_diagnostic(
                    SysExDiagnosticKind::BackpressureAbortedActive,
                    chunk.block_index,
                    chunk.sample_offset,
                    chunk.timestamp_us,
                    err.to_string(),
                );
                false
            }
        }
    }

    fn abort_active_storage(&mut self) -> usize {
        if let Some(active) = self.active.take() {
            self.ring.discard_tail(active.payload_len)
        } else {
            0
        }
    }

    fn push_diagnostic(
        &mut self,
        kind: SysExDiagnosticKind,
        block_index: u64,
        sample_offset: u32,
        timestamp_us: u64,
        detail: String,
    ) {
        self.diagnostics.push_back(SysExDiagnostic {
            kind,
            block_index,
            sample_offset,
            timestamp_us,
            detail,
        });
    }
}

#[cfg(test)]
mod tests;
