use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

const MIN_RING_CAPACITY_FRAMES: usize = 2;
const MAX_RING_CAPACITY_FRAMES: usize = 1 << 20;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_CHANNELS: u16 = 64;
const DEFAULT_CACHE_LINE_BYTES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RingBufferError {
    InvalidSampleRate {
        sample_rate_hz: u32,
        min_hz: u32,
        max_hz: u32,
    },
    InvalidChannelCount {
        channels: u16,
        max_channels: u16,
    },
    InvalidSampleByteWidth {
        bytes_per_sample: u16,
    },
    InvalidCapacityRequest {
        requested_frames: usize,
        min_frames: usize,
        max_frames: usize,
    },
    CapacityAlignmentOverflow {
        requested_frames: usize,
    },
    InvalidWatermarkThresholds {
        low_watermark: usize,
        low_recover: usize,
        high_recover: usize,
        high_watermark: usize,
        capacity_frames: usize,
    },
    NonMonotonicSequence {
        write_seq: u64,
        read_seq: u64,
    },
    SequenceSpanExceedsCapacity {
        span_frames: u64,
        capacity_frames: usize,
    },
    SequenceOverflow {
        base_seq: u64,
        delta: usize,
    },
    SliceCountExceedsCapacity {
        requested_frames: usize,
        capacity_frames: usize,
    },
    MisalignedInterleavedBuffer {
        sample_len: usize,
        channels: u16,
    },
    BufferOverrunRejected {
        requested_frames: usize,
        available_frames: usize,
    },
    InvalidCacheLineSize {
        cache_line_bytes: usize,
    },
}

impl fmt::Display for RingBufferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate {
                sample_rate_hz,
                min_hz,
                max_hz,
            } => write!(
                f,
                "采样率非法：当前值为 {} 赫兹，允许范围为 {} 至 {} 赫兹",
                sample_rate_hz, min_hz, max_hz
            ),
            Self::InvalidChannelCount {
                channels,
                max_channels,
            } => write!(
                f,
                "声道数非法：当前值为 {}，允许范围为 1 至 {}",
                channels, max_channels
            ),
            Self::InvalidSampleByteWidth { bytes_per_sample } => write!(
                f,
                "采样位宽非法：当前单采样字节数为 {}，仅支持 2、3、4 或 8 字节",
                bytes_per_sample
            ),
            Self::InvalidCapacityRequest {
                requested_frames,
                min_frames,
                max_frames,
            } => write!(
                f,
                "缓冲区请求容量非法：请求 {} 帧，允许范围为 {} 至 {} 帧",
                requested_frames, min_frames, max_frames
            ),
            Self::CapacityAlignmentOverflow { requested_frames } => write!(
                f,
                "缓冲区容量向上对齐到 2 的幂次时发生溢出：请求 {} 帧",
                requested_frames
            ),
            Self::InvalidWatermarkThresholds {
                low_watermark,
                low_recover,
                high_recover,
                high_watermark,
                capacity_frames,
            } => write!(
                f,
                "水位滞回阈值配置非法：低水位={}、低水位恢复={}、高水位恢复={}、高水位={}、容量={}",
                low_watermark, low_recover, high_recover, high_watermark, capacity_frames
            ),
            Self::NonMonotonicSequence {
                write_seq,
                read_seq,
            } => write!(
                f,
                "读写序号违背单调性契约：写序号 {} 小于读序号 {}",
                write_seq, read_seq
            ),
            Self::SequenceSpanExceedsCapacity {
                span_frames,
                capacity_frames,
            } => write!(
                f,
                "读写序号跨度超出环形容量：当前跨度 {} 帧大于容量 {} 帧",
                span_frames, capacity_frames
            ),
            Self::SequenceOverflow { base_seq, delta } => write!(
                f,
                "逻辑帧序号递增发生溢出：基址 {} 加上增量 {}",
                base_seq, delta
            ),
            Self::SliceCountExceedsCapacity {
                requested_frames,
                capacity_frames,
            } => write!(
                f,
                "切片拆分请求的帧数 {} 超出环形缓冲区容量 {}",
                requested_frames, capacity_frames
            ),
            Self::MisalignedInterleavedBuffer {
                sample_len,
                channels,
            } => write!(
                f,
                "交错采样切片长度未按声道对齐：采样数为 {}，声道数为 {}",
                sample_len, channels
            ),
            Self::BufferOverrunRejected {
                requested_frames,
                available_frames,
            } => write!(
                f,
                "缓冲区过载拒绝写入：请求写入 {} 帧，当前仅剩 {} 帧可写空间",
                requested_frames, available_frames
            ),
            Self::InvalidCacheLineSize { cache_line_bytes } => write!(
                f,
                "缓存行大小非法：当前值为 {} 字节，必须为大于等于 16 的 2 的幂次",
                cache_line_bytes
            ),
        }
    }
}

