use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskStreamError {
    InvalidConfig(String),
    TrackAlreadyExists(u64),
    TrackNotFound(u64),
    InvalidBlockRange {
        track_id: u64,
        block_index: u64,
        total_blocks: u64,
    },
    InvalidSeekTarget {
        frame: u64,
        limit_frames: u64,
    },
    InvalidLoopRange {
        start_frame: u64,
        end_frame: u64,
    },
    SlotCapacityExhausted {
        track_id: u64,
        ring_capacity: usize,
    },
    IoBudgetInvalid(u64),
}

impl Display for DiskStreamError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "磁盘流式预读配置无效：{}", msg),
            Self::TrackAlreadyExists(track_id) => {
                write!(f, "音轨 {} 已注册，禁止重复加入环形缓冲调度器", track_id)
            }
            Self::TrackNotFound(track_id) => {
                write!(f, "未找到音轨 {} 对应的磁盘流式环形缓冲区", track_id)
            }
            Self::InvalidBlockRange {
                track_id,
                block_index,
                total_blocks,
            } => write!(
                f,
                "音轨 {} 请求的块索引 {} 超出总块数 {}",
                track_id, block_index, total_blocks
            ),
            Self::InvalidSeekTarget {
                frame,
                limit_frames,
            } => write!(
                f,
                "跳转目标采样帧 {} 超出当前工程最大范围 {}",
                frame, limit_frames
            ),
            Self::InvalidLoopRange {
                start_frame,
                end_frame,
            } => write!(
                f,
                "循环区间无效：起始帧 {} 必须严格小于结束帧 {}",
                start_frame, end_frame
            ),
            Self::SlotCapacityExhausted {
                track_id,
                ring_capacity,
            } => write!(
                f,
                "音轨 {} 的环形槽位容量（{}）已耗尽，无法继续分配预取槽位",
                track_id, ring_capacity
            ),
            Self::IoBudgetInvalid(budget) => {
                write!(f, "磁盘调度周期带宽预算 {} 字节无效，必须大于 0", budget)
            }
        }
    }
}

impl Error for DiskStreamError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RingPrefetchConfig {
    pub sample_rate_hz: u32,
    pub frames_per_block: u32,
    pub ring_slot_count: usize,
    pub low_watermark_ms: u32,
    pub target_watermark_ms: u32,
    pub io_bandwidth_bytes_per_sec: u64,
    pub scheduler_tick_ms: u32,
    pub loop_preload_blocks: usize,
    pub underrun_fade_out_frames: u32,
}

impl RingPrefetchConfig {
    pub fn validate(&self) -> Result<(), DiskStreamError> {
        if self.sample_rate_hz == 0 {
            return Err(DiskStreamError::InvalidConfig(
                "采样率必须大于 0".to_string(),
            ));
        }
        if self.frames_per_block == 0 {
            return Err(DiskStreamError::InvalidConfig(
                "单块采样帧数必须大于 0".to_string(),
            ));
        }
        if self.ring_slot_count < 2 {
            return Err(DiskStreamError::InvalidConfig(
                "环形缓冲槽位数至少为 2".to_string(),
            ));
        }
        if self.low_watermark_ms == 0 {
            return Err(DiskStreamError::InvalidConfig(
                "低水位阈值毫秒数必须大于 0".to_string(),
            ));
        }
        if self.target_watermark_ms < self.low_watermark_ms {
            return Err(DiskStreamError::InvalidConfig(
                "目标水位毫秒数不得低于低水位阈值".to_string(),
            ));
        }
        if self.scheduler_tick_ms == 0 {
            return Err(DiskStreamError::InvalidConfig(
                "调度周期毫秒数必须大于 0".to_string(),
            ));
        }
        if self.io_bandwidth_bytes_per_sec == 0 {
            return Err(DiskStreamError::IoBudgetInvalid(0));
        }
        if self.tick_byte_budget() == 0 {
            return Err(DiskStreamError::IoBudgetInvalid(0));
        }
        if self.loop_preload_blocks > self.ring_slot_count {
            return Err(DiskStreamError::InvalidConfig(
                "循环回绕预装块数不得超过环形槽位总数".to_string(),
            ));
        }
        Ok(())
    }

    pub fn block_duration_ms(&self) -> u64 {
        let numerator = u64::from(self.frames_per_block).saturating_mul(1_000);
        let denom = u64::from(self.sample_rate_hz);
        if denom == 0 {
            return 0;
        }
        numerator / denom
    }

