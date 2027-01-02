use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StreamPriority {
    Critical,
    High,
    Normal,
    Low,
}

impl StreamPriority {
    pub fn rank(self) -> u8 {
        match self {
            Self::Critical => 0,
            Self::High => 1,
            Self::Normal => 2,
            Self::Low => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Critical => "关键轨",
            Self::High => "高优轨",
            Self::Normal => "标准轨",
            Self::Low => "低优轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatermarkZone {
    Underrun,
    LowTrigger,
    Nominal,
    HighPaused,
}

impl WatermarkZone {
    pub fn label(self) -> &'static str {
        match self {
            Self::Underrun => "欠载枯竭",
            Self::LowTrigger => "低水位预取",
            Self::Nominal => "平稳运行",
            Self::HighPaused => "高水位暂停",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferBankRole {
    FrontReadBackPrefetch,
    BackReadFrontPrefetch,
}

impl BufferBankRole {
    pub fn swapped(self) -> Self {
        match self {
            Self::FrontReadBackPrefetch => Self::BackReadFrontPrefetch,
            Self::BackReadFrontPrefetch => Self::FrontReadBackPrefetch,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnderrunFallbackState {
    Normal,
    FadingOut { remaining_fade_frames: u64 },
    MutedSilence,
    RecoveringFadeIn { remaining_fade_frames: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoRequestStatus {
    InFlight,
    Completed,
    CancelledStale,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskStreamingError {
    InvalidBudgetSpec(String),
    InvalidTrackSpec(String),
    InvalidLoopRegion(String),
    DuplicateTrackId(u32),
    TrackNotFound(u32),
    RequestNotFound(u64),
    RequestAlreadyFinalized {
        request_id: u64,
        status: IoRequestStatus,
    },
    SeekOutOfRange {
        track_id: u32,
        target_frame: u64,
        total_frames: u64,
    },
    InvalidFrameCount(String),
}

impl fmt::Display for DiskStreamingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBudgetSpec(msg) => write!(f, "带宽预算规范非法：{}", msg),
            Self::InvalidTrackSpec(msg) => write!(f, "音轨流式缓冲规范非法：{}", msg),
            Self::InvalidLoopRegion(msg) => write!(f, "循环区间配置非法：{}", msg),
            Self::DuplicateTrackId(id) => write!(f, "音轨编号 {} 已存在，禁止重复注册", id),
            Self::TrackNotFound(id) => write!(f, "未找到音轨编号 {}", id),
            Self::RequestNotFound(req_id) => write!(f, "未找到磁盘预取请求编号 {}", req_id),
            Self::RequestAlreadyFinalized { request_id, status } => {
                write!(
                    f,
                    "磁盘预取请求 {} 已处于终态（{:?}），无法重复结算",
                    request_id, status
                )
            }
            Self::SeekOutOfRange {
                track_id,
                target_frame,
                total_frames,
            } => write!(
                f,
                "音轨 {} 跳转目标帧 {} 超出素材总帧数 {}",
                track_id, target_frame, total_frames
            ),
            Self::InvalidFrameCount(msg) => write!(f, "帧数参数非法：{}", msg),
        }
    }
}

impl std::error::Error for DiskStreamingError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopRegionSpec {
    pub start_frame: u64,
    pub end_frame: u64,
    pub enabled: bool,
}

impl LoopRegionSpec {
    pub fn validate(&self, total_frames: u64) -> Result<(), DiskStreamingError> {
        if self.start_frame >= self.end_frame {
            return Err(DiskStreamingError::InvalidLoopRegion(
                "循环起点帧必须严格小于循环终点帧".to_string(),
            ));
        }
        if self.end_frame > total_frames {
            return Err(DiskStreamingError::InvalidLoopRegion(
                "循环终点帧不得超出音轨总帧数".to_string(),
            ));
        }
        Ok(())
    }

    pub fn length_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackStreamSpec {
    pub track_id: u32,
    pub name: String,
    pub priority: StreamPriority,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bytes_per_sample: u16,
    pub total_frames: u64,
    pub ring_capacity_frames: u64,
    pub low_watermark_frames: u64,
    pub high_watermark_frames: u64,
    pub prefetch_block_frames: u64,
    pub fade_out_frames: u64,
    pub fade_in_frames: u64,
    pub recovery_threshold_frames: u64,
    pub loop_region: Option<LoopRegionSpec>,
}

impl TrackStreamSpec {
    pub fn bytes_per_frame(&self) -> u64 {
        u64::from(self.channels).saturating_mul(u64::from(self.bytes_per_sample))
    }

    pub fn bank_capacity_frames(&self) -> u64 {
        let half = self.ring_capacity_frames / 2;
        if half == 0 { 1 } else { half }
    }

    pub fn validate(&self) -> Result<(), DiskStreamingError> {
        if self.name.trim().is_empty() {
            return Err(DiskStreamingError::InvalidTrackSpec(
                "音轨名称不能为空".to_string(),
            ));
        }
        if self.sample_rate_hz == 0 {
            return Err(DiskStreamingError::InvalidTrackSpec(
                "采样率必须大于 0".to_string(),
            ));
        }
        if self.channels == 0 || self.bytes_per_sample == 0 {
            return Err(DiskStreamingError::InvalidTrackSpec(
                "声道数与单采样字节数必须大于 0".to_string(),
            ));
        }
        if self.total_frames == 0 {
            return Err(DiskStreamingError::InvalidTrackSpec(
                "音频素材总帧数必须大于 0".to_string(),
            ));
        }
        if self.ring_capacity_frames < 2 {
            return Err(DiskStreamingError::InvalidTrackSpec(
                "环形双缓冲总容量至少需要 2 帧".to_string(),
            ));
        }
        if self.low_watermark_frames == 0
            || self.low_watermark_frames >= self.high_watermark_frames
            || self.high_watermark_frames > self.ring_capacity_frames
        {
            return Err(DiskStreamingError::InvalidTrackSpec(
                "水位线必须满足 0 < 低水位 < 高水位 <= 缓冲总容量".to_string(),
            ));
        }
        if self.prefetch_block_frames == 0 || self.prefetch_block_frames > self.ring_capacity_frames
        {
            return Err(DiskStreamingError::InvalidTrackSpec(
                "单次预取块帧数必须大于 0 且不超过缓冲总容量".to_string(),
            ));
        }
        if self.fade_out_frames == 0 || self.fade_in_frames == 0 {
            return Err(DiskStreamingError::InvalidTrackSpec(
                "欠载淡出与恢复淡入帧数必须大于 0".to_string(),
            ));
        }
        if self.recovery_threshold_frames == 0
            || self.recovery_threshold_frames > self.high_watermark_frames
        {
            return Err(DiskStreamingError::InvalidTrackSpec(
                "欠载恢复阈值帧数必须大于 0 且不超过高水位线".to_string(),
            ));
        }
        if let Some(loop_spec) = &self.loop_region {
            loop_spec.validate(self.total_frames)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BandwidthBudgetSpec {
    pub max_bytes_per_tick: u64,
    pub max_requests_per_tick: usize,
    pub max_concurrent_inflight_requests: usize,
    pub max_inflight_bytes: u64,
}

impl BandwidthBudgetSpec {
    pub fn validate(&self) -> Result<(), DiskStreamingError> {
        if self.max_bytes_per_tick == 0 {
            return Err(DiskStreamingError::InvalidBudgetSpec(
                "单周期最大读取字节预算必须大于 0".to_string(),
            ));
        }
        if self.max_requests_per_tick == 0 {
            return Err(DiskStreamingError::InvalidBudgetSpec(
                "单周期最大派发请求数必须大于 0".to_string(),
            ));
        }
        if self.max_concurrent_inflight_requests == 0 {
            return Err(DiskStreamingError::InvalidBudgetSpec(
                "全局最大并发在途请求数必须大于 0".to_string(),
            ));
        }
        if self.max_inflight_bytes < self.max_bytes_per_tick {
            return Err(DiskStreamingError::InvalidBudgetSpec(
                "全局在途字节上限不得小于单周期字节预算".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadSegment {
    pub start_frame: u64,
    pub frame_count: u64,
    pub is_loop_wrapped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentPlan {
    pub segments: Vec<ReadSegment>,
    pub total_planned_frames: u64,
    pub next_cursor_frame: u64,
    pub crossed_loop_boundary: bool,
    pub reached_eof: bool,
}

pub fn plan_read_segments(
    start_cursor: u64,
    requested_frames: u64,
    total_frames: u64,
    loop_region: Option<&LoopRegionSpec>,
) -> SegmentPlan {
    if requested_frames == 0 || total_frames == 0 {
        return SegmentPlan {
            segments: Vec::new(),
            total_planned_frames: 0,
            next_cursor_frame: start_cursor,
            crossed_loop_boundary: false,
            reached_eof: start_cursor >= total_frames,
        };
    }

    let mut segments = Vec::new();
    let mut remaining = requested_frames;
    let mut cursor = start_cursor;
    let mut crossed_loop_boundary = false;
    let mut reached_eof = false;
    let mut wrapped_now = false;

    let active_loop = match loop_region {
        Some(region) if region.enabled && region.start_frame < region.end_frame => Some(region),
        _ => None,
    };

    while remaining > 0 {
        if let Some(region) = active_loop {
            if cursor >= region.end_frame {
                cursor = region.start_frame;
                crossed_loop_boundary = true;
                wrapped_now = true;
            }
            let available_until_end = region.end_frame.saturating_sub(cursor);
            if available_until_end == 0 {
                break;
            }
            let take = remaining.min(available_until_end);
            segments.push(ReadSegment {
                start_frame: cursor,
                frame_count: take,
                is_loop_wrapped: wrapped_now,
            });
            cursor = cursor.saturating_add(take);
            remaining = remaining.saturating_sub(take);
            if cursor >= region.end_frame {
                cursor = region.start_frame;
                crossed_loop_boundary = true;
                wrapped_now = true;
            }
        } else {
            if cursor >= total_frames {
                reached_eof = true;
                break;
            }
            let available = total_frames.saturating_sub(cursor);
            let take = remaining.min(available);
            segments.push(ReadSegment {
                start_frame: cursor,
                frame_count: take,
                is_loop_wrapped: false,
            });
            cursor = cursor.saturating_add(take);
            remaining = remaining.saturating_sub(take);
            if cursor >= total_frames {
                reached_eof = true;
                break;
            }
        }
    }

    let total_planned_frames = segments.iter().map(|s| s.frame_count).sum();

    SegmentPlan {
        segments,
        total_planned_frames,
        next_cursor_frame: cursor,
        crossed_loop_boundary,
        reached_eof,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefetchIoRequest {
    pub request_id: u64,
    pub track_id: u32,
    pub generation: u64,
    pub priority: StreamPriority,
    pub segments: Vec<ReadSegment>,
    pub total_frames: u64,
    pub estimated_bytes: u64,
    pub crossed_loop_boundary: bool,
    pub status: IoRequestStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeferredTrackNotice {
    pub track_id: u32,
    pub priority: StreamPriority,
    pub required_bytes: u64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefetchSchedulePlan {
    pub tick_index: u64,
    pub dispatched_requests: Vec<PrefetchIoRequest>,
    pub paused_high_watermark_tracks: BTreeSet<u32>,
    pub deferred_tracks: Vec<DeferredTrackNotice>,
    pub bytes_allocated_this_tick: u64,
    pub budget_bytes_remaining: u64,
    pub inflight_requests_after: usize,
    pub inflight_bytes_after: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeekInvalidationReport {
    pub new_generation: u64,
    pub affected_tracks: BTreeSet<u32>,
    pub cancelled_request_ids: Vec<u64>,
    pub released_inflight_bytes: u64,
    pub flushed_buffered_frames: u64,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IoCompletionOutcome {
    Committed {
        request_id: u64,
        track_id: u32,
        committed_frames: u64,
        buffered_frames_after: u64,
        bank_swapped: bool,
        watermark_zone: WatermarkZone,
    },
    DiscardedStaleGeneration {
        request_id: u64,
        track_id: u32,
        request_generation: u64,
        current_generation: u64,
        diagnostic: String,
    },
    MarkedFailed {
        request_id: u64,
        track_id: u32,
        diagnostic: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConsumeAudioOutcome {
    pub track_id: u32,
    pub requested_frames: u64,
    pub delivered_audio_frames: u64,
    pub faded_out_frames: u64,
    pub silence_padded_frames: u64,
    pub fade_in_frames: u64,
    pub gain_start: f32,
    pub gain_end: f32,
    pub fallback_state: UnderrunFallbackState,
    pub watermark_zone: WatermarkZone,
    pub underrun_triggered: bool,
    pub read_cursor_after: u64,
    pub diagnostic: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackTelemetrySnapshot {
    pub track_id: u32,
    pub name: String,
    pub priority: StreamPriority,
    pub generation: u64,
    pub read_cursor_frame: u64,
    pub prefetch_cursor_frame: u64,
    pub buffered_frames: u64,
    pub in_flight_frames: u64,
    pub watermark_zone: WatermarkZone,
    pub prefetch_active: bool,
    pub bank_role: BufferBankRole,
    pub bank_swap_count: u64,
    pub fallback_state: UnderrunFallbackState,
    pub current_gain: f32,
    pub seeking_priming: bool,
    pub reached_eof: bool,
    pub underrun_events: u64,
    pub total_missing_frames: u64,
    pub total_silence_frames: u64,
    pub stale_discarded_count: u64,
    pub loop_wrap_prefetch_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineHealthReport {
    pub transport_generation: u64,
    pub tick_count: u64,
    pub track_count: usize,
    pub inflight_request_count: usize,
    pub inflight_bytes: u64,
    pub total_underrun_events: u64,
    pub total_stale_cancelled_requests: u64,
    pub total_stale_discarded_completions: u64,
    pub starved_tracks: BTreeSet<u32>,
    pub paused_tracks: BTreeSet<u32>,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone)]
struct TrackStreamState {
    spec: TrackStreamSpec,
    generation: u64,
    read_cursor_frame: u64,
    prefetch_cursor_frame: u64,
    buffered_frames: u64,
    in_flight_frames: u64,
    prefetch_active: bool,
    bank_role: BufferBankRole,
    frames_written_in_bank: u64,
    bank_swap_count: u64,
    fallback_state: UnderrunFallbackState,
    current_gain: f32,
    seeking_priming: bool,
    reached_eof: bool,
    underrun_events: u64,
    total_missing_frames: u64,
    total_silence_frames: u64,
    stale_discarded_count: u64,
    loop_wrap_prefetch_count: u64,
}

impl TrackStreamState {
    fn new(spec: TrackStreamSpec, generation: u64) -> Self {
        Self {
            spec,
            generation,
            read_cursor_frame: 0,
            prefetch_cursor_frame: 0,
            buffered_frames: 0,
            in_flight_frames: 0,
            prefetch_active: true,
            bank_role: BufferBankRole::FrontReadBackPrefetch,
            frames_written_in_bank: 0,
            bank_swap_count: 0,
            fallback_state: UnderrunFallbackState::Normal,
            current_gain: 1.0,
            seeking_priming: true,
            reached_eof: false,
            underrun_events: 0,
            total_missing_frames: 0,
            total_silence_frames: 0,
            stale_discarded_count: 0,
            loop_wrap_prefetch_count: 0,
        }
    }

    fn effective_frames(&self) -> u64 {
        self.buffered_frames.saturating_add(self.in_flight_frames)
    }

    fn watermark_zone(&self) -> WatermarkZone {
        if self.buffered_frames == 0 && !self.reached_eof {
            WatermarkZone::Underrun
        } else if self.buffered_frames <= self.spec.low_watermark_frames {
            WatermarkZone::LowTrigger
        } else if self.effective_frames() >= self.spec.high_watermark_frames {
            WatermarkZone::HighPaused
        } else {
            WatermarkZone::Nominal
        }
    }

    fn urgency_rank(&self) -> u8 {
        match self.fallback_state {
            UnderrunFallbackState::FadingOut { .. } | UnderrunFallbackState::MutedSilence => 0,
            UnderrunFallbackState::RecoveringFadeIn { .. } => 1,
            UnderrunFallbackState::Normal => {
                if self.seeking_priming {
                    1
                } else if self.buffered_frames == 0 {
                    0
                } else {
                    2
                }
            }
        }
    }

    fn advance_read_cursor(&mut self, consumed_frames: u64) {
        if consumed_frames == 0 {
            return;
        }
        let plan = plan_read_segments(
            self.read_cursor_frame,
            consumed_frames,
            self.spec.total_frames,
            self.spec.loop_region.as_ref(),
        );
        self.read_cursor_frame = plan.next_cursor_frame;
    }

    fn snapshot(&self) -> TrackTelemetrySnapshot {
        TrackTelemetrySnapshot {
            track_id: self.spec.track_id,
            name: self.spec.name.clone(),
            priority: self.spec.priority,
            generation: self.generation,
            read_cursor_frame: self.read_cursor_frame,
            prefetch_cursor_frame: self.prefetch_cursor_frame,
            buffered_frames: self.buffered_frames,
            in_flight_frames: self.in_flight_frames,
            watermark_zone: self.watermark_zone(),
            prefetch_active: self.prefetch_active,
            bank_role: self.bank_role,
            bank_swap_count: self.bank_swap_count,
            fallback_state: self.fallback_state,
            current_gain: self.current_gain,
            seeking_priming: self.seeking_priming,
            reached_eof: self.reached_eof,
            underrun_events: self.underrun_events,
            total_missing_frames: self.total_missing_frames,
            total_silence_frames: self.total_silence_frames,
            stale_discarded_count: self.stale_discarded_count,
            loop_wrap_prefetch_count: self.loop_wrap_prefetch_count,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DiskStreamingRingEngine {
    budget: BandwidthBudgetSpec,
    transport_generation: u64,
    next_request_id: u64,
    tick_count: u64,
    tracks: BTreeMap<u32, TrackStreamState>,
    requests: BTreeMap<u64, PrefetchIoRequest>,
    total_stale_cancelled_requests: u64,
    total_stale_discarded_completions: u64,
}

impl DiskStreamingRingEngine {
    pub fn new(budget: BandwidthBudgetSpec) -> Result<Self, DiskStreamingError> {
        budget.validate()?;
        Ok(Self {
            budget,
            transport_generation: 1,
            next_request_id: 1,
            tick_count: 0,
            tracks: BTreeMap::new(),
            requests: BTreeMap::new(),
            total_stale_cancelled_requests: 0,
            total_stale_discarded_completions: 0,
        })
    }

    pub fn transport_generation(&self) -> u64 {
        self.transport_generation
    }

    pub fn register_track(&mut self, spec: TrackStreamSpec) -> Result<(), DiskStreamingError> {
        spec.validate()?;
        if self.tracks.contains_key(&spec.track_id) {
            return Err(DiskStreamingError::DuplicateTrackId(spec.track_id));
        }
        let track_id = spec.track_id;
        self.tracks.insert(
            track_id,
            TrackStreamState::new(spec, self.transport_generation),
        );
        Ok(())
    }

    pub fn update_loop_region(
        &mut self,
        track_id: u32,
        loop_region: Option<LoopRegionSpec>,
    ) -> Result<(), DiskStreamingError> {
        let track = match self.tracks.get_mut(&track_id) {
            Some(t) => t,
            None => return Err(DiskStreamingError::TrackNotFound(track_id)),
        };
        if let Some(region) = &loop_region {
            region.validate(track.spec.total_frames)?;
        }
        track.spec.loop_region = loop_region;
        track.reached_eof = false;
        Ok(())
    }

    pub fn track_snapshot(
        &self,
        track_id: u32,
    ) -> Result<TrackTelemetrySnapshot, DiskStreamingError> {
        match self.tracks.get(&track_id) {
            Some(track) => Ok(track.snapshot()),
            None => Err(DiskStreamingError::TrackNotFound(track_id)),
        }
    }

    pub fn request_status(&self, request_id: u64) -> Option<IoRequestStatus> {
        self.requests.get(&request_id).map(|req| req.status)
    }

    fn current_inflight_stats(&self) -> (usize, u64) {
        let mut count = 0usize;
        let mut bytes = 0u64;
        for req in self.requests.values() {
            if req.status == IoRequestStatus::InFlight {
                count = count.saturating_add(1);
                bytes = bytes.saturating_add(req.estimated_bytes);
            }
        }
        (count, bytes)
    }

    pub fn schedule_prefetch_tick(&mut self) -> PrefetchSchedulePlan {
        self.tick_count = self.tick_count.saturating_add(1);
        let mut paused_high_watermark_tracks = BTreeSet::new();
        let mut candidates: Vec<(u8, u8, u64, u32)> = Vec::new();

        for (track_id, track) in &mut self.tracks {
            if track.reached_eof {
                continue;
            }
            let effective = track.effective_frames();
            if effective >= track.spec.high_watermark_frames {
                track.prefetch_active = false;
                paused_high_watermark_tracks.insert(*track_id);
                continue;
            }
            if effective <= track.spec.low_watermark_frames
                || track.seeking_priming
                || matches!(
                    track.fallback_state,
                    UnderrunFallbackState::FadingOut { .. }
                        | UnderrunFallbackState::MutedSilence
                        | UnderrunFallbackState::RecoveringFadeIn { .. }
                )
            {
                track.prefetch_active = true;
            }
            if track.prefetch_active {
                candidates.push((
                    track.urgency_rank(),
                    track.spec.priority.rank(),
                    track.buffered_frames,
                    *track_id,
                ));
            }
        }

        candidates.sort();

        let (mut inflight_count, mut inflight_bytes) = self.current_inflight_stats();
        let mut bytes_allocated_this_tick = 0u64;
        let mut requests_dispatched_this_tick = 0usize;
        let mut dispatched_requests = Vec::new();
        let mut deferred_tracks = Vec::new();

        for (_, _, _, track_id) in candidates {
            let (
                priority,
                generation,
                prefetch_cursor,
                total_frames,
                loop_region,
                bytes_per_frame,
                desired_frames,
            ) = match self.tracks.get(&track_id) {
                Some(track) => {
                    let effective = track.effective_frames();
                    let headroom = track.spec.ring_capacity_frames.saturating_sub(effective);
                    let to_high = track.spec.high_watermark_frames.saturating_sub(effective);
                    let wanted = to_high.min(track.spec.prefetch_block_frames).min(headroom);
                    (
                        track.spec.priority,
                        track.generation,
                        track.prefetch_cursor_frame,
                        track.spec.total_frames,
                        track.spec.loop_region.clone(),
                        track.spec.bytes_per_frame(),
                        wanted,
                    )
                }
                None => continue,
            };

            if desired_frames == 0 {
                continue;
            }

            let segment_plan = plan_read_segments(
                prefetch_cursor,
                desired_frames,
                total_frames,
                loop_region.as_ref(),
            );

            if segment_plan.total_planned_frames == 0 {
                if let Some(track) = self.tracks.get_mut(&track_id) {
                    track.reached_eof = true;
                    track.prefetch_active = false;
                }
                continue;
            }

            let estimated_bytes = segment_plan
                .total_planned_frames
                .saturating_mul(bytes_per_frame);

            if requests_dispatched_this_tick >= self.budget.max_requests_per_tick {
                deferred_tracks.push(DeferredTrackNotice {
                    track_id,
                    priority,
                    required_bytes: estimated_bytes,
                    reason: format!(
                        "本周期派发请求数已达上限 {}，延后至下一周期调度",
                        self.budget.max_requests_per_tick
                    ),
                });
                continue;
            }

            if inflight_count >= self.budget.max_concurrent_inflight_requests {
                deferred_tracks.push(DeferredTrackNotice {
                    track_id,
                    priority,
                    required_bytes: estimated_bytes,
                    reason: format!(
                        "全局并发在途请求数已达上限 {}，等待既有磁盘读取完成",
                        self.budget.max_concurrent_inflight_requests
                    ),
                });
                continue;
            }

            let next_tick_bytes = bytes_allocated_this_tick.saturating_add(estimated_bytes);
            if next_tick_bytes > self.budget.max_bytes_per_tick {
                deferred_tracks.push(DeferredTrackNotice {
                    track_id,
                    priority,
                    required_bytes: estimated_bytes,
                    reason: format!(
                        "本周期剩余带宽预算不足（需 {} 字节，余 {} 字节），按优先级延后",
                        estimated_bytes,
                        self.budget
                            .max_bytes_per_tick
                            .saturating_sub(bytes_allocated_this_tick)
                    ),
                });
                continue;
            }

            let next_inflight_bytes = inflight_bytes.saturating_add(estimated_bytes);
            if next_inflight_bytes > self.budget.max_inflight_bytes {
                deferred_tracks.push(DeferredTrackNotice {
                    track_id,
                    priority,
                    required_bytes: estimated_bytes,
                    reason: format!(
                        "全局在途字节额度不足（需 {} 字节，余 {} 字节），延后派发",
                        estimated_bytes,
                        self.budget
                            .max_inflight_bytes
                            .saturating_sub(inflight_bytes)
                    ),
                });
                continue;
            }

            let request_id = self.next_request_id;
            self.next_request_id = self.next_request_id.saturating_add(1);

            let request = PrefetchIoRequest {
                request_id,
                track_id,
                generation,
                priority,
                segments: segment_plan.segments,
                total_frames: segment_plan.total_planned_frames,
                estimated_bytes,
                crossed_loop_boundary: segment_plan.crossed_loop_boundary,
                status: IoRequestStatus::InFlight,
            };

            if let Some(track) = self.tracks.get_mut(&track_id) {
                track.in_flight_frames = track
                    .in_flight_frames
                    .saturating_add(segment_plan.total_planned_frames);
                track.prefetch_cursor_frame = segment_plan.next_cursor_frame;
                track.reached_eof = segment_plan.reached_eof;
                if segment_plan.crossed_loop_boundary {
                    track.loop_wrap_prefetch_count =
                        track.loop_wrap_prefetch_count.saturating_add(1);
                }
                if track.effective_frames() >= track.spec.high_watermark_frames {
                    track.prefetch_active = false;
                }
            }

            self.requests.insert(request_id, request.clone());
            dispatched_requests.push(request);
            bytes_allocated_this_tick = next_tick_bytes;
            requests_dispatched_this_tick = requests_dispatched_this_tick.saturating_add(1);
            inflight_count = inflight_count.saturating_add(1);
            inflight_bytes = next_inflight_bytes;
        }

        PrefetchSchedulePlan {
            tick_index: self.tick_count,
            dispatched_requests,
            paused_high_watermark_tracks,
            deferred_tracks,
            bytes_allocated_this_tick,
            budget_bytes_remaining: self
                .budget
                .max_bytes_per_tick
                .saturating_sub(bytes_allocated_this_tick),
            inflight_requests_after: inflight_count,
            inflight_bytes_after: inflight_bytes,
        }
    }

    pub fn seek_all(
        &mut self,
        target_frame: u64,
    ) -> Result<SeekInvalidationReport, DiskStreamingError> {
        for (track_id, track) in &self.tracks {
            if target_frame >= track.spec.total_frames {
                return Err(DiskStreamingError::SeekOutOfRange {
                    track_id: *track_id,
                    target_frame,
                    total_frames: track.spec.total_frames,
                });
            }
        }

        self.transport_generation = self.transport_generation.saturating_add(1);
        let new_generation = self.transport_generation;
        let mut affected_tracks = BTreeSet::new();
        let mut flushed_buffered_frames = 0u64;

        for (track_id, track) in &mut self.tracks {
            affected_tracks.insert(*track_id);
            flushed_buffered_frames = flushed_buffered_frames.saturating_add(track.buffered_frames);
            track.generation = new_generation;
            track.read_cursor_frame = target_frame;
            track.prefetch_cursor_frame = target_frame;
            track.buffered_frames = 0;
            track.in_flight_frames = 0;
            track.prefetch_active = true;
            track.frames_written_in_bank = 0;
            track.seeking_priming = true;
            track.reached_eof = false;
        }

        let mut cancelled_request_ids = Vec::new();
        let mut released_inflight_bytes = 0u64;
        for req in self.requests.values_mut() {
            if req.status == IoRequestStatus::InFlight && req.generation < new_generation {
                req.status = IoRequestStatus::CancelledStale;
                cancelled_request_ids.push(req.request_id);
                released_inflight_bytes =
                    released_inflight_bytes.saturating_add(req.estimated_bytes);
                self.total_stale_cancelled_requests =
                    self.total_stale_cancelled_requests.saturating_add(1);
            }
        }

        let summary = format!(
            "全局播放头跳转至第 {} 帧，世代号递增至 {}，已作废 {} 个旧在途预取请求并清空 {} 帧旧缓存",
            target_frame,
            new_generation,
            cancelled_request_ids.len(),
            flushed_buffered_frames
        );

        Ok(SeekInvalidationReport {
            new_generation,
            affected_tracks,
            cancelled_request_ids,
            released_inflight_bytes,
            flushed_buffered_frames,
            summary,
        })
    }

    pub fn seek_track(
        &mut self,
        track_id: u32,
        target_frame: u64,
    ) -> Result<SeekInvalidationReport, DiskStreamingError> {
        let total_frames = match self.tracks.get(&track_id) {
            Some(t) => t.spec.total_frames,
            None => return Err(DiskStreamingError::TrackNotFound(track_id)),
        };
        if target_frame >= total_frames {
            return Err(DiskStreamingError::SeekOutOfRange {
                track_id,
                target_frame,
                total_frames,
            });
        }

        self.transport_generation = self.transport_generation.saturating_add(1);
        let new_generation = self.transport_generation;
        let mut flushed_buffered_frames = 0u64;
        if let Some(track) = self.tracks.get_mut(&track_id) {
            flushed_buffered_frames = track.buffered_frames;
            track.generation = new_generation;
            track.read_cursor_frame = target_frame;
            track.prefetch_cursor_frame = target_frame;
            track.buffered_frames = 0;
            track.in_flight_frames = 0;
            track.prefetch_active = true;
            track.frames_written_in_bank = 0;
            track.seeking_priming = true;
            track.reached_eof = false;
        }

        let mut cancelled_request_ids = Vec::new();
        let mut released_inflight_bytes = 0u64;
        for req in self.requests.values_mut() {
            if req.track_id == track_id
                && req.status == IoRequestStatus::InFlight
                && req.generation < new_generation
            {
                req.status = IoRequestStatus::CancelledStale;
                cancelled_request_ids.push(req.request_id);
                released_inflight_bytes =
                    released_inflight_bytes.saturating_add(req.estimated_bytes);
                self.total_stale_cancelled_requests =
                    self.total_stale_cancelled_requests.saturating_add(1);
            }
        }

        let mut affected_tracks = BTreeSet::new();
        affected_tracks.insert(track_id);

        let summary = format!(
            "音轨 {} 独立跳转至第 {} 帧，世代号递增至 {}，已作废 {} 个旧在途预取请求",
            track_id,
            target_frame,
            new_generation,
            cancelled_request_ids.len()
        );

        Ok(SeekInvalidationReport {
            new_generation,
            affected_tracks,
            cancelled_request_ids,
            released_inflight_bytes,
            flushed_buffered_frames,
            summary,
        })
    }

    pub fn complete_io_request(
        &mut self,
        request_id: u64,
        delivered_frames: u64,
    ) -> Result<IoCompletionOutcome, DiskStreamingError> {
        let (track_id, req_generation, planned_frames, status) =
            match self.requests.get(&request_id) {
                Some(req) => (req.track_id, req.generation, req.total_frames, req.status),
                None => return Err(DiskStreamingError::RequestNotFound(request_id)),
            };

        if status == IoRequestStatus::Completed || status == IoRequestStatus::Failed {
            return Err(DiskStreamingError::RequestAlreadyFinalized { request_id, status });
        }

        let current_generation = match self.tracks.get(&track_id) {
            Some(track) => track.generation,
            None => return Err(DiskStreamingError::TrackNotFound(track_id)),
        };

        if status == IoRequestStatus::CancelledStale || req_generation != current_generation {
            if let Some(req) = self.requests.get_mut(&request_id) {
                req.status = IoRequestStatus::CancelledStale;
            }
            if let Some(track) = self.tracks.get_mut(&track_id) {
                track.stale_discarded_count = track.stale_discarded_count.saturating_add(1);
            }
            self.total_stale_discarded_completions =
                self.total_stale_discarded_completions.saturating_add(1);

            let diagnostic = format!(
                "预取请求 {} 携带旧世代号 {}（当前世代号 {}），已安全丢弃以防止环形缓冲污染",
                request_id, req_generation, current_generation
            );
            return Ok(IoCompletionOutcome::DiscardedStaleGeneration {
                request_id,
                track_id,
                request_generation: req_generation,
                current_generation,
                diagnostic,
            });
        }

        if delivered_frames > planned_frames {
            return Err(DiskStreamingError::InvalidFrameCount(format!(
                "实际回填帧数 {} 超过请求计划帧数 {}",
                delivered_frames, planned_frames
            )));
        }

        if let Some(req) = self.requests.get_mut(&request_id) {
            req.status = IoRequestStatus::Completed;
        }

        let track = match self.tracks.get_mut(&track_id) {
            Some(t) => t,
            None => return Err(DiskStreamingError::TrackNotFound(track_id)),
        };

        track.in_flight_frames = track.in_flight_frames.saturating_sub(planned_frames);
        let max_writable = track
            .spec
            .ring_capacity_frames
            .saturating_sub(track.buffered_frames);
        let committed_frames = delivered_frames.min(max_writable);
        track.buffered_frames = track.buffered_frames.saturating_add(committed_frames);

        let bank_capacity = track.spec.bank_capacity_frames();
        track.frames_written_in_bank = track
            .frames_written_in_bank
            .saturating_add(committed_frames);
        let mut bank_swapped = false;
        while track.frames_written_in_bank >= bank_capacity {
            track.frames_written_in_bank =
                track.frames_written_in_bank.saturating_sub(bank_capacity);
            track.bank_role = track.bank_role.swapped();
            track.bank_swap_count = track.bank_swap_count.saturating_add(1);
            bank_swapped = true;
        }

        if track.buffered_frames >= track.spec.recovery_threshold_frames {
            track.seeking_priming = false;
        }
        if track.effective_frames() >= track.spec.high_watermark_frames {
            track.prefetch_active = false;
        }

        let watermark_zone = track.watermark_zone();
        Ok(IoCompletionOutcome::Committed {
            request_id,
            track_id,
            committed_frames,
            buffered_frames_after: track.buffered_frames,
            bank_swapped,
            watermark_zone,
        })
    }

    pub fn fail_io_request(
        &mut self,
        request_id: u64,
        io_reason: &str,
    ) -> Result<IoCompletionOutcome, DiskStreamingError> {
        let (track_id, req_generation, planned_frames, status) =
            match self.requests.get(&request_id) {
                Some(req) => (req.track_id, req.generation, req.total_frames, req.status),
                None => return Err(DiskStreamingError::RequestNotFound(request_id)),
            };

        if status == IoRequestStatus::Completed || status == IoRequestStatus::Failed {
            return Err(DiskStreamingError::RequestAlreadyFinalized { request_id, status });
        }

        let current_generation = match self.tracks.get(&track_id) {
            Some(track) => track.generation,
            None => return Err(DiskStreamingError::TrackNotFound(track_id)),
        };

        if status == IoRequestStatus::CancelledStale || req_generation != current_generation {
            self.total_stale_discarded_completions =
                self.total_stale_discarded_completions.saturating_add(1);
            return Ok(IoCompletionOutcome::DiscardedStaleGeneration {
                request_id,
                track_id,
                request_generation: req_generation,
                current_generation,
                diagnostic: format!(
                    "旧世代号 {} 的失败回调已忽略（当前世代号 {}）",
                    req_generation, current_generation
                ),
            });
        }

        if let Some(req) = self.requests.get_mut(&request_id) {
            req.status = IoRequestStatus::Failed;
        }

        if let Some(track) = self.tracks.get_mut(&track_id) {
            track.in_flight_frames = track.in_flight_frames.saturating_sub(planned_frames);
            if track.effective_frames() <= track.spec.low_watermark_frames {
                track.prefetch_active = true;
            }
        }

        Ok(IoCompletionOutcome::MarkedFailed {
            request_id,
            track_id,
            diagnostic: format!(
                "音轨 {} 磁盘读取失败（请求 {}）：{}",
                track_id, request_id, io_reason
            ),
        })
    }

    pub fn consume_audio_frames(
        &mut self,
        track_id: u32,
        requested_frames: u64,
    ) -> Result<ConsumeAudioOutcome, DiskStreamingError> {
        if requested_frames == 0 {
            return Err(DiskStreamingError::InvalidFrameCount(
                "实时音频回调消费帧数必须大于 0".to_string(),
            ));
        }

        let track = match self.tracks.get_mut(&track_id) {
            Some(t) => t,
            None => return Err(DiskStreamingError::TrackNotFound(track_id)),
        };

        let gain_start = track.current_gain;
        let available = track.buffered_frames;

        if available >= requested_frames {
            let mut fade_in_frames = 0u64;
            let mut diagnostic = None;

            match track.fallback_state {
                UnderrunFallbackState::MutedSilence | UnderrunFallbackState::FadingOut { .. } => {
                    if available >= track.spec.recovery_threshold_frames {
                        let ramp_total = track.spec.fade_in_frames;
                        let step = requested_frames.min(ramp_total);
                        fade_in_frames = step;
                        let remaining = ramp_total.saturating_sub(step);
                        let progress = (step as f32) / (ramp_total as f32);
                        track.current_gain =
                            (gain_start + (1.0 - gain_start) * progress).clamp(0.0, 1.0);
                        if remaining == 0 {
                            track.current_gain = 1.0;
                            track.fallback_state = UnderrunFallbackState::Normal;
                            diagnostic = Some(format!(
                                "音轨 {} 环形缓冲水位已恢复，已完成 {} 帧平滑淡入回归正常播放",
                                track_id, step
                            ));
                        } else {
                            track.fallback_state = UnderrunFallbackState::RecoveringFadeIn {
                                remaining_fade_frames: remaining,
                            };
                            diagnostic = Some(format!(
                                "音轨 {} 环形缓冲水位达标，正在执行平滑淡入恢复（余 {} 帧）",
                                track_id, remaining
                            ));
                        }
                    } else {
                        track.current_gain = 0.0;
                        track.fallback_state = UnderrunFallbackState::MutedSilence;
                        return Ok(ConsumeAudioOutcome {
                            track_id,
                            requested_frames,
                            delivered_audio_frames: 0,
                            faded_out_frames: 0,
                            silence_padded_frames: requested_frames,
                            fade_in_frames: 0,
                            gain_start,
                            gain_end: 0.0,
                            fallback_state: track.fallback_state,
                            watermark_zone: track.watermark_zone(),
                            underrun_triggered: false,
                            read_cursor_after: track.read_cursor_frame,
                            diagnostic: Some(format!(
                                "音轨 {} 缓存尚未达到恢复阈值（当前 {} 帧，需 {} 帧），继续保持静音兜底",
                                track_id, available, track.spec.recovery_threshold_frames
                            )),
                        });
                    }
                }
                UnderrunFallbackState::RecoveringFadeIn {
                    remaining_fade_frames,
                } => {
                    let step = requested_frames.min(remaining_fade_frames);
                    fade_in_frames = step;
                    let remaining = remaining_fade_frames.saturating_sub(step);
                    if remaining == 0 {
                        track.current_gain = 1.0;
                        track.fallback_state = UnderrunFallbackState::Normal;
                        diagnostic = Some(format!(
                            "音轨 {} 欠载恢复淡入完成，增益已平滑归位至 1.0",
                            track_id
                        ));
                    } else {
                        let ratio = (step as f32) / (remaining_fade_frames as f32);
                        track.current_gain =
                            (gain_start + (1.0 - gain_start) * ratio).clamp(0.0, 1.0);
                        track.fallback_state = UnderrunFallbackState::RecoveringFadeIn {
                            remaining_fade_frames: remaining,
                        };
                    }
                }
                UnderrunFallbackState::Normal => {
                    track.current_gain = 1.0;
                }
            }

            track.buffered_frames = track.buffered_frames.saturating_sub(requested_frames);
            track.advance_read_cursor(requested_frames);
            if track.effective_frames() <= track.spec.low_watermark_frames {
                track.prefetch_active = true;
            }

            return Ok(ConsumeAudioOutcome {
                track_id,
                requested_frames,
                delivered_audio_frames: requested_frames,
                faded_out_frames: 0,
                silence_padded_frames: 0,
                fade_in_frames,
                gain_start,
                gain_end: track.current_gain,
                fallback_state: track.fallback_state,
                watermark_zone: track.watermark_zone(),
                underrun_triggered: false,
                read_cursor_after: track.read_cursor_frame,
                diagnostic,
            });
        }

        let delivered = available;
        let missing = requested_frames.saturating_sub(delivered);
        track.buffered_frames = 0;
        track.prefetch_active = true;
        track.advance_read_cursor(delivered);
        track.underrun_events = track.underrun_events.saturating_add(1);
        track.total_missing_frames = track.total_missing_frames.saturating_add(missing);

        let initial_fade_remaining = match track.fallback_state {
            UnderrunFallbackState::FadingOut {
                remaining_fade_frames,
            } => remaining_fade_frames,
            UnderrunFallbackState::MutedSilence => 0,
            UnderrunFallbackState::Normal | UnderrunFallbackState::RecoveringFadeIn { .. } => {
                track.spec.fade_out_frames
            }
        };

        let faded_out_frames = delivered.min(initial_fade_remaining);
        let silence_padded_frames =
            missing.saturating_add(delivered.saturating_sub(faded_out_frames));
        track.total_silence_frames = track
            .total_silence_frames
            .saturating_add(silence_padded_frames);

        if initial_fade_remaining == 0 || missing > 0 {
            track.current_gain = 0.0;
            track.fallback_state = UnderrunFallbackState::MutedSilence;
        } else {
            let remaining = initial_fade_remaining.saturating_sub(faded_out_frames);
            if remaining == 0 {
                track.current_gain = 0.0;
                track.fallback_state = UnderrunFallbackState::MutedSilence;
            } else {
                let ratio = (remaining as f32) / (initial_fade_remaining as f32);
                track.current_gain = (gain_start * ratio).clamp(0.0, 1.0);
                track.fallback_state = UnderrunFallbackState::FadingOut {
                    remaining_fade_frames: remaining,
                };
            }
        }

        let diagnostic = Some(format!(
            "音轨 {} 触发磁盘缺页欠载：请求 {} 帧仅就绪 {} 帧，已执行 {} 帧平滑淡出并补齐 {} 帧静音兜底",
            track_id, requested_frames, delivered, faded_out_frames, silence_padded_frames
        ));

        Ok(ConsumeAudioOutcome {
            track_id,
            requested_frames,
            delivered_audio_frames: delivered,
            faded_out_frames,
            silence_padded_frames,
            fade_in_frames: 0,
            gain_start,
            gain_end: track.current_gain,
            fallback_state: track.fallback_state,
            watermark_zone: track.watermark_zone(),
            underrun_triggered: true,
            read_cursor_after: track.read_cursor_frame,
            diagnostic,
        })
    }

    pub fn health_report(&self) -> EngineHealthReport {
        let (inflight_request_count, inflight_bytes) = self.current_inflight_stats();
        let mut total_underrun_events = 0u64;
        let mut starved_tracks = BTreeSet::new();
        let mut paused_tracks = BTreeSet::new();
        let mut diagnostics = Vec::new();

        for (track_id, track) in &self.tracks {
            total_underrun_events = total_underrun_events.saturating_add(track.underrun_events);
            match track.watermark_zone() {
                WatermarkZone::Underrun => {
                    starved_tracks.insert(*track_id);
                    diagnostics.push(format!(
                        "音轨 {}（{}）当前处于{}状态，优先级为{}",
                        track_id,
                        track.spec.name,
                        WatermarkZone::Underrun.label(),
                        track.spec.priority.label()
                    ));
                }
                WatermarkZone::HighPaused => {
                    paused_tracks.insert(*track_id);
                }
                WatermarkZone::LowTrigger | WatermarkZone::Nominal => {}
            }
        }

        if diagnostics.is_empty() {
            diagnostics.push(format!(
                "磁盘流式预取引擎运行平稳：{} 条音轨在轨，当前世代号 {}，在途请求 {} 个（{} 字节）",
                self.tracks.len(),
                self.transport_generation,
                inflight_request_count,
                inflight_bytes
            ));
        }

        EngineHealthReport {
            transport_generation: self.transport_generation,
            tick_count: self.tick_count,
            track_count: self.tracks.len(),
            inflight_request_count,
            inflight_bytes,
            total_underrun_events,
            total_stale_cancelled_requests: self.total_stale_cancelled_requests,
            total_stale_discarded_completions: self.total_stale_discarded_completions,
            starved_tracks,
            paused_tracks,
            diagnostics,
        }
    }
}

#[cfg(test)]
mod tests;