impl std::error::Error for RingBufferError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFrameLayout {
    sample_rate_hz: u32,
    channels: u16,
    bytes_per_sample: u16,
}

impl AudioFrameLayout {
    pub fn new(
        sample_rate_hz: u32,
        channels: u16,
        bytes_per_sample: u16,
    ) -> Result<Self, RingBufferError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(RingBufferError::InvalidSampleRate {
                sample_rate_hz,
                min_hz: MIN_SAMPLE_RATE_HZ,
                max_hz: MAX_SAMPLE_RATE_HZ,
            });
        }
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(RingBufferError::InvalidChannelCount {
                channels,
                max_channels: MAX_CHANNELS,
            });
        }
        if !matches!(bytes_per_sample, 2 | 3 | 4 | 8) {
            return Err(RingBufferError::InvalidSampleByteWidth { bytes_per_sample });
        }
        Ok(Self {
            sample_rate_hz,
            channels,
            bytes_per_sample,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }

    pub fn bytes_per_sample(&self) -> u16 {
        self.bytes_per_sample
    }

    pub fn bytes_per_frame(&self) -> usize {
        usize::from(self.channels) * usize::from(self.bytes_per_sample)
    }

    pub fn samples_for_frames(&self, frames: usize) -> usize {
        frames.saturating_mul(usize::from(self.channels))
    }

    pub fn duration_micros(&self, frames: usize) -> u64 {
        let frames_u128 = u128::try_from(frames).map_or(u128::MAX, |v| v);
        let rate_u128 = u128::from(self.sample_rate_hz);
        let micros = frames_u128.saturating_mul(1_000_000) / rate_u128;
        u64::try_from(micros).map_or(u64::MAX, |v| v)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SliceRange {
    pub start_frame: usize,
    pub frame_count: usize,
}

impl SliceRange {
    pub fn end_frame(&self) -> usize {
        self.start_frame + self.frame_count
    }

    pub fn sample_range(&self, channels: u16) -> (usize, usize) {
        let ch = usize::from(channels);
        let start = self.start_frame * ch;
        let end = self.end_frame() * ch;
        (start, end)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContiguousSlicePlan {
    pub first: SliceRange,
    pub second: Option<SliceRange>,
}

impl ContiguousSlicePlan {
    pub fn total_frames(&self) -> usize {
        self.first.frame_count + self.second.map_or(0, |seg| seg.frame_count)
    }

    pub fn is_wrapped(&self) -> bool {
        self.second.is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingCapacitySpec {
    requested_frames: usize,
    aligned_frames: usize,
    index_mask: usize,
}

impl RingCapacitySpec {
    pub fn from_requested_frames(requested_frames: usize) -> Result<Self, RingBufferError> {
        if requested_frames < MIN_RING_CAPACITY_FRAMES
            || requested_frames > MAX_RING_CAPACITY_FRAMES
        {
            return Err(RingBufferError::InvalidCapacityRequest {
                requested_frames,
                min_frames: MIN_RING_CAPACITY_FRAMES,
                max_frames: MAX_RING_CAPACITY_FRAMES,
            });
        }
        let aligned_frames = match requested_frames.checked_next_power_of_two() {
            Some(v) if v <= MAX_RING_CAPACITY_FRAMES => v,
            _ => {
                return Err(RingBufferError::CapacityAlignmentOverflow { requested_frames });
            }
        };
        Ok(Self {
            requested_frames,
            aligned_frames,
            index_mask: aligned_frames - 1,
        })
    }

    pub fn requested_frames(&self) -> usize {
        self.requested_frames
    }

    pub fn aligned_frames(&self) -> usize {
        self.aligned_frames
    }

    pub fn index_mask(&self) -> usize {
        self.index_mask
    }

    pub fn slot_index(&self, logical_seq: u64) -> usize {
        (logical_seq as usize) & self.index_mask
    }

    pub fn advance_seq(&self, base_seq: u64, delta: usize) -> Result<u64, RingBufferError> {
        let delta_u64 = u64::try_from(delta)
            .map_err(|_| RingBufferError::SequenceOverflow { base_seq, delta })?;
        base_seq
            .checked_add(delta_u64)
            .ok_or(RingBufferError::SequenceOverflow { base_seq, delta })
    }

    pub fn readable_frames(&self, write_seq: u64, read_seq: u64) -> Result<usize, RingBufferError> {
        if write_seq < read_seq {
            return Err(RingBufferError::NonMonotonicSequence {
                write_seq,
                read_seq,
            });
        }
        let span = write_seq - read_seq;
        let cap_u64 = u64::try_from(self.aligned_frames).map_or(u64::MAX, |v| v);
        if span > cap_u64 {
            return Err(RingBufferError::SequenceSpanExceedsCapacity {
                span_frames: span,
                capacity_frames: self.aligned_frames,
            });
        }
        usize::try_from(span).map_err(|_| RingBufferError::SequenceSpanExceedsCapacity {
            span_frames: span,
            capacity_frames: self.aligned_frames,
        })
    }

    pub fn writable_frames(&self, write_seq: u64, read_seq: u64) -> Result<usize, RingBufferError> {
        let readable = self.readable_frames(write_seq, read_seq)?;
        Ok(self.aligned_frames - readable)
    }

    pub fn plan_contiguous_slices(
        &self,
        start_seq: u64,
        frame_count: usize,
    ) -> Result<ContiguousSlicePlan, RingBufferError> {
        if frame_count > self.aligned_frames {
            return Err(RingBufferError::SliceCountExceedsCapacity {
                requested_frames: frame_count,
                capacity_frames: self.aligned_frames,
            });
        }
        let start_slot = self.slot_index(start_seq);
        if frame_count == 0 {
            return Ok(ContiguousSlicePlan {
                first: SliceRange {
                    start_frame: start_slot,
                    frame_count: 0,
                },
                second: None,
            });
        }
        let tail_room = self.aligned_frames - start_slot;
        if frame_count <= tail_room {
            Ok(ContiguousSlicePlan {
                first: SliceRange {
                    start_frame: start_slot,
                    frame_count,
                },
                second: None,
            })
        } else {
            let wrap_len = frame_count - tail_room;
            Ok(ContiguousSlicePlan {
                first: SliceRange {
                    start_frame: start_slot,
                    frame_count: tail_room,
                },
                second: Some(SliceRange {
                    start_frame: 0,
                    frame_count: wrap_len,
                }),
            })
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MemoryOrderKind {
    Relaxed,
    Acquire,
    Release,
    AcqRel,
    SeqCst,
}

impl MemoryOrderKind {
    pub fn satisfies_acquire(&self) -> bool {
        matches!(self, Self::Acquire | Self::AcqRel | Self::SeqCst)
    }

    pub fn satisfies_release(&self) -> bool {
        matches!(self, Self::Release | Self::AcqRel | Self::SeqCst)
    }

    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::Relaxed => "宽松序",
            Self::Acquire => "获取序",
            Self::Release => "释放序",
            Self::AcqRel => "获取释放序",
            Self::SeqCst => "顺序一致序",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadRole {
    Producer,
    Consumer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PointerTarget {
    WriteHead,
    ReadHead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpscAccessStep {
    LoadPointer {
        role: ThreadRole,
        target: PointerTarget,
        order: MemoryOrderKind,
    },
    WritePayload {
        role: ThreadRole,
        frame_count: usize,
    },
    ReadPayload {
        role: ThreadRole,
        frame_count: usize,
    },
    StorePointer {
        role: ThreadRole,
        target: PointerTarget,
        order: MemoryOrderKind,
        next_seq: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderingAuditReport {
    pub is_valid: bool,
    pub sync_edges_verified: usize,
    pub violations: Vec<String>,
}

pub struct MemoryOrderVerifier;

impl MemoryOrderVerifier {
    pub fn verify_sequence(steps: &[SpscAccessStep]) -> OrderingAuditReport {
        let mut violations = Vec::new();
        let mut sync_edges_verified = 0usize;
        let mut producer_payload_written = false;
        let mut producer_observed_read_acquire = false;
        let mut consumer_observed_write_acquire = false;
        let mut consumer_payload_read = false;

        for (idx, step) in steps.iter().enumerate() {
            let step_no = idx + 1;
            match *step {
                SpscAccessStep::LoadPointer {
                    role,
                    target,
                    order,
                } => match (role, target) {
                    (ThreadRole::Producer, PointerTarget::ReadHead) => {
                        if order.satisfies_acquire() {
                            producer_observed_read_acquire = true;
                        } else {
                            violations.push(format!(
                                "第 {} 步违规：生产者读取消费者读指针使用了{}，必须至少使用获取序",
                                step_no,
                                order.chinese_label()
                            ));
                        }
                    }
                    (ThreadRole::Consumer, PointerTarget::WriteHead) => {
                        if order.satisfies_acquire() {
                            consumer_observed_write_acquire = true;
                        } else {
                            violations.push(format!(
                                "第 {} 步违规：消费者读取生产者写指针使用了{}，必须至少使用获取序",
                                step_no,
                                order.chinese_label()
                            ));
                        }
                    }
                    (ThreadRole::Producer, PointerTarget::WriteHead)
                    | (ThreadRole::Consumer, PointerTarget::ReadHead) => {}
                },
                SpscAccessStep::WritePayload { role, frame_count } => {
                    if role != ThreadRole::Producer {
                        violations.push(format!(
                            "第 {} 步违规：消费者线程严禁写入音频载荷缓冲区（尝试写入 {} 帧）",
                            step_no, frame_count
                        ));
                    } else {
                        if !producer_observed_read_acquire {
                            violations.push(format!(
                                "第 {} 步违规：生产者在写入 {} 帧载荷前未先以获取序读取消费者读指针",
                                step_no, frame_count
                            ));
                        }
                        producer_payload_written = true;
                    }
                }
                SpscAccessStep::ReadPayload { role, frame_count } => {
                    if role != ThreadRole::Consumer {
                        violations.push(format!(
                            "第 {} 步违规：生产者线程不应执行消费端载荷读取（尝试读取 {} 帧）",
                            step_no, frame_count
                        ));
                    } else {
                        if !consumer_observed_write_acquire {
                            violations.push(format!(
                                "第 {} 步违规：消费者在读取 {} 帧载荷前未先以获取序读取生产者写指针",
                                step_no, frame_count
                            ));
                        }
                        consumer_payload_read = true;
                    }
                }
                SpscAccessStep::StorePointer {
                    role,
                    target,
                    order,
                    next_seq: _,
                } => match (role, target) {
                    (ThreadRole::Producer, PointerTarget::WriteHead) => {
                        if !order.satisfies_release() {
                            violations.push(format!(
                                "第 {} 步违规：生产者发布写指针使用了{}，必须至少使用释放序",
                                step_no,
                                order.chinese_label()
                            ));
                        } else if !producer_payload_written {
                            violations.push(format!(
                                "第 {} 步违规：生产者在未完成载荷写入前即发布写指针",
                                step_no
                            ));
                        } else {
                            sync_edges_verified += 1;
                            producer_payload_written = false;
                        }
                    }
                    (ThreadRole::Consumer, PointerTarget::ReadHead) => {
                        if !order.satisfies_release() {
                            violations.push(format!(
                                "第 {} 步违规：消费者发布读指针使用了{}，必须至少使用释放序",
                                step_no,
                                order.chinese_label()
                            ));
                        } else if !consumer_payload_read {
                            violations.push(format!(
                                "第 {} 步违规：消费者在未完成载荷读取前即推进读指针",
                                step_no
                            ));
                        } else {
                            sync_edges_verified += 1;
                            consumer_payload_read = false;
                        }
                    }
                    (ThreadRole::Producer, PointerTarget::ReadHead) => {
                        violations.push(format!(
                            "第 {} 步违规：无锁 SPSC 模式下生产者越权写入消费者读指针",
                            step_no
                        ));
                    }
                    (ThreadRole::Consumer, PointerTarget::WriteHead) => {
                        violations.push(format!(
                            "第 {} 步违规：无锁 SPSC 模式下消费者越权写入生产者写指针",
                            step_no
                        ));
                    }
                },
            }
        }

        OrderingAuditReport {
            is_valid: violations.is_empty(),
            sync_edges_verified,
            violations,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheLineIsolationSpec {
    cache_line_bytes: usize,
    write_head_offset: usize,
    read_head_offset: usize,
}

impl CacheLineIsolationSpec {
    pub fn new(
        cache_line_bytes: usize,
        write_head_offset: usize,
        read_head_offset: usize,
    ) -> Result<Self, RingBufferError> {
        if cache_line_bytes < 16 || !cache_line_bytes.is_power_of_two() {
            return Err(RingBufferError::InvalidCacheLineSize { cache_line_bytes });
        }
        Ok(Self {
            cache_line_bytes,
            write_head_offset,
            read_head_offset,
        })
    }

    pub fn default_isolated() -> Self {
        Self {
            cache_line_bytes: DEFAULT_CACHE_LINE_BYTES,
            write_head_offset: 0,
            read_head_offset: DEFAULT_CACHE_LINE_BYTES,
        }
    }

    pub fn avoids_false_sharing(&self) -> bool {
        (self.write_head_offset / self.cache_line_bytes)
            != (self.read_head_offset / self.cache_line_bytes)
    }

    pub fn cache_line_bytes(&self) -> usize {
        self.cache_line_bytes
    }
}

#[repr(align(64))]
#[derive(Debug)]
struct CacheAlignedAtomicU64 {
    value: AtomicU64,
}

impl CacheAlignedAtomicU64 {
    fn new(initial: u64) -> Self {
        Self {
            value: AtomicU64::new(initial),
        }
    }
}

#[derive(Debug)]
pub struct AtomicSpscCursor {
    write_head: CacheAlignedAtomicU64,
    read_head: CacheAlignedAtomicU64,
}

impl AtomicSpscCursor {
    pub fn new(initial_seq: u64) -> Self {
        Self {
            write_head: CacheAlignedAtomicU64::new(initial_seq),
            read_head: CacheAlignedAtomicU64::new(initial_seq),
        }
    }

    pub fn producer_load_write(&self) -> u64 {
        self.write_head.value.load(Ordering::Relaxed)
    }

    pub fn producer_load_read(&self) -> u64 {
        self.read_head.value.load(Ordering::Acquire)
    }

    pub fn producer_publish_write(&self, next_write: u64) {
        self.write_head.value.store(next_write, Ordering::Release);
    }

    pub fn consumer_load_read(&self) -> u64 {
        self.read_head.value.load(Ordering::Relaxed)
    }

    pub fn consumer_load_write(&self) -> u64 {
        self.write_head.value.load(Ordering::Acquire)
    }

    pub fn consumer_publish_read(&self, next_read: u64) {
        self.read_head.value.store(next_read, Ordering::Release);
    }

    pub fn advance_read_for_overrun_drop(&self, next_read: u64) {
        self.read_head.value.store(next_read, Ordering::Release);
    }

    pub fn snapshot_heads(&self) -> (u64, u64) {
        let w = self.write_head.value.load(Ordering::Acquire);
        let r = self.read_head.value.load(Ordering::Acquire);
        (w, r)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WatermarkZone {
    UnderrunAlert,
    Nominal,
    OverrunAlert,
}

impl WatermarkZone {
    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::UnderrunAlert => "低水位欠载预警",
            Self::Nominal => "正常稳定区间",
            Self::OverrunAlert => "高水位过载预警",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatermarkConfig {
    low_watermark_frames: usize,
    low_recover_frames: usize,
    high_recover_frames: usize,
    high_watermark_frames: usize,
    capacity_frames: usize,
}

impl WatermarkConfig {
    pub fn new(
        low_watermark_frames: usize,
        low_recover_frames: usize,
        high_recover_frames: usize,
        high_watermark_frames: usize,
        capacity_frames: usize,
    ) -> Result<Self, RingBufferError> {
        let valid = low_watermark_frames <= low_recover_frames
            && low_recover_frames <= high_recover_frames
            && high_recover_frames <= high_watermark_frames
            && low_recover_frames < high_watermark_frames
            && high_watermark_frames <= capacity_frames;
        if !valid {
            return Err(RingBufferError::InvalidWatermarkThresholds {
                low_watermark: low_watermark_frames,
                low_recover: low_recover_frames,
                high_recover: high_recover_frames,
                high_watermark: high_watermark_frames,
                capacity_frames,
            });
        }
        Ok(Self {
            low_watermark_frames,
            low_recover_frames,
            high_recover_frames,
            high_watermark_frames,
            capacity_frames,
        })
    }

    pub fn low_watermark_frames(&self) -> usize {
        self.low_watermark_frames
    }

    pub fn low_recover_frames(&self) -> usize {
        self.low_recover_frames
    }

    pub fn high_recover_frames(&self) -> usize {
        self.high_recover_frames
    }

    pub fn high_watermark_frames(&self) -> usize {
        self.high_watermark_frames
    }

    pub fn evaluate_transition(
        &self,
        current: WatermarkZone,
        occupied_frames: usize,
    ) -> WatermarkZone {
        match current {
            WatermarkZone::Nominal => {
                if occupied_frames <= self.low_watermark_frames {
                    WatermarkZone::UnderrunAlert
                } else if occupied_frames >= self.high_watermark_frames {
                    WatermarkZone::OverrunAlert
                } else {
                    WatermarkZone::Nominal
                }
            }
            WatermarkZone::UnderrunAlert => {
                if occupied_frames >= self.high_watermark_frames {
                    WatermarkZone::OverrunAlert
                } else if occupied_frames >= self.low_recover_frames {
                    WatermarkZone::Nominal
                } else {
                    WatermarkZone::UnderrunAlert
                }
            }
            WatermarkZone::OverrunAlert => {
                if occupied_frames <= self.low_watermark_frames {
                    WatermarkZone::UnderrunAlert
                } else if occupied_frames <= self.high_recover_frames {
                    WatermarkZone::Nominal
                } else {
                    WatermarkZone::OverrunAlert
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnderrunPolicy {
    SilenceFill,
    HoldLastFrameFade,
    PartialReadOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverrunPolicy {
    RejectIncoming,
    DropOldestKeepNewest,
    TruncateIncoming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticAlert {
    LowWatermarkActive,
    HighWatermarkActive,
    UnderrunOccurred,
    OverrunOccurred,
}

impl DiagnosticAlert {
    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::LowWatermarkActive => "当前处于低水位欠载预警",
            Self::HighWatermarkActive => "当前处于高水位过载预警",
            Self::UnderrunOccurred => "历史发生过欠载静音或不足读取",
            Self::OverrunOccurred => "历史发生过过载丢帧或背压截断",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PushOutcome {
    pub written_frames: usize,
    pub dropped_oldest_frames: usize,
    pub truncated_incoming_frames: usize,
    pub wrap_split: bool,
    pub watermark_zone: WatermarkZone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopOutcome {
    pub read_frames: usize,
    pub padded_frames: usize,
    pub wrap_split: bool,
    pub watermark_zone: WatermarkZone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelemetrySnapshot {
    pub capacity_frames: usize,
    pub occupied_frames: usize,
    pub free_frames: usize,
    pub fill_ratio_bps: u16,
    pub peak_occupied_frames: usize,
    pub min_occupied_frames: usize,
    pub watermark_zone: WatermarkZone,
    pub total_written_frames: u64,
    pub total_read_frames: u64,
    pub underrun_events: u64,
    pub underrun_padded_frames: u64,
    pub overrun_events: u64,
    pub overrun_dropped_frames: u64,
    pub wrap_split_count: u64,
    pub zone_transitions: BTreeMap<WatermarkZone, u64>,
    pub active_alerts: BTreeSet<DiagnosticAlert>,
}

impl TelemetrySnapshot {
    pub fn format_chinese_summary(&self) -> String {
        let alert_text = if self.active_alerts.is_empty() {
            String::from("无活跃告警")
        } else {
            let labels: Vec<&'static str> = self
                .active_alerts
                .iter()
                .map(DiagnosticAlert::chinese_label)
                .collect();
            labels.join("；")
        };
        format!(
            "环形帧缓冲区遥测：占用 {}/{} 帧（万分比 {}），水位状态={}，累计写入 {} 帧，累计读取 {} 帧，欠载 {} 次（填充 {} 帧），过载 {} 次（丢弃 {} 帧），环绕拆分 {} 次，告警：{}",
            self.occupied_frames,
            self.capacity_frames,
            self.fill_ratio_bps,
            self.watermark_zone.chinese_label(),
            self.total_written_frames,
            self.total_read_frames,
            self.underrun_events,
            self.underrun_padded_frames,
            self.overrun_events,
            self.overrun_dropped_frames,
            self.wrap_split_count,
            alert_text
        )
    }
}

#[derive(Debug)]
pub struct SpscAudioFrameRingSpec {
    layout: AudioFrameLayout,
    capacity: RingCapacitySpec,
    watermark: WatermarkConfig,
    underrun_policy: UnderrunPolicy,
    overrun_policy: OverrunPolicy,
    cache_isolation: CacheLineIsolationSpec,
    cursor: AtomicSpscCursor,
    samples: Vec<f32>,
    last_frame: Vec<f32>,
    current_zone: WatermarkZone,
    peak_occupied_frames: usize,
    min_occupied_frames: usize,
    total_written_frames: u64,
    total_read_frames: u64,
    underrun_events: u64,
    underrun_padded_frames: u64,
    overrun_events: u64,
    overrun_dropped_frames: u64,
    wrap_split_count: u64,
    zone_transitions: BTreeMap<WatermarkZone, u64>,
    active_alerts: BTreeSet<DiagnosticAlert>,
}

impl SpscAudioFrameRingSpec {
    pub fn new(
        layout: AudioFrameLayout,
        capacity: RingCapacitySpec,
        watermark: WatermarkConfig,
        underrun_policy: UnderrunPolicy,
        overrun_policy: OverrunPolicy,
    ) -> Result<Self, RingBufferError> {
        if watermark.capacity_frames != capacity.aligned_frames() {
            return Err(RingBufferError::InvalidWatermarkThresholds {
                low_watermark: watermark.low_watermark_frames,
                low_recover: watermark.low_recover_frames,
                high_recover: watermark.high_recover_frames,
                high_watermark: watermark.high_watermark_frames,
                capacity_frames: capacity.aligned_frames(),
            });
        }
        let total_samples = layout.samples_for_frames(capacity.aligned_frames());
        let initial_zone = watermark.evaluate_transition(WatermarkZone::Nominal, 0);
        let mut active_alerts = BTreeSet::new();
        if initial_zone == WatermarkZone::UnderrunAlert {
            active_alerts.insert(DiagnosticAlert::LowWatermarkActive);
        }
        let mut zone_transitions = BTreeMap::new();
        zone_transitions.insert(initial_zone, 1);

        Ok(Self {
            layout,
            capacity,
            watermark,
            underrun_policy,
            overrun_policy,
            cache_isolation: CacheLineIsolationSpec::default_isolated(),
            cursor: AtomicSpscCursor::new(0),
            samples: vec![0.0_f32; total_samples],
            last_frame: vec![0.0_f32; usize::from(layout.channels())],
            current_zone: initial_zone,
            peak_occupied_frames: 0,
            min_occupied_frames: 0,
            total_written_frames: 0,
            total_read_frames: 0,
            underrun_events: 0,
            underrun_padded_frames: 0,
            overrun_events: 0,
            overrun_dropped_frames: 0,
            wrap_split_count: 0,
            zone_transitions,
            active_alerts,
        })
    }

    pub fn layout(&self) -> AudioFrameLayout {
        self.layout
    }

    pub fn capacity(&self) -> RingCapacitySpec {
        self.capacity
    }

    pub fn watermark(&self) -> WatermarkConfig {
        self.watermark
    }

    pub fn cache_isolation(&self) -> CacheLineIsolationSpec {
        self.cache_isolation
    }

    pub fn push_frame_block(
        &mut self,
        interleaved_samples: &[f32],
    ) -> Result<PushOutcome, RingBufferError> {
        let ch = usize::from(self.layout.channels());
        if interleaved_samples.len() % ch != 0 {
            return Err(RingBufferError::MisalignedInterleavedBuffer {
                sample_len: interleaved_samples.len(),
                channels: self.layout.channels(),
            });
        }
        let incoming_frames = interleaved_samples.len() / ch;
        let write_seq = self.cursor.producer_load_write();
        let mut read_seq = self.cursor.producer_load_read();
        let available = self.capacity.writable_frames(write_seq, read_seq)?;

        let mut dropped_oldest_frames = 0usize;
        let mut truncated_incoming_frames = 0usize;
        let mut src_frame_offset = 0usize;
        let frames_to_write;

        if incoming_frames <= available {
            frames_to_write = incoming_frames;
        } else {
            self.overrun_events += 1;
            self.active_alerts.insert(DiagnosticAlert::OverrunOccurred);
            match self.overrun_policy {
                OverrunPolicy::RejectIncoming => {
                    return Err(RingBufferError::BufferOverrunRejected {
                        requested_frames: incoming_frames,
                        available_frames: available,
                    });
                }
                OverrunPolicy::TruncateIncoming => {
                    frames_to_write = available;
                    truncated_incoming_frames = incoming_frames - available;
                }
                OverrunPolicy::DropOldestKeepNewest => {
                    let cap = self.capacity.aligned_frames();
                    if incoming_frames >= cap {
                        let currently_occupied =
                            self.capacity.readable_frames(write_seq, read_seq)?;
                        let skip_incoming = incoming_frames - cap;
                        dropped_oldest_frames = currently_occupied + skip_incoming;
                        read_seq = write_seq;
                        self.cursor.advance_read_for_overrun_drop(read_seq);
                        src_frame_offset = skip_incoming;
                        frames_to_write = cap;
                    } else {
                        let need_drop = incoming_frames - available;
                        dropped_oldest_frames = need_drop;
                        read_seq = self.capacity.advance_seq(read_seq, need_drop)?;
                        self.cursor.advance_read_for_overrun_drop(read_seq);
                        frames_to_write = incoming_frames;
                    }
                    self.overrun_dropped_frames +=
                        u64::try_from(dropped_oldest_frames).map_or(u64::MAX, |v| v);
                }
            }
        }

        let plan = self
            .capacity
            .plan_contiguous_slices(write_seq, frames_to_write)?;
        let src_start_sample = src_frame_offset * ch;

        if plan.first.frame_count > 0 {
            let (dst_start, dst_end) = plan.first.sample_range(self.layout.channels());
            let first_samples = plan.first.frame_count * ch;
            self.samples[dst_start..dst_end].copy_from_slice(
                &interleaved_samples[src_start_sample..src_start_sample + first_samples],
            );
        }
        if let Some(second) = plan.second {
            let (dst_start, dst_end) = second.sample_range(self.layout.channels());
            let first_samples = plan.first.frame_count * ch;
            let second_samples = second.frame_count * ch;
            let offset = src_start_sample + first_samples;
            self.samples[dst_start..dst_end]
                .copy_from_slice(&interleaved_samples[offset..offset + second_samples]);
        }

        let next_write = self.capacity.advance_seq(write_seq, frames_to_write)?;
        self.cursor.producer_publish_write(next_write);
        self.total_written_frames += u64::try_from(frames_to_write).map_or(u64::MAX, |v| v);
        if plan.is_wrapped() {
            self.wrap_split_count += 1;
        }

        let occupied = self.capacity.readable_frames(next_write, read_seq)?;
        self.refresh_watermark_and_bounds(occupied);

        Ok(PushOutcome {
            written_frames: frames_to_write,
            dropped_oldest_frames,
            truncated_incoming_frames,
            wrap_split: plan.is_wrapped(),
            watermark_zone: self.current_zone,
        })
    }

    pub fn pop_frame_block(
        &mut self,
        out_interleaved: &mut [f32],
    ) -> Result<PopOutcome, RingBufferError> {
        let ch = usize::from(self.layout.channels());
        if out_interleaved.len() % ch != 0 {
            return Err(RingBufferError::MisalignedInterleavedBuffer {
                sample_len: out_interleaved.len(),
                channels: self.layout.channels(),
            });
        }
        let requested_frames = out_interleaved.len() / ch;
        let read_seq = self.cursor.consumer_load_read();
        let write_seq = self.cursor.consumer_load_write();
        let available = self.capacity.readable_frames(write_seq, read_seq)?;

        let frames_to_read = requested_frames.min(available);
        let plan = self
            .capacity
            .plan_contiguous_slices(read_seq, frames_to_read)?;

        if plan.first.frame_count > 0 {
            let (src_start, src_end) = plan.first.sample_range(self.layout.channels());
            let first_samples = plan.first.frame_count * ch;
            out_interleaved[0..first_samples].copy_from_slice(&self.samples[src_start..src_end]);
        }
        if let Some(second) = plan.second {
            let (src_start, src_end) = second.sample_range(self.layout.channels());
            let first_samples = plan.first.frame_count * ch;
            let second_samples = second.frame_count * ch;
            out_interleaved[first_samples..first_samples + second_samples]
                .copy_from_slice(&self.samples[src_start..src_end]);
        }

        if frames_to_read > 0 {
            let last_start = (frames_to_read - 1) * ch;
            self.last_frame
                .copy_from_slice(&out_interleaved[last_start..last_start + ch]);
        }

        let mut padded_frames = 0usize;
        if frames_to_read < requested_frames {
            let shortfall = requested_frames - frames_to_read;
            self.underrun_events += 1;
            self.active_alerts.insert(DiagnosticAlert::UnderrunOccurred);
            match self.underrun_policy {
                UnderrunPolicy::SilenceFill => {
                    let start_sample = frames_to_read * ch;
                    out_interleaved[start_sample..].fill(0.0_f32);
                    padded_frames = shortfall;
                }
                UnderrunPolicy::HoldLastFrameFade => {
                    let denom = (shortfall + 1) as f32;
                    for step in 0..shortfall {
                        let gain = (shortfall - step) as f32 / denom;
                        let dst_start = (frames_to_read + step) * ch;
                        for c in 0..ch {
                            out_interleaved[dst_start + c] = self.last_frame[c] * gain;
                        }
                    }
                    padded_frames = shortfall;
                }
                UnderrunPolicy::PartialReadOnly => {
                    padded_frames = 0;
                }
            }
            self.underrun_padded_frames += u64::try_from(padded_frames).map_or(u64::MAX, |v| v);
        }

        let next_read = self.capacity.advance_seq(read_seq, frames_to_read)?;
        self.cursor.consumer_publish_read(next_read);
        self.total_read_frames += u64::try_from(frames_to_read).map_or(u64::MAX, |v| v);
        if plan.is_wrapped() {
            self.wrap_split_count += 1;
        }

        let occupied = self.capacity.readable_frames(write_seq, next_read)?;
        self.refresh_watermark_and_bounds(occupied);

        Ok(PopOutcome {
            read_frames: frames_to_read,
            padded_frames,
            wrap_split: plan.is_wrapped(),
            watermark_zone: self.current_zone,
        })
    }

    pub fn telemetry_snapshot(&self) -> Result<TelemetrySnapshot, RingBufferError> {
        let (write_seq, read_seq) = self.cursor.snapshot_heads();
        let occupied = self.capacity.readable_frames(write_seq, read_seq)?;
        let cap = self.capacity.aligned_frames();
        let free = cap - occupied;
        let fill_ratio_bps = u16::try_from((occupied * 10_000) / cap).map_or(10_000, |v| v);
        Ok(TelemetrySnapshot {
            capacity_frames: cap,
            occupied_frames: occupied,
            free_frames: free,
            fill_ratio_bps,
            peak_occupied_frames: self.peak_occupied_frames,
            min_occupied_frames: self.min_occupied_frames,
            watermark_zone: self.current_zone,
            total_written_frames: self.total_written_frames,
            total_read_frames: self.total_read_frames,
            underrun_events: self.underrun_events,
            underrun_padded_frames: self.underrun_padded_frames,
            overrun_events: self.overrun_events,
            overrun_dropped_frames: self.overrun_dropped_frames,
            wrap_split_count: self.wrap_split_count,
            zone_transitions: self.zone_transitions.clone(),
            active_alerts: self.active_alerts.clone(),
        })
    }

    fn refresh_watermark_and_bounds(&mut self, occupied_frames: usize) {
        if occupied_frames > self.peak_occupied_frames {
            self.peak_occupied_frames = occupied_frames;
        }
        if occupied_frames < self.min_occupied_frames {
            self.min_occupied_frames = occupied_frames;
        }
        let next_zone = self
            .watermark
            .evaluate_transition(self.current_zone, occupied_frames);
        if next_zone != self.current_zone {
            self.current_zone = next_zone;
            let counter = self.zone_transitions.entry(next_zone).or_insert(0);
            *counter += 1;
        }
        self.active_alerts
            .remove(&DiagnosticAlert::LowWatermarkActive);
        self.active_alerts
            .remove(&DiagnosticAlert::HighWatermarkActive);
        match self.current_zone {
            WatermarkZone::UnderrunAlert => {
                self.active_alerts
                    .insert(DiagnosticAlert::LowWatermarkActive);
            }
            WatermarkZone::OverrunAlert => {
                self.active_alerts
                    .insert(DiagnosticAlert::HighWatermarkActive);
            }
            WatermarkZone::Nominal => {}
        }
    }
}

#[cfg(test)]
mod tests;