    pub fn tick_byte_budget(&self) -> u64 {
        self.io_bandwidth_bytes_per_sec
            .saturating_mul(u64::from(self.scheduler_tick_ms))
            / 1_000
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotState {
    Empty,
    Prefetching,
    Ready,
    Consumed,
    Stale,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RingSlot {
    pub slot_index: usize,
    pub block_index: Option<u64>,
    pub epoch: u64,
    pub byte_size: u64,
    pub state: SlotState,
    pub is_loop_mirror: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackStreamSpec {
    pub track_id: u64,
    pub channels: u16,
    pub bytes_per_sample: u16,
    pub total_frames: u64,
    pub priority_weight: u8,
    pub muted: bool,
}

impl TrackStreamSpec {
    pub fn validate(&self) -> Result<(), DiskStreamError> {
        if self.channels == 0 {
            return Err(DiskStreamError::InvalidConfig(format!(
                "音轨 {} 声道数必须大于 0",
                self.track_id
            )));
        }
        if self.bytes_per_sample == 0 {
            return Err(DiskStreamError::InvalidConfig(format!(
                "音轨 {} 采样字节宽度必须大于 0",
                self.track_id
            )));
        }
        if self.total_frames == 0 {
            return Err(DiskStreamError::InvalidConfig(format!(
                "音轨 {} 总采样帧数必须大于 0",
                self.track_id
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopRegion {
    pub start_frame: u64,
    pub end_frame: u64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PrefetchReason {
    InstantSeek,
    LowWatermark,
    LoopWrapDoubleBuffer,
    Warmup,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefetchRequest {
    pub track_id: u64,
    pub block_index: u64,
    pub epoch: u64,
    pub byte_size: u64,
    pub remaining_playable_ms: u64,
    pub priority_weight: u8,
    pub reason: PrefetchReason,
    pub is_loop_mirror: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IoScheduleBatch {
    pub tick_index: u64,
    pub tick_budget_bytes: u64,
    pub allocated_bytes: u64,
    pub deferred_requests: usize,
    pub throttled: bool,
    pub dispatched: Vec<PrefetchRequest>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeekPlan {
    pub target_frame: u64,
    pub new_epoch: u64,
    pub invalidated_slots: usize,
    pub cancelled_inflight: usize,
    pub promoted_loop_blocks: usize,
    pub urgent_requests: Vec<PrefetchRequest>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopWrapPreloadPlan {
    pub loop_start_block: u64,
    pub staged_tracks: BTreeSet<u64>,
    pub requests: Vec<PrefetchRequest>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackStepReport {
    pub frames_requested: u32,
    pub tracks_played: usize,
    pub tracks_underrun: BTreeSet<u64>,
    pub silent_frames_emitted: u64,
    pub fade_out_frames_applied: u64,
    pub loop_wrapped: bool,
    pub promoted_loop_blocks: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnderrunTrackStats {
    pub track_id: u64,
    pub underrun_events: u64,
    pub silent_frames: u64,
    pub consecutive_underrun_blocks: u32,
    pub in_silence_degradation: bool,
    pub underrun_ratio_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnderrunSummary {
    pub total_underrun_events: u64,
    pub total_silent_frames: u64,
    pub degraded_tracks: BTreeSet<u64>,
    pub per_track: BTreeMap<u64, UnderrunTrackStats>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackHealthSnapshot {
    pub track_id: u64,
    pub epoch: u64,
    pub playhead_frame: u64,
    pub remaining_playable_ms: u64,
    pub ready_block_count: usize,
    pub inflight_block_count: usize,
    pub loop_preload_count: usize,
    pub in_silence_degradation: bool,
    pub underrun_events: u64,
    pub total_bytes_fetched: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchedulerMetrics {
    pub track_count: usize,
    pub global_epoch: u64,
    pub tick_counter: u64,
    pub total_bytes_scheduled: u64,
    pub total_throttled_ticks: u64,
    pub total_stale_completions_dropped: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackRingBuffer {
    pub spec: TrackStreamSpec,
    pub epoch: u64,
    pub playhead_frame: u64,
    pub slots: Vec<RingSlot>,
    pub ready_blocks: BTreeSet<u64>,
    pub inflight_blocks: BTreeSet<u64>,
    pub loop_preload_ready: BTreeMap<u64, u64>,
    pub loop_preload_inflight: BTreeSet<u64>,
    pub underrun_events: u64,
    pub underrun_silent_frames: u64,
    pub consecutive_underrun_blocks: u32,
    pub in_silence_degradation: bool,
    pub total_frames_played: u64,
    pub total_bytes_fetched: u64,
}

impl TrackRingBuffer {
    fn new(spec: TrackStreamSpec, ring_slot_count: usize, epoch: u64) -> Self {
        let mut slots = Vec::with_capacity(ring_slot_count);
        for slot_index in 0..ring_slot_count {
            slots.push(RingSlot {
                slot_index,
                block_index: None,
                epoch,
                byte_size: 0,
                state: SlotState::Empty,
                is_loop_mirror: false,
            });
        }
        Self {
            spec,
            epoch,
            playhead_frame: 0,
            slots,
            ready_blocks: BTreeSet::new(),
            inflight_blocks: BTreeSet::new(),
            loop_preload_ready: BTreeMap::new(),
            loop_preload_inflight: BTreeSet::new(),
            underrun_events: 0,
            underrun_silent_frames: 0,
            consecutive_underrun_blocks: 0,
            in_silence_degradation: false,
            total_frames_played: 0,
            total_bytes_fetched: 0,
        }
    }

    pub fn total_blocks(&self, frames_per_block: u32) -> u64 {
        let block_frames = u64::from(frames_per_block);
        if block_frames == 0 {
            return 0;
        }
        self.spec.total_frames.div_ceil(block_frames)
    }

    pub fn block_byte_size(&self, frames_per_block: u32) -> u64 {
        u64::from(frames_per_block)
            .saturating_mul(u64::from(self.spec.channels))
            .saturating_mul(u64::from(self.spec.bytes_per_sample))
    }

    pub fn current_block_index(&self, frames_per_block: u32) -> u64 {
        let block_frames = u64::from(frames_per_block);
        if block_frames == 0 {
            return 0;
        }
        self.playhead_frame / block_frames
    }

    pub fn buffered_ahead_frames(
        &self,
        frames_per_block: u32,
        loop_region: Option<LoopRegion>,
    ) -> u64 {
        if self.playhead_frame >= self.spec.total_frames {
            return 0;
        }
        let block_frames = u64::from(frames_per_block);
        if block_frames == 0 {
            return 0;
        }
        let total_blocks = self.total_blocks(frames_per_block);
        let start_block = self.playhead_frame / block_frames;
        let offset_in_block = self.playhead_frame % block_frames;

        let effective_end_frame = match loop_region {
            Some(region) if region.enabled && self.playhead_frame < region.end_frame => {
                region.end_frame.min(self.spec.total_frames)
            }
            _ => self.spec.total_frames,
        };

        let mut contiguous_frames = 0_u64;
        let mut cursor_block = start_block;
        while cursor_block < total_blocks {
            let block_start = cursor_block.saturating_mul(block_frames);
            if block_start >= effective_end_frame {
                break;
            }
            if !self.ready_blocks.contains(&cursor_block) {
                return contiguous_frames;
            }
            let block_end = block_start
                .saturating_add(block_frames)
                .min(effective_end_frame);
            let available = if cursor_block == start_block {
                block_end.saturating_sub(block_start.saturating_add(offset_in_block))
            } else {
                block_end.saturating_sub(block_start)
            };
            contiguous_frames = contiguous_frames.saturating_add(available);
            cursor_block = cursor_block.saturating_add(1);
        }

        if let Some(region) = loop_region
            && region.enabled
            && self.playhead_frame < region.end_frame
            && !self.loop_preload_ready.is_empty()
        {
            let loop_start_block = region.start_frame / block_frames;
            let loop_offset = region.start_frame % block_frames;
            let mut wrap_block = loop_start_block;
            while wrap_block < total_blocks {
                let block_start = wrap_block.saturating_mul(block_frames);
                if block_start >= region.end_frame.min(self.spec.total_frames) {
                    break;
                }
                if !self.loop_preload_ready.contains_key(&wrap_block) {
                    break;
                }
                let block_end = block_start
                    .saturating_add(block_frames)
                    .min(region.end_frame.min(self.spec.total_frames));
                let available = if wrap_block == loop_start_block {
                    block_end.saturating_sub(block_start.saturating_add(loop_offset))
                } else {
                    block_end.saturating_sub(block_start)
                };
                contiguous_frames = contiguous_frames.saturating_add(available);
                wrap_block = wrap_block.saturating_add(1);
            }
        }

        contiguous_frames
    }

    pub fn remaining_playable_ms(
        &self,
        config: &RingPrefetchConfig,
        loop_region: Option<LoopRegion>,
    ) -> u64 {
        let frames = self.buffered_ahead_frames(config.frames_per_block, loop_region);
        let rate = u64::from(config.sample_rate_hz);
        if rate == 0 {
            return 0;
        }
        frames.saturating_mul(1_000) / rate
    }

    pub fn needs_prefetch(
        &self,
        config: &RingPrefetchConfig,
        loop_region: Option<LoopRegion>,
    ) -> bool {
        if self.spec.muted || self.playhead_frame >= self.spec.total_frames {
            return false;
        }
        self.remaining_playable_ms(config, loop_region) <= u64::from(config.low_watermark_ms)
    }

    fn reserve_slot(
        &mut self,
        block_index: u64,
        byte_size: u64,
        current_block: u64,
    ) -> Result<usize, DiskStreamError> {
        let capacity = self.slots.len();
        if capacity == 0 {
            return Err(DiskStreamError::SlotCapacityExhausted {
                track_id: self.spec.track_id,
                ring_capacity: 0,
            });
        }
        let target_slot = (block_index as usize) % capacity;
        let existing_busy = match self.slots[target_slot].state {
            SlotState::Ready | SlotState::Prefetching => {
                match self.slots[target_slot].block_index {
                    Some(existing_block) => {
                        existing_block >= current_block && existing_block != block_index
                    }
                    None => false,
                }
            }
            SlotState::Empty | SlotState::Consumed | SlotState::Stale => false,
        };
        if existing_busy {
            return Err(DiskStreamError::SlotCapacityExhausted {
                track_id: self.spec.track_id,
                ring_capacity: capacity,
            });
        }
        if let Some(old_block) = self.slots[target_slot].block_index {
            self.ready_blocks.remove(&old_block);
            self.inflight_blocks.remove(&old_block);
        }
        self.slots[target_slot] = RingSlot {
            slot_index: target_slot,
            block_index: Some(block_index),
            epoch: self.epoch,
            byte_size,
            state: SlotState::Prefetching,
            is_loop_mirror: false,
        };
        self.inflight_blocks.insert(block_index);
        Ok(target_slot)
    }

    fn promote_loop_preload_into_ring(&mut self, frames_per_block: u32) -> usize {
        let capacity = self.slots.len();
        if capacity == 0 || self.loop_preload_ready.is_empty() {
            return 0;
        }
        let current_block = self.current_block_index(frames_per_block);
        let staged: Vec<(u64, u64)> = self
            .loop_preload_ready
            .iter()
            .map(|(block, bytes)| (*block, *bytes))
            .collect();
        let mut promoted = 0_usize;
        for (block_index, byte_size) in staged {
            if block_index < current_block {
                continue;
            }
            let slot_idx = (block_index as usize) % capacity;
            if let Some(old_block) = self.slots[slot_idx].block_index
                && old_block != block_index
            {
                self.ready_blocks.remove(&old_block);
                self.inflight_blocks.remove(&old_block);
            }
            self.slots[slot_idx] = RingSlot {
                slot_index: slot_idx,
                block_index: Some(block_index),
                epoch: self.epoch,
                byte_size,
                state: SlotState::Ready,
                is_loop_mirror: true,
            };
            self.inflight_blocks.remove(&block_index);
            self.ready_blocks.insert(block_index);
            promoted = promoted.saturating_add(1);
        }
        promoted
    }
}

#[derive(Debug, Clone)]
pub struct DiskStreamingRingScheduler {
    config: RingPrefetchConfig,
    tracks: BTreeMap<u64, TrackRingBuffer>,
    loop_region: Option<LoopRegion>,
    global_epoch: u64,
    tick_counter: u64,
    total_bytes_scheduled: u64,
    total_throttled_ticks: u64,
    total_stale_completions_dropped: u64,
}

impl DiskStreamingRingScheduler {
    pub fn new(config: RingPrefetchConfig) -> Result<Self, DiskStreamError> {
        config.validate()?;
        Ok(Self {
            config,
            tracks: BTreeMap::new(),
            loop_region: None,
            global_epoch: 1,
            tick_counter: 0,
            total_bytes_scheduled: 0,
            total_throttled_ticks: 0,
            total_stale_completions_dropped: 0,
        })
    }

    pub fn config(&self) -> &RingPrefetchConfig {
        &self.config
    }

    pub fn loop_region(&self) -> Option<LoopRegion> {
        self.loop_region
    }

    pub fn register_track(&mut self, spec: TrackStreamSpec) -> Result<(), DiskStreamError> {
        spec.validate()?;
        if self.tracks.contains_key(&spec.track_id) {
            return Err(DiskStreamError::TrackAlreadyExists(spec.track_id));
        }
        let buffer = TrackRingBuffer::new(spec, self.config.ring_slot_count, self.global_epoch);
        self.tracks.insert(buffer.spec.track_id, buffer);
        Ok(())
    }

    pub fn unregister_track(&mut self, track_id: u64) -> Result<(), DiskStreamError> {
        match self.tracks.remove(&track_id) {
            Some(_) => Ok(()),
            None => Err(DiskStreamError::TrackNotFound(track_id)),
        }
    }

    pub fn set_track_muted(&mut self, track_id: u64, muted: bool) -> Result<(), DiskStreamError> {
        match self.tracks.get_mut(&track_id) {
            Some(track) => {
                track.spec.muted = muted;
                Ok(())
            }
            None => Err(DiskStreamError::TrackNotFound(track_id)),
        }
    }

    pub fn set_loop_region(
        &mut self,
        start_frame: u64,
        end_frame: u64,
        enabled: bool,
    ) -> Result<LoopWrapPreloadPlan, DiskStreamError> {
        if start_frame >= end_frame {
            return Err(DiskStreamError::InvalidLoopRange {
                start_frame,
                end_frame,
            });
        }
        self.loop_region = Some(LoopRegion {
            start_frame,
            end_frame,
            enabled,
        });

        let block_frames = u64::from(self.config.frames_per_block);
        let loop_start_block = start_frame / block_frames;
        let mut staged_tracks = BTreeSet::new();
        let mut requests = Vec::new();

        if enabled && self.config.loop_preload_blocks > 0 {
            for track in self.tracks.values_mut() {
                track.loop_preload_ready.clear();
                track.loop_preload_inflight.clear();
                if track.spec.muted || start_frame >= track.spec.total_frames {
                    continue;
                }
                let total_blocks = track.total_blocks(self.config.frames_per_block);
                let byte_size = track.block_byte_size(self.config.frames_per_block);
                let remaining_ms = track.remaining_playable_ms(&self.config, self.loop_region);
                let mut added_for_track = false;
                for offset in 0..self.config.loop_preload_blocks {
                    let block_index = loop_start_block.saturating_add(offset as u64);
                    if block_index >= total_blocks {
                        break;
                    }
                    let block_start = block_index.saturating_mul(block_frames);
                    if block_start >= end_frame {
                        break;
                    }
                    track.loop_preload_inflight.insert(block_index);
                    requests.push(PrefetchRequest {
                        track_id: track.spec.track_id,
                        block_index,
                        epoch: track.epoch,
                        byte_size,
                        remaining_playable_ms: remaining_ms,
                        priority_weight: track.spec.priority_weight,
                        reason: PrefetchReason::LoopWrapDoubleBuffer,
                        is_loop_mirror: true,
                    });
                    added_for_track = true;
                }
                if added_for_track {
                    staged_tracks.insert(track.spec.track_id);
                }
            }
        }

        Ok(LoopWrapPreloadPlan {
            loop_start_block,
            staged_tracks,
            requests,
        })
    }

    pub fn clear_loop_region(&mut self) {
        self.loop_region = None;
        for track in self.tracks.values_mut() {
            track.loop_preload_ready.clear();
            track.loop_preload_inflight.clear();
        }
    }

    pub fn plan_prefetch_tick(&mut self) -> IoScheduleBatch {
        self.tick_counter = self.tick_counter.saturating_add(1);
        let tick_budget_bytes = self.config.tick_byte_budget();
        let block_frames = u64::from(self.config.frames_per_block);
        let block_ms = self.config.block_duration_ms().max(1);
        let target_blocks_ahead = (u64::from(self.config.target_watermark_ms).div_ceil(block_ms)
            as usize)
            .clamp(1, self.config.ring_slot_count);

        let mut candidates: Vec<PrefetchRequest> = Vec::new();

        for track in self.tracks.values() {
            if track.spec.muted || track.playhead_frame >= track.spec.total_frames {
                continue;
            }
            let remaining_ms = track.remaining_playable_ms(&self.config, self.loop_region);
            let total_blocks = track.total_blocks(self.config.frames_per_block);
            let current_block = track.current_block_index(self.config.frames_per_block);
            let byte_size = track.block_byte_size(self.config.frames_per_block);

            if remaining_ms <= u64::from(self.config.low_watermark_ms) {
                let reason = if remaining_ms == 0 && track.ready_blocks.is_empty() {
                    if track.epoch > 1 {
                        PrefetchReason::InstantSeek
                    } else {
                        PrefetchReason::Warmup
                    }
                } else {
                    PrefetchReason::LowWatermark
                };

                for offset in 0..target_blocks_ahead {
                    let block_index = current_block.saturating_add(offset as u64);
                    if block_index >= total_blocks {
                        break;
                    }
                    if let Some(region) = self.loop_region
                        && region.enabled
                        && track.playhead_frame < region.end_frame
                        && block_index.saturating_mul(block_frames) >= region.end_frame
                    {
                        break;
                    }
                    if track.ready_blocks.contains(&block_index)
                        || track.inflight_blocks.contains(&block_index)
                    {
                        continue;
                    }
                    candidates.push(PrefetchRequest {
                        track_id: track.spec.track_id,
                        block_index,
                        epoch: track.epoch,
                        byte_size,
                        remaining_playable_ms: remaining_ms,
                        priority_weight: track.spec.priority_weight,
                        reason,
                        is_loop_mirror: false,
                    });
                }
            }

            if let Some(region) = self.loop_region
                && region.enabled
                && self.config.loop_preload_blocks > 0
                && track.playhead_frame < region.end_frame
                && region.start_frame < track.spec.total_frames
            {
                let frames_to_loop_end = region.end_frame.saturating_sub(track.playhead_frame);
                let ms_to_loop_end = frames_to_loop_end.saturating_mul(1_000)
                    / u64::from(self.config.sample_rate_hz);
                if ms_to_loop_end <= u64::from(self.config.target_watermark_ms) {
                    let loop_start_block = region.start_frame / block_frames;
                    for offset in 0..self.config.loop_preload_blocks {
                        let block_index = loop_start_block.saturating_add(offset as u64);
                        if block_index >= total_blocks {
                            break;
                        }
                        if block_index.saturating_mul(block_frames) >= region.end_frame {
                            break;
                        }
                        if track.loop_preload_ready.contains_key(&block_index)
                            || track.loop_preload_inflight.contains(&block_index)
                        {
                            continue;
                        }
                        candidates.push(PrefetchRequest {
                            track_id: track.spec.track_id,
                            block_index,
                            epoch: track.epoch,
                            byte_size,
                            remaining_playable_ms: ms_to_loop_end,
                            priority_weight: track.spec.priority_weight,
                            reason: PrefetchReason::LoopWrapDoubleBuffer,
                            is_loop_mirror: true,
                        });
                    }
                }
            }
        }

        candidates.sort_by_key(|req| {
            (
                req.remaining_playable_ms,
                req.reason,
                Reverse(req.priority_weight),
                req.track_id,
                req.block_index,
            )
        });

        let mut allocated_bytes = 0_u64;
        let mut deferred_requests = 0_usize;
        let mut dispatched = Vec::new();

        for req in candidates {
            if allocated_bytes.saturating_add(req.byte_size) > tick_budget_bytes {
                deferred_requests = deferred_requests.saturating_add(1);
                continue;
            }
            if let Some(track) = self.tracks.get_mut(&req.track_id) {
                if req.is_loop_mirror {
                    track.loop_preload_inflight.insert(req.block_index);
                    allocated_bytes = allocated_bytes.saturating_add(req.byte_size);
                    dispatched.push(req);
                } else {
                    let current_block = track.current_block_index(self.config.frames_per_block);
                    if track
                        .reserve_slot(req.block_index, req.byte_size, current_block)
                        .is_ok()
                    {
                        allocated_bytes = allocated_bytes.saturating_add(req.byte_size);
                        dispatched.push(req);
                    } else {
                        deferred_requests = deferred_requests.saturating_add(1);
                    }
                }
            }
        }

        let throttled = deferred_requests > 0;
        if throttled {
            self.total_throttled_ticks = self.total_throttled_ticks.saturating_add(1);
        }
        self.total_bytes_scheduled = self.total_bytes_scheduled.saturating_add(allocated_bytes);

        IoScheduleBatch {
            tick_index: self.tick_counter,
            tick_budget_bytes,
            allocated_bytes,
            deferred_requests,
            throttled,
            dispatched,
        }
    }

    pub fn complete_prefetch(
        &mut self,
        track_id: u64,
        block_index: u64,
        epoch: u64,
        is_loop_mirror: bool,
    ) -> Result<bool, DiskStreamError> {
        let frames_per_block = self.config.frames_per_block;
        let track = match self.tracks.get_mut(&track_id) {
            Some(t) => t,
            None => return Err(DiskStreamError::TrackNotFound(track_id)),
        };

        let total_blocks = track.total_blocks(frames_per_block);
        if block_index >= total_blocks {
            return Err(DiskStreamError::InvalidBlockRange {
                track_id,
                block_index,
                total_blocks,
            });
        }

        if epoch < track.epoch {
            self.total_stale_completions_dropped =
                self.total_stale_completions_dropped.saturating_add(1);
            return Ok(false);
        }

        let byte_size = track.block_byte_size(frames_per_block);
        if is_loop_mirror {
            track.loop_preload_inflight.remove(&block_index);
            track.loop_preload_ready.insert(block_index, byte_size);
            track.total_bytes_fetched = track.total_bytes_fetched.saturating_add(byte_size);
            return Ok(true);
        }

        let capacity = track.slots.len();
        if capacity == 0 {
            return Err(DiskStreamError::SlotCapacityExhausted {
                track_id,
                ring_capacity: 0,
            });
        }
        let slot_idx = (block_index as usize) % capacity;
        track.inflight_blocks.remove(&block_index);
        track.ready_blocks.insert(block_index);
        track.slots[slot_idx] = RingSlot {
            slot_index: slot_idx,
            block_index: Some(block_index),
            epoch: track.epoch,
            byte_size,
            state: SlotState::Ready,
            is_loop_mirror: false,
        };
        track.total_bytes_fetched = track.total_bytes_fetched.saturating_add(byte_size);
        Ok(true)
    }

    pub fn seek_playhead(&mut self, target_frame: u64) -> Result<SeekPlan, DiskStreamError> {
        let max_frames = self
            .tracks
            .values()
            .map(|t| t.spec.total_frames)
            .max()
            .map_or(0, |v| v);
        if !self.tracks.is_empty() && target_frame > max_frames {
            return Err(DiskStreamError::InvalidSeekTarget {
                frame: target_frame,
                limit_frames: max_frames,
            });
        }

        self.global_epoch = self.global_epoch.saturating_add(1);
        let new_epoch = self.global_epoch;
        let frames_per_block = self.config.frames_per_block;
        let mut invalidated_slots = 0_usize;
        let mut cancelled_inflight = 0_usize;
        let mut promoted_loop_blocks = 0_usize;
        let mut urgent_requests = Vec::new();

        let is_loop_start_seek = match self.loop_region {
            Some(region) if region.enabled => target_frame == region.start_frame,
            _ => false,
        };

        for track in self.tracks.values_mut() {
            track.epoch = new_epoch;
            track.playhead_frame = target_frame.min(track.spec.total_frames);
            cancelled_inflight = cancelled_inflight.saturating_add(track.inflight_blocks.len());
            track.inflight_blocks.clear();
            track.ready_blocks.clear();
            track.consecutive_underrun_blocks = 0;
            track.in_silence_degradation = false;

            for slot in &mut track.slots {
                if slot.state != SlotState::Empty {
                    invalidated_slots = invalidated_slots.saturating_add(1);
                    slot.state = SlotState::Stale;
                    slot.block_index = None;
                    slot.epoch = new_epoch;
                    slot.byte_size = 0;
                    slot.is_loop_mirror = false;
                }
            }

            if is_loop_start_seek && !track.loop_preload_ready.is_empty() {
                let promoted = track.promote_loop_preload_into_ring(frames_per_block);
                promoted_loop_blocks = promoted_loop_blocks.saturating_add(promoted);
            }

            if track.spec.muted || track.playhead_frame >= track.spec.total_frames {
                continue;
            }

            let current_block = track.current_block_index(frames_per_block);
            let total_blocks = track.total_blocks(frames_per_block);
            let byte_size = track.block_byte_size(frames_per_block);
            let seek_prefetch_blocks = self.config.ring_slot_count.min(2);

            for offset in 0..seek_prefetch_blocks {
                let block_index = current_block.saturating_add(offset as u64);
                if block_index >= total_blocks {
                    break;
                }
                if track.ready_blocks.contains(&block_index) {
                    continue;
                }
                if track
                    .reserve_slot(block_index, byte_size, current_block)
                    .is_ok()
                {
                    urgent_requests.push(PrefetchRequest {
                        track_id: track.spec.track_id,
                        block_index,
                        epoch: new_epoch,
                        byte_size,
                        remaining_playable_ms: 0,
                        priority_weight: track.spec.priority_weight,
                        reason: PrefetchReason::InstantSeek,
                        is_loop_mirror: false,
                    });
                }
            }
        }

        urgent_requests
            .sort_by_key(|req| (Reverse(req.priority_weight), req.track_id, req.block_index));

        Ok(SeekPlan {
            target_frame,
            new_epoch,
            invalidated_slots,
            cancelled_inflight,
            promoted_loop_blocks,
            urgent_requests,
        })
    }

    pub fn advance_playback(&mut self, frames: u32) -> Result<PlaybackStepReport, DiskStreamError> {
        if frames == 0 {
            return Err(DiskStreamError::InvalidConfig(
                "单步推进采样帧数必须大于 0".to_string(),
            ));
        }

        let frames_per_block = self.config.frames_per_block;
        let block_frames = u64::from(frames_per_block);
        let step_frames = u64::from(frames);
        let mut tracks_played = 0_usize;
        let mut tracks_underrun = BTreeSet::new();
        let mut silent_frames_emitted = 0_u64;
        let mut fade_out_frames_applied = 0_u64;
        let mut loop_wrapped = false;
        let mut promoted_loop_blocks = 0_usize;

        for track in self.tracks.values_mut() {
            if track.spec.muted || track.playhead_frame >= track.spec.total_frames {
                continue;
            }
            tracks_played = tracks_played.saturating_add(1);

            let mut remaining = step_frames;
            let mut had_underrun_this_step = false;
            let mut missing_frames_this_step = 0_u64;

            while remaining > 0 && track.playhead_frame < track.spec.total_frames {
                let active_limit = match self.loop_region {
                    Some(region) if region.enabled && track.playhead_frame < region.end_frame => {
                        region.end_frame.min(track.spec.total_frames)
                    }
                    _ => track.spec.total_frames,
                };
                let block_index = track.playhead_frame / block_frames;
                let block_end = block_index
                    .saturating_add(1)
                    .saturating_mul(block_frames)
                    .min(active_limit);
                let chunk = remaining.min(block_end.saturating_sub(track.playhead_frame));
                if chunk == 0 {
                    break;
                }

                if track.ready_blocks.contains(&block_index) {
                    track.playhead_frame = track.playhead_frame.saturating_add(chunk);
                    if track.playhead_frame >= block_end && track.playhead_frame % block_frames == 0
                    {
                        track.ready_blocks.remove(&block_index);
                        let slot_idx = (block_index as usize) % track.slots.len();
                        if track.slots[slot_idx].block_index == Some(block_index) {
                            track.slots[slot_idx].state = SlotState::Consumed;
                        }
                    }
                } else {
                    had_underrun_this_step = true;
                    missing_frames_this_step = missing_frames_this_step.saturating_add(chunk);
                    track.playhead_frame = track.playhead_frame.saturating_add(chunk);
                }

                track.total_frames_played = track.total_frames_played.saturating_add(chunk);
                remaining = remaining.saturating_sub(chunk);

                if let Some(region) = self.loop_region
                    && region.enabled
                    && track.playhead_frame >= region.end_frame
                {
                    loop_wrapped = true;
                    track.playhead_frame = region.start_frame.min(track.spec.total_frames);
                    let promoted = track.promote_loop_preload_into_ring(frames_per_block);
                    promoted_loop_blocks = promoted_loop_blocks.saturating_add(promoted);
                }
            }

            if had_underrun_this_step {
                let was_degraded = track.in_silence_degradation;
                track.underrun_events = track.underrun_events.saturating_add(1);
                track.underrun_silent_frames = track
                    .underrun_silent_frames
                    .saturating_add(missing_frames_this_step);
                track.consecutive_underrun_blocks =
                    track.consecutive_underrun_blocks.saturating_add(1);
                track.in_silence_degradation = true;
                tracks_underrun.insert(track.spec.track_id);
                silent_frames_emitted =
                    silent_frames_emitted.saturating_add(missing_frames_this_step);
                if !was_degraded {
                    let fade = u64::from(self.config.underrun_fade_out_frames)
                        .min(missing_frames_this_step);
                    fade_out_frames_applied = fade_out_frames_applied.saturating_add(fade);
                }
            } else {
                track.consecutive_underrun_blocks = 0;
                track.in_silence_degradation = false;
            }
        }

        Ok(PlaybackStepReport {
            frames_requested: frames,
            tracks_played,
            tracks_underrun,
            silent_frames_emitted,
            fade_out_frames_applied,
            loop_wrapped,
            promoted_loop_blocks,
        })
    }

    pub fn underrun_summary(&self) -> UnderrunSummary {
        let mut total_underrun_events = 0_u64;
        let mut total_silent_frames = 0_u64;
        let mut degraded_tracks = BTreeSet::new();
        let mut per_track = BTreeMap::new();

        for (track_id, track) in &self.tracks {
            total_underrun_events = total_underrun_events.saturating_add(track.underrun_events);
            total_silent_frames = total_silent_frames.saturating_add(track.underrun_silent_frames);
            if track.in_silence_degradation {
                degraded_tracks.insert(*track_id);
            }
            let ratio_bps = if track.total_frames_played == 0 {
                0
            } else {
                let raw =
                    track.underrun_silent_frames.saturating_mul(10_000) / track.total_frames_played;
                raw.min(10_000) as u32
            };
            per_track.insert(
                *track_id,
                UnderrunTrackStats {
                    track_id: *track_id,
                    underrun_events: track.underrun_events,
                    silent_frames: track.underrun_silent_frames,
                    consecutive_underrun_blocks: track.consecutive_underrun_blocks,
                    in_silence_degradation: track.in_silence_degradation,
                    underrun_ratio_bps: ratio_bps,
                },
            );
        }

        UnderrunSummary {
            total_underrun_events,
            total_silent_frames,
            degraded_tracks,
            per_track,
        }
    }

    pub fn track_snapshot(&self, track_id: u64) -> Result<TrackHealthSnapshot, DiskStreamError> {
        let track = match self.tracks.get(&track_id) {
            Some(t) => t,
            None => return Err(DiskStreamError::TrackNotFound(track_id)),
        };
        Ok(TrackHealthSnapshot {
            track_id,
            epoch: track.epoch,
            playhead_frame: track.playhead_frame,
            remaining_playable_ms: track.remaining_playable_ms(&self.config, self.loop_region),
            ready_block_count: track.ready_blocks.len(),
            inflight_block_count: track.inflight_blocks.len(),
            loop_preload_count: track.loop_preload_ready.len(),
            in_silence_degradation: track.in_silence_degradation,
            underrun_events: track.underrun_events,
            total_bytes_fetched: track.total_bytes_fetched,
        })
    }

    pub fn scheduler_metrics(&self) -> SchedulerMetrics {
        SchedulerMetrics {
            track_count: self.tracks.len(),
            global_epoch: self.global_epoch,
            tick_counter: self.tick_counter,
            total_bytes_scheduled: self.total_bytes_scheduled,
            total_throttled_ticks: self.total_throttled_ticks,
            total_stale_completions_dropped: self.total_stale_completions_dropped,
        }
    }
}

#[cfg(test)]
mod tests;
