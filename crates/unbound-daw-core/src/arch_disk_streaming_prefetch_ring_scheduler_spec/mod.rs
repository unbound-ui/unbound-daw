use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHUNK_FRAMES: u64 = 256;
const MAX_CHUNK_FRAMES: u64 = 1_048_576;
const MIN_RING_SLOTS: usize = 4;
const MAX_RING_SLOTS: usize = 1024;
const MAX_COALESCE_CHUNKS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StreamTrackId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AudioFileHandleId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StorageMediaClass {
    NvmeSsd,
    SataSsd,
    HddMechanical,
    NetworkNas,
}

impl StorageMediaClass {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NvmeSsd => "NVMe 固态硬盘",
            Self::SataSsd => "SATA 固态硬盘",
            Self::HddMechanical => "机械硬盘",
            Self::NetworkNas => "网络存储 NAS",
        }
    }

    pub fn seek_penalty_weight(self) -> u32 {
        match self {
            Self::NvmeSsd => 1,
            Self::SataSsd => 2,
            Self::HddMechanical => 8,
            Self::NetworkNas => 6,
        }
    }

    pub fn recommended_coalesce_limit(self) -> usize {
        match self {
            Self::NvmeSsd => 2,
            Self::SataSsd => 4,
            Self::HddMechanical => 8,
            Self::NetworkNas => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlaybackDirection {
    Forward,
    Reverse,
}

impl PlaybackDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Forward => "正向播放",
            Self::Reverse => "倒放审听",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackPriorityClass {
    CriticalActive,
    ArmedVoice,
    CueLoopTarget,
    BackgroundPreload,
    MutedSuspended,
}

impl TrackPriorityClass {
    pub fn base_weight(self) -> u32 {
        match self {
            Self::CriticalActive => 400,
            Self::ArmedVoice => 300,
            Self::CueLoopTarget => 220,
            Self::BackgroundPreload => 100,
            Self::MutedSuspended => 0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CriticalActive => "核心实时播放轨",
            Self::ArmedVoice => "待触发预备轨",
            Self::CueLoopTarget => "循环定位预热轨",
            Self::BackgroundPreload => "后台预加载轨",
            Self::MutedSuspended => "静音挂起轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RingWatermarkLevel {
    UnderrunRisk,
    CriticalLow,
    Normal,
    Saturated,
}

impl RingWatermarkLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UnderrunRisk => "欠载风险（空环）",
            Self::CriticalLow => "低水位告警",
            Self::Normal => "健康水位",
            Self::Saturated => "高水位饱和",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PrefetchUrgency {
    BackgroundPreload,
    NormalPrefetch,
    LoopBoundaryPrewarm,
    SeekImmediate,
    EmergencyUnderrun,
}

impl PrefetchUrgency {
    pub fn weight(self) -> u32 {
        match self {
            Self::EmergencyUnderrun => 10_000,
            Self::SeekImmediate => 6_000,
            Self::LoopBoundaryPrewarm => 4_500,
            Self::NormalPrefetch => 2_000,
            Self::BackgroundPreload => 500,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EmergencyUnderrun => "紧急防欠载",
            Self::SeekImmediate => "跳转冷启动直读",
            Self::LoopBoundaryPrewarm => "循环边界预热",
            Self::NormalPrefetch => "常规顺序预读",
            Self::BackgroundPreload => "后台低优预读",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopFrameRange {
    pub start_frame: u64,
    pub end_frame: u64,
}

impl LoopFrameRange {
    pub fn validate(self, file_total_frames: u64) -> Result<(), StreamingSpecError> {
        if self.end_frame <= self.start_frame {
            return Err(StreamingSpecError::InvalidLoopRange {
                start_frame: self.start_frame,
                end_frame: self.end_frame,
                file_total_frames,
            });
        }
        if self.end_frame > file_total_frames {
            return Err(StreamingSpecError::InvalidLoopRange {
                start_frame: self.start_frame,
                end_frame: self.end_frame,
                file_total_frames,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskStreamingConfig {
    pub sample_rate_hz: u32,
    pub bytes_per_sample: u32,
    pub chunk_frames: u64,
    pub ring_slot_count: usize,
    pub low_watermark_slots: usize,
    pub high_watermark_slots: usize,
    pub prefetch_lead_chunks: usize,
    pub max_inflight_io_ops: usize,
    pub io_bandwidth_budget_bytes_per_tick: u64,
    pub max_total_memory_bytes: u64,
    pub starvation_aging_ticks: u64,
    pub max_coalesce_chunks: usize,
    pub max_io_retries: u8,
    pub media_class: StorageMediaClass,
}

impl DiskStreamingConfig {
    pub fn validate(&self) -> Result<(), StreamingSpecError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(StreamingSpecError::InvalidConfig {
                detail: format!(
                    "采样率 {} Hz 超出允许范围（{}..={} Hz）",
                    self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                ),
            });
        }
        if self.bytes_per_sample == 0 || self.bytes_per_sample > 8 {
            return Err(StreamingSpecError::InvalidConfig {
                detail: format!(
                    "单采样字节数 {} 非法，必须位于 1..=8 字节之间",
                    self.bytes_per_sample
                ),
            });
        }
        if self.chunk_frames < MIN_CHUNK_FRAMES
            || self.chunk_frames > MAX_CHUNK_FRAMES
            || !self.chunk_frames.is_power_of_two()
        {
            return Err(StreamingSpecError::InvalidConfig {
                detail: format!(
                    "分块帧数 {} 非法，必须为 2 的整数次幂且位于 {}..={} 帧之间",
                    self.chunk_frames, MIN_CHUNK_FRAMES, MAX_CHUNK_FRAMES
                ),
            });
        }
        if self.ring_slot_count < MIN_RING_SLOTS
            || self.ring_slot_count > MAX_RING_SLOTS
            || !self.ring_slot_count.is_power_of_two()
        {
            return Err(StreamingSpecError::InvalidConfig {
                detail: format!(
                    "环形缓存槽位数 {} 非法，必须为 2 的整数次幂且位于 {}..={} 之间",
                    self.ring_slot_count, MIN_RING_SLOTS, MAX_RING_SLOTS
                ),
            });
        }
        if self.low_watermark_slots == 0
            || self.low_watermark_slots >= self.high_watermark_slots
            || self.high_watermark_slots > self.ring_slot_count
        {
            return Err(StreamingSpecError::InvalidConfig {
                detail: format!(
                    "水位阈值配置非法：低水位 {}、高水位 {}、总槽位 {}，需满足 1 <= 低水位 < 高水位 <= 总槽位",
                    self.low_watermark_slots, self.high_watermark_slots, self.ring_slot_count
                ),
            });
        }
        if self.prefetch_lead_chunks == 0 || self.prefetch_lead_chunks > self.ring_slot_count {
            return Err(StreamingSpecError::InvalidConfig {
                detail: format!(
                    "前瞻预读块数 {} 非法，需位于 1..={} 之间",
                    self.prefetch_lead_chunks, self.ring_slot_count
                ),
            });
        }
        if self.max_inflight_io_ops == 0 {
            return Err(StreamingSpecError::InvalidConfig {
                detail: String::from("最大并发在途 I/O 请求数不能为 0"),
            });
        }
        if self.io_bandwidth_budget_bytes_per_tick == 0 {
            return Err(StreamingSpecError::InvalidConfig {
                detail: String::from("单周期磁盘带宽字节预算不能为 0"),
            });
        }
        if self.max_total_memory_bytes == 0 {
            return Err(StreamingSpecError::InvalidConfig {
                detail: String::from("全局环形缓存内存字节上限不能为 0"),
            });
        }
        if self.starvation_aging_ticks == 0 {
            return Err(StreamingSpecError::InvalidConfig {
                detail: String::from("防饥饿老化提权周期不能为 0"),
            });
        }
        if self.max_coalesce_chunks == 0 || self.max_coalesce_chunks > MAX_COALESCE_CHUNKS {
            return Err(StreamingSpecError::InvalidConfig {
                detail: format!(
                    "连续块合并上限 {} 非法，需位于 1..={} 之间",
                    self.max_coalesce_chunks, MAX_COALESCE_CHUNKS
                ),
            });
        }
        Ok(())
    }

    pub fn chunk_bytes_for_channels(&self, channel_count: u16) -> u64 {
        self.chunk_frames
            .saturating_mul(u64::from(self.bytes_per_sample))
            .saturating_mul(u64::from(channel_count))
    }

    pub fn ring_memory_bytes_for_channels(&self, channel_count: u16) -> u64 {
        self.chunk_bytes_for_channels(channel_count)
            .saturating_mul(self.ring_slot_count as u64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamingSpecError {
    InvalidConfig {
        detail: String,
    },
    DuplicateTrack {
        track_id: StreamTrackId,
    },
    TrackNotFound {
        track_id: StreamTrackId,
    },
    InvalidTrackSpec {
        track_id: StreamTrackId,
        detail: String,
    },
    InvalidLoopRange {
        start_frame: u64,
        end_frame: u64,
        file_total_frames: u64,
    },
    SeekOutOfRange {
        track_id: StreamTrackId,
        target_frame: u64,
        file_total_frames: u64,
    },
    MemoryBudgetExceeded {
        track_id: StreamTrackId,
        requested_bytes: u64,
        allocated_bytes: u64,
        budget_bytes: u64,
    },
    InflightOpNotFound {
        batch_id: u64,
    },
    InvalidChunkCompletion {
        batch_id: u64,
        detail: String,
    },
}

impl fmt::Display for StreamingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { detail } => {
                write!(f, "磁盘流式预读配置非法：{}", detail)
            }
            Self::DuplicateTrack { track_id } => {
                write!(f, "音轨 {} 已注册，不能重复创建流式环形缓存", track_id.0)
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到音轨 {} 对应的流式预读通道", track_id.0)
            }
            Self::InvalidTrackSpec { track_id, detail } => {
                write!(f, "音轨 {} 注册参数非法：{}", track_id.0, detail)
            }
            Self::InvalidLoopRange {
                start_frame,
                end_frame,
                file_total_frames,
            } => {
                write!(
                    f,
                    "循环区间 [{}, {}) 非法，文件总帧数为 {}",
                    start_frame, end_frame, file_total_frames
                )
            }
            Self::SeekOutOfRange {
                track_id,
                target_frame,
                file_total_frames,
            } => {
                write!(
                    f,
                    "音轨 {} 跳转目标帧 {} 超出文件总帧数 {}",
                    track_id.0, target_frame, file_total_frames
                )
            }
            Self::MemoryBudgetExceeded {
                track_id,
                requested_bytes,
                allocated_bytes,
                budget_bytes,
            } => {
                write!(
                    f,
                    "音轨 {} 申请环形缓存 {} 字节失败：当前已用 {} 字节，超出全局预算 {} 字节",
                    track_id.0, requested_bytes, allocated_bytes, budget_bytes
                )
            }
            Self::InflightOpNotFound { batch_id } => {
                write!(f, "未找到编号为 {} 的在途磁盘 I/O 批次", batch_id)
            }
            Self::InvalidChunkCompletion { batch_id, detail } => {
                write!(f, "在途磁盘 I/O 批次 {} 回写校验失败：{}", batch_id, detail)
            }
        }
    }
}

impl Error for StreamingSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackRegistration {
    pub track_id: StreamTrackId,
    pub file_id: AudioFileHandleId,
    pub channel_count: u16,
    pub file_total_frames: u64,
    pub start_frame: u64,
    pub direction: PlaybackDirection,
    pub priority_class: TrackPriorityClass,
    pub loop_range: Option<LoopFrameRange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingSlotState {
    Empty,
    PrefetchPending {
        batch_id: u64,
        chunk_index: u64,
    },
    Ready {
        chunk_index: u64,
        valid_frames: u64,
        byte_size: u64,
        checksum: u64,
    },
    Faulted {
        chunk_index: u64,
        retry_exhausted: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackRingBuffer {
    pub track_id: StreamTrackId,
    pub file_id: AudioFileHandleId,
    pub channel_count: u16,
    pub file_total_frames: u64,
    pub chunk_frames: u64,
    pub chunk_bytes: u64,
    pub read_frame_cursor: u64,
    pub direction: PlaybackDirection,
    pub priority_class: TrackPriorityClass,
    pub loop_range: Option<LoopFrameRange>,
    pub epoch: u64,
    pub seek_cold_start: bool,
    pub slots: Vec<RingSlotState>,
    pub underrun_events: u64,
    pub zero_filled_frames: u64,
    pub cache_hit_frames: u64,
    pub stale_completions_discarded: u64,
}

impl TrackRingBuffer {
    pub fn total_chunks(&self) -> u64 {
        if self.file_total_frames == 0 {
            0
        } else {
            self.file_total_frames.div_ceil(self.chunk_frames)
        }
    }

    pub fn slot_index_for_chunk(&self, chunk_index: u64) -> usize {
        let mask = self.slots.len().saturating_sub(1);
        (chunk_index as usize) & mask
    }

    pub fn current_chunk_index(&self) -> u64 {
        if self.file_total_frames == 0 {
            return 0;
        }
        let clamped = if self.read_frame_cursor >= self.file_total_frames {
            self.file_total_frames.saturating_sub(1)
        } else {
            self.read_frame_cursor
        };
        clamped / self.chunk_frames
    }

    pub fn valid_frames_in_chunk(&self, chunk_index: u64) -> u64 {
        let start = chunk_index.saturating_mul(self.chunk_frames);
        if start >= self.file_total_frames {
            0
        } else {
            let remaining = self.file_total_frames.saturating_sub(start);
            if remaining < self.chunk_frames {
                remaining
            } else {
                self.chunk_frames
            }
        }
    }

    pub fn planned_horizon_chunks(&self, lead_chunks: usize) -> Vec<(u64, bool)> {
        let total = self.total_chunks();
        if total == 0 || lead_chunks == 0 {
            return Vec::new();
        }
        let mut result = Vec::new();
        let mut seen = BTreeSet::new();
        let limit = if lead_chunks > self.slots.len() {
            self.slots.len()
        } else {
            lead_chunks
        };

        let mut cursor_chunk = self.current_chunk_index();
        match self.direction {
            PlaybackDirection::Forward => {
                let loop_chunks = self.loop_range.map(|lr| {
                    let start_c = lr.start_frame / self.chunk_frames;
                    let end_last_frame = lr.end_frame.saturating_sub(1);
                    let end_c = end_last_frame / self.chunk_frames;
                    (start_c, end_c)
                });
                let mut wrapped = false;
                for _ in 0..limit {
                    if cursor_chunk < total && seen.insert(cursor_chunk) {
                        result.push((cursor_chunk, wrapped));
                    }
                    if let Some((start_c, end_c)) = loop_chunks {
                        if cursor_chunk >= end_c {
                            cursor_chunk = start_c;
                            wrapped = true;
                            continue;
                        }
                    }
                    if cursor_chunk + 1 >= total {
                        break;
                    }
                    cursor_chunk += 1;
                }
            }
            PlaybackDirection::Reverse => {
                let loop_chunks = self.loop_range.map(|lr| {
                    let start_c = lr.start_frame / self.chunk_frames;
                    let end_last_frame = lr.end_frame.saturating_sub(1);
                    let end_c = end_last_frame / self.chunk_frames;
                    (start_c, end_c)
                });
                let mut wrapped = false;
                for _ in 0..limit {
                    if cursor_chunk < total && seen.insert(cursor_chunk) {
                        result.push((cursor_chunk, wrapped));
                    }
                    if let Some((start_c, end_c)) = loop_chunks {
                        if cursor_chunk <= start_c {
                            cursor_chunk = end_c;
                            wrapped = true;
                            continue;
                        }
                    }
                    if cursor_chunk == 0 {
                        break;
                    }
                    cursor_chunk -= 1;
                }
            }
        }
        result
    }

    pub fn ready_horizon_slots(&self, lead_chunks: usize) -> usize {
        let horizon = self.planned_horizon_chunks(lead_chunks);
        let mut count = 0usize;
        for (chunk_idx, _) in horizon {
            let slot_idx = self.slot_index_for_chunk(chunk_idx);
            if let RingSlotState::Ready { chunk_index, .. } = self.slots[slot_idx] {
                if chunk_index == chunk_idx {
                    count += 1;
                }
            }
        }
        count
    }

    pub fn watermark_level(&self, config: &DiskStreamingConfig) -> RingWatermarkLevel {
        let ready = self.ready_horizon_slots(config.prefetch_lead_chunks);
        if ready == 0 {
            RingWatermarkLevel::UnderrunRisk
        } else if ready <= config.low_watermark_slots {
            RingWatermarkLevel::CriticalLow
        } else if ready >= config.high_watermark_slots {
            RingWatermarkLevel::Saturated
        } else {
            RingWatermarkLevel::Normal
        }
    }

    pub fn is_chunk_ready(&self, chunk_index: u64) -> bool {
        let slot_idx = self.slot_index_for_chunk(chunk_index);
        match self.slots[slot_idx] {
            RingSlotState::Ready {
                chunk_index: existing,
                ..
            } => existing == chunk_index,
            _ => false,
        }
    }

    pub fn is_chunk_pending(&self, chunk_index: u64) -> bool {
        let slot_idx = self.slot_index_for_chunk(chunk_index);
        match self.slots[slot_idx] {
            RingSlotState::PrefetchPending {
                chunk_index: existing,
                ..
            } => existing == chunk_index,
            _ => false,
        }
    }

    pub fn flush_for_seek(&mut self, target_frame: u64, new_direction: Option<PlaybackDirection>) {
        self.read_frame_cursor = target_frame;
        if let Some(dir) = new_direction {
            self.direction = dir;
        }
        self.epoch = self.epoch.saturating_add(1);
        self.seek_cold_start = true;
        for slot in &mut self.slots {
            *slot = RingSlotState::Empty;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsumeResult {
    pub track_id: StreamTrackId,
    pub frames_requested: u64,
    pub frames_delivered: u64,
    pub frames_zero_filled: u64,
    pub underrun_occurred: bool,
    pub new_cursor_frame: u64,
    pub wrapped_loop: bool,
    pub watermark_after: RingWatermarkLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingChunkRequest {
    pub request_id: u64,
    pub track_id: StreamTrackId,
    pub file_id: AudioFileHandleId,
    pub epoch: u64,
    pub chunk_index: u64,
    pub chunk_bytes: u64,
    pub urgency: PrefetchUrgency,
    pub track_priority: TrackPriorityClass,
    pub distance_chunks: usize,
    pub enqueued_tick: u64,
    pub retry_count: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct IoPriorityScore {
    pub effective_score: u64,
    pub aging_bonus: u64,
    pub urgency_weight: u32,
    pub track_weight: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoalescedIoBatch {
    pub batch_id: u64,
    pub track_id: StreamTrackId,
    pub file_id: AudioFileHandleId,
    pub epoch: u64,
    pub start_chunk_index: u64,
    pub chunk_count: usize,
    pub total_bytes: u64,
    pub effective_priority: u64,
    pub urgency: PrefetchUrgency,
    pub dispatched_tick: u64,
    pub max_retry_count: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionDisposition {
    Committed {
        chunks_committed: usize,
        bytes_committed: u64,
    },
    DiscardedStaleEpoch {
        batch_epoch: u64,
        current_epoch: u64,
    },
    DiscardedTrackRemoved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureDisposition {
    RequeuedForRetry {
        retry_count: u8,
        chunks_requeued: usize,
    },
    MarkedFaulted {
        chunks_faulted: usize,
    },
    DiscardedStaleEpoch,
    DiscardedTrackRemoved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedulerTickReport {
    pub tick: u64,
    pub newly_enqueued_requests: usize,
    pub dispatched_batches: Vec<CoalescedIoBatch>,
    pub bytes_dispatched: u64,
    pub deferred_by_inflight_limit: usize,
    pub deferred_by_bandwidth_budget: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackHealthSnapshot {
    pub track_id: StreamTrackId,
    pub priority_class: TrackPriorityClass,
    pub direction: PlaybackDirection,
    pub cursor_frame: u64,
    pub epoch: u64,
    pub ready_slots: usize,
    pub total_slots: usize,
    pub watermark: RingWatermarkLevel,
    pub underrun_events: u64,
    pub zero_filled_frames: u64,
    pub cache_hit_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedulerTelemetry {
    pub current_tick: u64,
    pub registered_tracks: usize,
    pub allocated_memory_bytes: u64,
    pub max_total_memory_bytes: u64,
    pub memory_utilization_bps: u32,
    pub total_batches_dispatched: u64,
    pub total_coalesced_batches: u64,
    pub total_chunks_committed: u64,
    pub total_bytes_read: u64,
    pub total_stale_discarded: u64,
    pub total_io_retries: u64,
    pub total_io_faults: u64,
    pub total_underrun_events: u64,
    pub total_cache_hit_frames: u64,
    pub total_zero_filled_frames: u64,
    pub cache_hit_rate_bps: u32,
    pub pending_requests: usize,
    pub inflight_batches: usize,
}

pub struct DiskIoPriorityScheduler {
    config: DiskStreamingConfig,
    current_tick: u64,
    next_request_id: u64,
    next_batch_id: u64,
    allocated_memory_bytes: u64,
    tracks: BTreeMap<StreamTrackId, TrackRingBuffer>,
    pending_requests: BTreeMap<u64, PendingChunkRequest>,
    pending_keys: BTreeSet<(StreamTrackId, u64, u64)>,
    inflight_batches: BTreeMap<u64, CoalescedIoBatch>,
    total_batches_dispatched: u64,
    total_coalesced_batches: u64,
    total_chunks_committed: u64,
    total_bytes_read: u64,
    total_stale_discarded: u64,
    total_io_retries: u64,
    total_io_faults: u64,
    diagnostics: Vec<String>,
}

impl DiskIoPriorityScheduler {
    pub fn new(config: DiskStreamingConfig) -> Result<Self, StreamingSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            current_tick: 0,
            next_request_id: 1,
            next_batch_id: 1,
            allocated_memory_bytes: 0,
            tracks: BTreeMap::new(),
            pending_requests: BTreeMap::new(),
            pending_keys: BTreeSet::new(),
            inflight_batches: BTreeMap::new(),
            total_batches_dispatched: 0,
            total_coalesced_batches: 0,
            total_chunks_committed: 0,
            total_bytes_read: 0,
            total_stale_discarded: 0,
            total_io_retries: 0,
            total_io_faults: 0,
            diagnostics: Vec::new(),
        })
    }

    pub fn config(&self) -> &DiskStreamingConfig {
        &self.config
    }

    pub fn register_track(&mut self, reg: TrackRegistration) -> Result<(), StreamingSpecError> {
        if self.tracks.contains_key(&reg.track_id) {
            return Err(StreamingSpecError::DuplicateTrack {
                track_id: reg.track_id,
            });
        }
        if reg.channel_count == 0 || reg.channel_count > 64 {
            return Err(StreamingSpecError::InvalidTrackSpec {
                track_id: reg.track_id,
                detail: format!("声道数 {} 非法，需位于 1..=64 之间", reg.channel_count),
            });
        }
        if reg.file_total_frames == 0 {
            return Err(StreamingSpecError::InvalidTrackSpec {
                track_id: reg.track_id,
                detail: String::from("音频文件总帧数不能为 0"),
            });
        }
        if reg.start_frame >= reg.file_total_frames {
            return Err(StreamingSpecError::SeekOutOfRange {
                track_id: reg.track_id,
                target_frame: reg.start_frame,
                file_total_frames: reg.file_total_frames,
            });
        }
        if let Some(lr) = reg.loop_range {
            lr.validate(reg.file_total_frames)?;
        }

        let requested_bytes = self
            .config
            .ring_memory_bytes_for_channels(reg.channel_count);
        let projected = self.allocated_memory_bytes.saturating_add(requested_bytes);
        if projected > self.config.max_total_memory_bytes {
            return Err(StreamingSpecError::MemoryBudgetExceeded {
                track_id: reg.track_id,
                requested_bytes,
                allocated_bytes: self.allocated_memory_bytes,
                budget_bytes: self.config.max_total_memory_bytes,
            });
        }

        let chunk_bytes = self.config.chunk_bytes_for_channels(reg.channel_count);
        let ring = TrackRingBuffer {
            track_id: reg.track_id,
            file_id: reg.file_id,
            channel_count: reg.channel_count,
            file_total_frames: reg.file_total_frames,
            chunk_frames: self.config.chunk_frames,
            chunk_bytes,
            read_frame_cursor: reg.start_frame,
            direction: reg.direction,
            priority_class: reg.priority_class,
            loop_range: reg.loop_range,
            epoch: 1,
            seek_cold_start: true,
            slots: vec![RingSlotState::Empty; self.config.ring_slot_count],
            underrun_events: 0,
            zero_filled_frames: 0,
            cache_hit_frames: 0,
            stale_completions_discarded: 0,
        };

        self.allocated_memory_bytes = projected;
        self.tracks.insert(reg.track_id, ring);
        Ok(())
    }

    pub fn unregister_track(&mut self, track_id: StreamTrackId) -> Result<(), StreamingSpecError> {
        let removed = match self.tracks.remove(&track_id) {
            Some(t) => t,
            None => return Err(StreamingSpecError::TrackNotFound { track_id }),
        };
        let track_mem = self
            .config
            .ring_memory_bytes_for_channels(removed.channel_count);
        self.allocated_memory_bytes = self.allocated_memory_bytes.saturating_sub(track_mem);

        let drop_ids: Vec<u64> = self
            .pending_requests
            .iter()
            .filter(|(_, req)| req.track_id == track_id)
            .map(|(id, _)| *id)
            .collect();
        for id in drop_ids {
            if let Some(req) = self.pending_requests.remove(&id) {
                self.pending_keys
                    .remove(&(req.track_id, req.epoch, req.chunk_index));
            }
        }
        Ok(())
    }

    pub fn set_track_priority(
        &mut self,
        track_id: StreamTrackId,
        priority_class: TrackPriorityClass,
    ) -> Result<(), StreamingSpecError> {
        let track = match self.tracks.get_mut(&track_id) {
            Some(t) => t,
            None => return Err(StreamingSpecError::TrackNotFound { track_id }),
        };
        track.priority_class = priority_class;
        if priority_class == TrackPriorityClass::MutedSuspended {
            let drop_ids: Vec<u64> = self
                .pending_requests
                .iter()
                .filter(|(_, req)| req.track_id == track_id)
                .map(|(id, _)| *id)
                .collect();
            for id in drop_ids {
                if let Some(req) = self.pending_requests.remove(&id) {
                    self.pending_keys
                        .remove(&(req.track_id, req.epoch, req.chunk_index));
                }
            }
        }
        Ok(())
    }

    pub fn set_track_loop(
        &mut self,
        track_id: StreamTrackId,
        loop_range: Option<LoopFrameRange>,
    ) -> Result<(), StreamingSpecError> {
        let track = match self.tracks.get_mut(&track_id) {
            Some(t) => t,
            None => return Err(StreamingSpecError::TrackNotFound { track_id }),
        };
        if let Some(lr) = loop_range {
            lr.validate(track.file_total_frames)?;
        }
        track.loop_range = loop_range;
        Ok(())
    }

    pub fn seek_track(
        &mut self,
        track_id: StreamTrackId,
        target_frame: u64,
        new_direction: Option<PlaybackDirection>,
    ) -> Result<u64, StreamingSpecError> {
        let track = match self.tracks.get_mut(&track_id) {
            Some(t) => t,
            None => return Err(StreamingSpecError::TrackNotFound { track_id }),
        };
        if target_frame >= track.file_total_frames {
            return Err(StreamingSpecError::SeekOutOfRange {
                track_id,
                target_frame,
                file_total_frames: track.file_total_frames,
            });
        }
        track.flush_for_seek(target_frame, new_direction);
        let new_epoch = track.epoch;

        let stale_ids: Vec<u64> = self
            .pending_requests
            .iter()
            .filter(|(_, req)| req.track_id == track_id && req.epoch < new_epoch)
            .map(|(id, _)| *id)
            .collect();
        for id in stale_ids {
            if let Some(req) = self.pending_requests.remove(&id) {
                self.pending_keys
                    .remove(&(req.track_id, req.epoch, req.chunk_index));
            }
        }
        Ok(new_epoch)
    }

    pub fn consume_audio_frames(
        &mut self,
        track_id: StreamTrackId,
        frame_count: u64,
    ) -> Result<ConsumeResult, StreamingSpecError> {
        let config = self.config;
        let track = match self.tracks.get_mut(&track_id) {
            Some(t) => t,
            None => return Err(StreamingSpecError::TrackNotFound { track_id }),
        };

        let mut remaining = frame_count;
        let mut delivered = 0u64;
        let mut zero_filled = 0u64;
        let mut wrapped_loop = false;

        while remaining > 0 {
            if track.file_total_frames == 0 {
                break;
            }
            let chunk_idx = track.current_chunk_index();
            let chunk_start = chunk_idx.saturating_mul(track.chunk_frames);
            let chunk_valid = track.valid_frames_in_chunk(chunk_idx);
            let chunk_end = chunk_start.saturating_add(chunk_valid);

            let step = match track.direction {
                PlaybackDirection::Forward => {
                    let mut boundary = chunk_end;
                    if let Some(lr) = track.loop_range {
                        if track.read_frame_cursor < lr.end_frame && lr.end_frame < boundary {
                            boundary = lr.end_frame;
                        }
                    }
                    let avail_in_span = boundary.saturating_sub(track.read_frame_cursor);
                    if avail_in_span == 0 {
                        if let Some(lr) = track.loop_range {
                            if track.read_frame_cursor >= lr.end_frame {
                                track.read_frame_cursor = lr.start_frame;
                                wrapped_loop = true;
                                continue;
                            }
                        }
                        break;
                    }
                    if remaining < avail_in_span {
                        remaining
                    } else {
                        avail_in_span
                    }
                }
                PlaybackDirection::Reverse => {
                    let mut lower_bound = chunk_start;
                    if let Some(lr) = track.loop_range {
                        if track.read_frame_cursor >= lr.start_frame && lr.start_frame > lower_bound
                        {
                            lower_bound = lr.start_frame;
                        }
                    }
                    let avail_in_span = track
                        .read_frame_cursor
                        .saturating_sub(lower_bound)
                        .saturating_add(1);
                    if remaining < avail_in_span {
                        remaining
                    } else {
                        avail_in_span
                    }
                }
            };

            if track.is_chunk_ready(chunk_idx) {
                delivered = delivered.saturating_add(step);
                track.cache_hit_frames = track.cache_hit_frames.saturating_add(step);
            } else {
                zero_filled = zero_filled.saturating_add(step);
                track.zero_filled_frames = track.zero_filled_frames.saturating_add(step);
            }

            remaining = remaining.saturating_sub(step);

            match track.direction {
                PlaybackDirection::Forward => {
                    let next_cursor = track.read_frame_cursor.saturating_add(step);
                    let crossed_chunk = next_cursor / track.chunk_frames != chunk_idx;
                    if crossed_chunk {
                        let old_slot = track.slot_index_for_chunk(chunk_idx);
                        let should_clear = match track.slots[old_slot] {
                            RingSlotState::Ready { chunk_index, .. } => chunk_index == chunk_idx,
                            _ => false,
                        };
                        if should_clear {
                            track.slots[old_slot] = RingSlotState::Empty;
                        }
                    }
                    if let Some(lr) = track.loop_range {
                        if next_cursor >= lr.end_frame {
                            track.read_frame_cursor = lr.start_frame;
                            wrapped_loop = true;
                        } else {
                            track.read_frame_cursor = next_cursor;
                        }
                    } else if next_cursor >= track.file_total_frames {
                        track.read_frame_cursor = track.file_total_frames;
                        break;
                    } else {
                        track.read_frame_cursor = next_cursor;
                    }
                }
                PlaybackDirection::Reverse => {
                    let hit_zero = step > track.read_frame_cursor;
                    if let Some(lr) = track.loop_range {
                        if hit_zero || track.read_frame_cursor.saturating_sub(step) < lr.start_frame
                        {
                            let old_slot = track.slot_index_for_chunk(chunk_idx);
                            track.slots[old_slot] = RingSlotState::Empty;
                            track.read_frame_cursor = lr.end_frame.saturating_sub(1);
                            wrapped_loop = true;
                        } else {
                            let next_cursor = track.read_frame_cursor.saturating_sub(step);
                            if next_cursor / track.chunk_frames != chunk_idx {
                                let old_slot = track.slot_index_for_chunk(chunk_idx);
                                track.slots[old_slot] = RingSlotState::Empty;
                            }
                            track.read_frame_cursor = next_cursor;
                        }
                    } else if hit_zero {
                        let old_slot = track.slot_index_for_chunk(chunk_idx);
                        track.slots[old_slot] = RingSlotState::Empty;
                        track.read_frame_cursor = 0;
                        break;
                    } else {
                        let next_cursor = track.read_frame_cursor.saturating_sub(step);
                        if next_cursor / track.chunk_frames != chunk_idx {
                            let old_slot = track.slot_index_for_chunk(chunk_idx);
                            track.slots[old_slot] = RingSlotState::Empty;
                        }
                        track.read_frame_cursor = next_cursor;
                    }
                }
            }
        }

        let underrun_occurred = zero_filled > 0;
        if underrun_occurred {
            track.underrun_events = track.underrun_events.saturating_add(1);
            self.diagnostics.push(format!(
                "周期 {}：音轨 {} 发生磁盘读取欠载，静音补零 {} 帧（游标位于第 {} 帧）",
                self.current_tick, track_id.0, zero_filled, track.read_frame_cursor
            ));
        }

        let watermark_after = track.watermark_level(&config);
        Ok(ConsumeResult {
            track_id,
            frames_requested: frame_count,
            frames_delivered: delivered,
            frames_zero_filled: zero_filled,
            underrun_occurred,
            new_cursor_frame: track.read_frame_cursor,
            wrapped_loop,
            watermark_after,
        })
    }

    pub fn score_request(&self, req: &PendingChunkRequest) -> IoPriorityScore {
        let urgency_weight = req.urgency.weight();
        let track_weight = req.track_priority.base_weight();
        let waited_ticks = self.current_tick.saturating_sub(req.enqueued_tick);
        let aging_steps = waited_ticks / self.config.starvation_aging_ticks;
        let aging_bonus = aging_steps.saturating_mul(2_500);
        let distance_penalty = (req.distance_chunks as u64).saturating_mul(40);
        let retry_bonus = u64::from(req.retry_count).saturating_mul(800);
        let raw = u64::from(urgency_weight)
            .saturating_add(u64::from(track_weight))
            .saturating_add(aging_bonus)
            .saturating_add(retry_bonus);
        let effective_score = raw.saturating_sub(distance_penalty);
        IoPriorityScore {
            effective_score,
            aging_bonus,
            urgency_weight,
            track_weight,
        }
    }

    pub fn schedule_tick(&mut self) -> SchedulerTickReport {
        self.current_tick = self.current_tick.saturating_add(1);
        let newly_enqueued = self.enqueue_needed_prefetch_requests();

        let mut ranked: Vec<(u64, StreamTrackId, u64, u64)> = self
            .pending_requests
            .values()
            .map(|req| {
                let score = self.score_request(req).effective_score;
                (score, req.track_id, req.chunk_index, req.request_id)
            })
            .collect();

        ranked.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.cmp(&b.1))
                .then_with(|| a.2.cmp(&b.2))
                .then_with(|| a.3.cmp(&b.3))
        });

        let mut dispatched_batches = Vec::new();
        let mut bytes_dispatched = 0u64;
        let mut deferred_by_inflight_limit = 0usize;
        let mut deferred_by_bandwidth_budget = 0usize;
        let mut consumed_req_ids = BTreeSet::new();

        let effective_coalesce_limit = self
            .config
            .max_coalesce_chunks
            .min(self.config.media_class.recommended_coalesce_limit().max(1));

        for (score, _, _, req_id) in ranked {
            if consumed_req_ids.contains(&req_id) {
                continue;
            }
            if self.inflight_batches.len() >= self.config.max_inflight_io_ops {
                deferred_by_inflight_limit += 1;
                continue;
            }

            let anchor = match self.pending_requests.get(&req_id) {
                Some(r) => r.clone(),
                None => continue,
            };

            let remaining_budget = self
                .config
                .io_bandwidth_budget_bytes_per_tick
                .saturating_sub(bytes_dispatched);
            if anchor.chunk_bytes > remaining_budget {
                deferred_by_bandwidth_budget += 1;
                continue;
            }

            let mut grouped_ids = vec![anchor.request_id];
            let mut batch_bytes = anchor.chunk_bytes;
            let mut max_retry = anchor.retry_count;
            let mut next_chunk = anchor.chunk_index.saturating_add(1);

            while grouped_ids.len() < effective_coalesce_limit {
                let candidate = self.pending_requests.values().find(|r| {
                    !consumed_req_ids.contains(&r.request_id)
                        && r.track_id == anchor.track_id
                        && r.file_id == anchor.file_id
                        && r.epoch == anchor.epoch
                        && r.chunk_index == next_chunk
                });
                let next_req = match candidate {
                    Some(r) => r.clone(),
                    None => break,
                };
                if batch_bytes.saturating_add(next_req.chunk_bytes) > remaining_budget {
                    break;
                }
                batch_bytes = batch_bytes.saturating_add(next_req.chunk_bytes);
                if next_req.retry_count > max_retry {
                    max_retry = next_req.retry_count;
                }
                grouped_ids.push(next_req.request_id);
                next_chunk = next_chunk.saturating_add(1);
            }

            let batch_id = self.next_batch_id;
            self.next_batch_id = self.next_batch_id.saturating_add(1);

            for id in &grouped_ids {
                consumed_req_ids.insert(*id);
                if let Some(removed_req) = self.pending_requests.remove(id) {
                    self.pending_keys.remove(&(
                        removed_req.track_id,
                        removed_req.epoch,
                        removed_req.chunk_index,
                    ));
                    if let Some(track) = self.tracks.get_mut(&removed_req.track_id) {
                        if track.epoch == removed_req.epoch {
                            let slot_idx = track.slot_index_for_chunk(removed_req.chunk_index);
                            track.slots[slot_idx] = RingSlotState::PrefetchPending {
                                batch_id,
                                chunk_index: removed_req.chunk_index,
                            };
                        }
                    }
                }
            }

            let batch = CoalescedIoBatch {
                batch_id,
                track_id: anchor.track_id,
                file_id: anchor.file_id,
                epoch: anchor.epoch,
                start_chunk_index: anchor.chunk_index,
                chunk_count: grouped_ids.len(),
                total_bytes: batch_bytes,
                effective_priority: score,
                urgency: anchor.urgency,
                dispatched_tick: self.current_tick,
                max_retry_count: max_retry,
            };

            self.total_batches_dispatched = self.total_batches_dispatched.saturating_add(1);
            if batch.chunk_count > 1 {
                self.total_coalesced_batches = self.total_coalesced_batches.saturating_add(1);
            }
            bytes_dispatched = bytes_dispatched.saturating_add(batch_bytes);
            self.inflight_batches.insert(batch_id, batch.clone());
            dispatched_batches.push(batch);
        }

        SchedulerTickReport {
            tick: self.current_tick,
            newly_enqueued_requests: newly_enqueued,
            dispatched_batches,
            bytes_dispatched,
            deferred_by_inflight_limit,
            deferred_by_bandwidth_budget,
        }
    }

    pub fn complete_io_batch(
        &mut self,
        batch_id: u64,
        delivered_bytes: u64,
    ) -> Result<CompletionDisposition, StreamingSpecError> {
        let batch = match self.inflight_batches.remove(&batch_id) {
            Some(b) => b,
            None => return Err(StreamingSpecError::InflightOpNotFound { batch_id }),
        };

        if delivered_bytes == 0 || delivered_bytes > batch.total_bytes {
            return Err(StreamingSpecError::InvalidChunkCompletion {
                batch_id,
                detail: format!(
                    "回写字节数 {} 非法，批次声明总字节数为 {}",
                    delivered_bytes, batch.total_bytes
                ),
            });
        }

        let track = match self.tracks.get_mut(&batch.track_id) {
            Some(t) => t,
            None => {
                self.total_stale_discarded = self.total_stale_discarded.saturating_add(1);
                return Ok(CompletionDisposition::DiscardedTrackRemoved);
            }
        };

        if track.epoch != batch.epoch {
            track.stale_completions_discarded = track.stale_completions_discarded.saturating_add(1);
            self.total_stale_discarded = self.total_stale_discarded.saturating_add(1);
            self.diagnostics.push(format!(
                "周期 {}：丢弃音轨 {} 的过期磁盘回写批次 {}（批次代次 {}，当前代次 {}）",
                self.current_tick, batch.track_id.0, batch.batch_id, batch.epoch, track.epoch
            ));
            return Ok(CompletionDisposition::DiscardedStaleEpoch {
                batch_epoch: batch.epoch,
                current_epoch: track.epoch,
            });
        }

        let mut committed = 0usize;
        for offset in 0..batch.chunk_count {
            let chunk_idx = batch.start_chunk_index.saturating_add(offset as u64);
            let valid_frames = track.valid_frames_in_chunk(chunk_idx);
            let byte_size = valid_frames
                .saturating_mul(u64::from(self.config.bytes_per_sample))
                .saturating_mul(u64::from(track.channel_count));
            let checksum = compute_chunk_checksum(
                batch.file_id.0,
                chunk_idx,
                valid_frames,
                batch.epoch,
                byte_size,
            );
            let slot_idx = track.slot_index_for_chunk(chunk_idx);
            track.slots[slot_idx] = RingSlotState::Ready {
                chunk_index: chunk_idx,
                valid_frames,
                byte_size,
                checksum,
            };
            committed += 1;
        }

        track.seek_cold_start = false;
        self.total_chunks_committed = self.total_chunks_committed.saturating_add(committed as u64);
        self.total_bytes_read = self.total_bytes_read.saturating_add(delivered_bytes);

        Ok(CompletionDisposition::Committed {
            chunks_committed: committed,
            bytes_committed: delivered_bytes,
        })
    }

    pub fn fail_io_batch(
        &mut self,
        batch_id: u64,
        reason_zh: &str,
    ) -> Result<FailureDisposition, StreamingSpecError> {
        let batch = match self.inflight_batches.remove(&batch_id) {
            Some(b) => b,
            None => return Err(StreamingSpecError::InflightOpNotFound { batch_id }),
        };

        let (current_epoch, chunk_bytes, priority_class) = match self.tracks.get(&batch.track_id) {
            Some(t) => (t.epoch, t.chunk_bytes, t.priority_class),
            None => return Ok(FailureDisposition::DiscardedTrackRemoved),
        };

        if current_epoch != batch.epoch {
            self.total_stale_discarded = self.total_stale_discarded.saturating_add(1);
            return Ok(FailureDisposition::DiscardedStaleEpoch);
        }

        if batch.max_retry_count < self.config.max_io_retries {
            let next_retry = batch.max_retry_count.saturating_add(1);
            let mut requeued = 0usize;
            for offset in 0..batch.chunk_count {
                let chunk_idx = batch.start_chunk_index.saturating_add(offset as u64);
                let key = (batch.track_id, batch.epoch, chunk_idx);
                if self.pending_keys.insert(key) {
                    let request_id = self.next_request_id;
                    self.next_request_id = self.next_request_id.saturating_add(1);
                    self.pending_requests.insert(
                        request_id,
                        PendingChunkRequest {
                            request_id,
                            track_id: batch.track_id,
                            file_id: batch.file_id,
                            epoch: batch.epoch,
                            chunk_index: chunk_idx,
                            chunk_bytes,
                            urgency: PrefetchUrgency::EmergencyUnderrun,
                            track_priority: priority_class,
                            distance_chunks: offset,
                            enqueued_tick: self.current_tick,
                            retry_count: next_retry,
                        },
                    );
                    requeued += 1;
                }
                if let Some(track) = self.tracks.get_mut(&batch.track_id) {
                    let slot_idx = track.slot_index_for_chunk(chunk_idx);
                    track.slots[slot_idx] = RingSlotState::Empty;
                }
            }
            self.total_io_retries = self.total_io_retries.saturating_add(1);
            self.diagnostics.push(format!(
                "周期 {}：音轨 {} 批次 {} 读取失败（{}），已安排第 {} 次高优重试",
                self.current_tick, batch.track_id.0, batch.batch_id, reason_zh, next_retry
            ));
            Ok(FailureDisposition::RequeuedForRetry {
                retry_count: next_retry,
                chunks_requeued: requeued,
            })
        } else {
            let mut faulted = 0usize;
            if let Some(track) = self.tracks.get_mut(&batch.track_id) {
                for offset in 0..batch.chunk_count {
                    let chunk_idx = batch.start_chunk_index.saturating_add(offset as u64);
                    let slot_idx = track.slot_index_for_chunk(chunk_idx);
                    track.slots[slot_idx] = RingSlotState::Faulted {
                        chunk_index: chunk_idx,
                        retry_exhausted: true,
                    };
                    faulted += 1;
                }
            }
            self.total_io_faults = self.total_io_faults.saturating_add(1);
            self.diagnostics.push(format!(
                "周期 {}：音轨 {} 批次 {} 重试耗尽并标记为磁盘故障（原因：{}）",
                self.current_tick, batch.track_id.0, batch.batch_id, reason_zh
            ));
            Ok(FailureDisposition::MarkedFaulted {
                chunks_faulted: faulted,
            })
        }
    }

    pub fn track_health(&self, track_id: StreamTrackId) -> Option<TrackHealthSnapshot> {
        let track = self.tracks.get(&track_id)?;
        let ready_slots = track.ready_horizon_slots(self.config.prefetch_lead_chunks);
        Some(TrackHealthSnapshot {
            track_id: track.track_id,
            priority_class: track.priority_class,
            direction: track.direction,
            cursor_frame: track.read_frame_cursor,
            epoch: track.epoch,
            ready_slots,
            total_slots: track.slots.len(),
            watermark: track.watermark_level(&self.config),
            underrun_events: track.underrun_events,
            zero_filled_frames: track.zero_filled_frames,
            cache_hit_frames: track.cache_hit_frames,
        })
    }

    pub fn telemetry(&self) -> SchedulerTelemetry {
        let mut total_underrun_events = 0u64;
        let mut total_cache_hit_frames = 0u64;
        let mut total_zero_filled_frames = 0u64;
        for track in self.tracks.values() {
            total_underrun_events = total_underrun_events.saturating_add(track.underrun_events);
            total_cache_hit_frames = total_cache_hit_frames.saturating_add(track.cache_hit_frames);
            total_zero_filled_frames =
                total_zero_filled_frames.saturating_add(track.zero_filled_frames);
        }

        let total_frames = total_cache_hit_frames.saturating_add(total_zero_filled_frames);
        let cache_hit_rate_bps = if total_frames == 0 {
            10_000
        } else {
            ((total_cache_hit_frames.saturating_mul(10_000)) / total_frames) as u32
        };

        let memory_utilization_bps = if self.config.max_total_memory_bytes == 0 {
            0
        } else {
            ((self.allocated_memory_bytes.saturating_mul(10_000))
                / self.config.max_total_memory_bytes) as u32
        };

        SchedulerTelemetry {
            current_tick: self.current_tick,
            registered_tracks: self.tracks.len(),
            allocated_memory_bytes: self.allocated_memory_bytes,
            max_total_memory_bytes: self.config.max_total_memory_bytes,
            memory_utilization_bps,
            total_batches_dispatched: self.total_batches_dispatched,
            total_coalesced_batches: self.total_coalesced_batches,
            total_chunks_committed: self.total_chunks_committed,
            total_bytes_read: self.total_bytes_read,
            total_stale_discarded: self.total_stale_discarded,
            total_io_retries: self.total_io_retries,
            total_io_faults: self.total_io_faults,
            total_underrun_events,
            total_cache_hit_frames,
            total_zero_filled_frames,
            cache_hit_rate_bps,
            pending_requests: self.pending_requests.len(),
            inflight_batches: self.inflight_batches.len(),
        }
    }

    pub fn diagnostic_events(&self) -> &[String] {
        &self.diagnostics
    }

    pub fn format_chinese_diagnostic_summary(&self) -> String {
        let stats = self.telemetry();
        let mut lines = Vec::new();
        lines.push(format!(
            "磁盘流式预读调度诊断报告（介质：{}，当前周期：{}）",
            self.config.media_class.label_zh(),
            stats.current_tick
        ));
        lines.push(format!(
            "活跃音轨：{} 条；内存占用：{}/{} 字节（万分比 {}）",
            stats.registered_tracks,
            stats.allocated_memory_bytes,
            stats.max_total_memory_bytes,
            stats.memory_utilization_bps
        ));
        lines.push(format!(
            "累计派发批次：{}（合并批次：{}），提交块数：{}，命中率万分比：{}，欠载次数：{}",
            stats.total_batches_dispatched,
            stats.total_coalesced_batches,
            stats.total_chunks_committed,
            stats.cache_hit_rate_bps,
            stats.total_underrun_events
        ));
        lines.push(format!(
            "过期丢弃：{}，重试次数：{}，故障次数：{}，待派发：{}，在途：{}",
            stats.total_stale_discarded,
            stats.total_io_retries,
            stats.total_io_faults,
            stats.pending_requests,
            stats.inflight_batches
        ));
        for track in self.tracks.values() {
            let wm = track.watermark_level(&self.config);
            lines.push(format!(
                "音轨 {} [{} / {}]：游标第 {} 帧，代次 {}，状态：{}，欠载 {} 次",
                track.track_id.0,
                track.priority_class.label_zh(),
                track.direction.label_zh(),
                track.read_frame_cursor,
                track.epoch,
                wm.label_zh(),
                track.underrun_events
            ));
        }
        lines.join("\n")
    }

    fn enqueue_needed_prefetch_requests(&mut self) -> usize {
        let mut added = 0usize;
        let track_ids: Vec<StreamTrackId> = self.tracks.keys().copied().collect();

        for track_id in track_ids {
            let track = match self.tracks.get(&track_id) {
                Some(t) => t,
                None => continue,
            };
            if track.priority_class == TrackPriorityClass::MutedSuspended {
                continue;
            }
            let watermark = track.watermark_level(&self.config);
            if watermark == RingWatermarkLevel::Saturated {
                continue;
            }

            let horizon = track.planned_horizon_chunks(self.config.prefetch_lead_chunks);
            let ready_count = track.ready_horizon_slots(self.config.prefetch_lead_chunks);
            let mut target_fill = self.config.high_watermark_slots.saturating_sub(ready_count);
            if target_fill == 0 {
                continue;
            }

            for (distance, (chunk_idx, is_loop_wrap)) in horizon.into_iter().enumerate() {
                if target_fill == 0 {
                    break;
                }
                if track.is_chunk_ready(chunk_idx) || track.is_chunk_pending(chunk_idx) {
                    continue;
                }
                let slot_idx = track.slot_index_for_chunk(chunk_idx);
                if let RingSlotState::Faulted {
                    chunk_index,
                    retry_exhausted: true,
                } = track.slots[slot_idx]
                {
                    if chunk_index == chunk_idx {
                        continue;
                    }
                }
                let key = (track.track_id, track.epoch, chunk_idx);
                if self.pending_keys.contains(&key) {
                    target_fill = target_fill.saturating_sub(1);
                    continue;
                }

                let urgency = if watermark == RingWatermarkLevel::UnderrunRisk
                    || (watermark == RingWatermarkLevel::CriticalLow && distance == 0)
                {
                    PrefetchUrgency::EmergencyUnderrun
                } else if track.seek_cold_start && distance <= 1 {
                    PrefetchUrgency::SeekImmediate
                } else if is_loop_wrap {
                    PrefetchUrgency::LoopBoundaryPrewarm
                } else if track.priority_class == TrackPriorityClass::BackgroundPreload {
                    PrefetchUrgency::BackgroundPreload
                } else {
                    PrefetchUrgency::NormalPrefetch
                };

                let request_id = self.next_request_id;
                self.next_request_id = self.next_request_id.saturating_add(1);
                self.pending_keys.insert(key);
                self.pending_requests.insert(
                    request_id,
                    PendingChunkRequest {
                        request_id,
                        track_id: track.track_id,
                        file_id: track.file_id,
                        epoch: track.epoch,
                        chunk_index: chunk_idx,
                        chunk_bytes: track.chunk_bytes,
                        urgency,
                        track_priority: track.priority_class,
                        distance_chunks: distance,
                        enqueued_tick: self.current_tick,
                        retry_count: 0,
                    },
                );
                added += 1;
                target_fill = target_fill.saturating_sub(1);
            }
        }
        added
    }
}

pub fn compute_chunk_checksum(
    file_id: u64,
    chunk_index: u64,
    valid_frames: u64,
    epoch: u64,
    byte_size: u64,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    let inputs = [file_id, chunk_index, valid_frames, epoch, byte_size];
    for value in inputs {
        for byte in value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
    }
    hash
}

#[cfg(test)]
mod tests;
