use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrefetchError {
    InvalidConfig(String),
    TrackNotFound(u64),
    DuplicateTrack(u64),
    InvalidWindow {
        start_frame: u64,
        end_frame: u64,
    },
    BufferPoolExhausted {
        required_bytes: u64,
        available_bytes: u64,
    },
    InvalidPlaybackRate(i32),
    SlotNotFound {
        track_id: u64,
        block_index: u64,
    },
    ArithmeticOverflow,
}

impl fmt::Display for PrefetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "预读配置无效：{msg}"),
            Self::TrackNotFound(id) => write!(f, "未找到音轨：{id}"),
            Self::DuplicateTrack(id) => write!(f, "音轨已存在，无法重复注册：{id}"),
            Self::InvalidWindow {
                start_frame,
                end_frame,
            } => write!(
                f,
                "无效时间窗口：起始帧 {start_frame} 大于或等于结束帧 {end_frame}"
            ),
            Self::BufferPoolExhausted {
                required_bytes,
                available_bytes,
            } => write!(
                f,
                "预读缓冲池容量不足：需要 {required_bytes} 字节，可用 {available_bytes} 字节"
            ),
            Self::InvalidPlaybackRate(rate) => {
                write!(f, "播放速率千分比超出允许范围：{rate}")
            }
            Self::SlotNotFound {
                track_id,
                block_index,
            } => write!(f, "未找到缓冲槽位：音轨 {track_id}，块序号 {block_index}"),
            Self::ArithmeticOverflow => write!(f, "缓冲区调度计算发生整数溢出"),
        }
    }
}

impl Error for PrefetchError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiskTier {
    Nvme,
    Ssd,
    Hdd,
    NetworkShare,
}

impl DiskTier {
    pub fn default_lookahead_blocks(self) -> u64 {
        match self {
            Self::Nvme => 4,
            Self::Ssd => 6,
            Self::Hdd => 12,
            Self::NetworkShare => 16,
        }
    }

    pub fn seek_penalty_weight(self) -> u64 {
        match self {
            Self::Nvme => 1,
            Self::Ssd => 2,
            Self::Hdd => 6,
            Self::NetworkShare => 10,
        }
    }

    pub fn recommended_max_inflight(self) -> usize {
        match self {
            Self::Nvme => 32,
            Self::Ssd => 16,
            Self::Hdd => 4,
            Self::NetworkShare => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackPriority {
    Background,
    Normal,
    High,
    Critical,
}

impl TrackPriority {
    pub fn urgency_base(self) -> u64 {
        match self {
            Self::Background => 100,
            Self::Normal => 400,
            Self::High => 800,
            Self::Critical => 1600,
        }
    }

    pub fn lookahead_multiplier(self) -> u64 {
        match self {
            Self::Background => 1,
            Self::Normal => 1,
            Self::High => 2,
            Self::Critical => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamDirection {
    Forward,
    Reverse,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockState {
    Empty,
    Queued,
    Loading,
    Ready,
    Pinned,
    Evicting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefetchActionKind {
    IssueRead,
    PromoteUrgent,
    EvictCold,
    HoldReady,
    SkipMuted,
    CancelStale,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefetchConfig {
    pub sample_rate_hz: u32,
    pub block_frames: u64,
    pub max_pool_bytes: u64,
    pub max_inflight_reads: usize,
    pub low_watermark_permille: u16,
    pub high_watermark_permille: u16,
    pub disk_tier: DiskTier,
    pub loop_enabled: bool,
    pub loop_start_frame: u64,
    pub loop_end_frame: u64,
    pub playback_rate_permille: i32,
    pub bytes_per_sample: u16,
}

impl PrefetchConfig {
    pub fn validate(&self) -> Result<(), PrefetchError> {
        if self.sample_rate_hz == 0 || self.sample_rate_hz > 384_000 {
            return Err(PrefetchError::InvalidConfig(
                "采样率必须在 1 到 384000 Hz 之间".to_string(),
            ));
        }
        if self.block_frames < 256 || !self.block_frames.is_power_of_two() {
            return Err(PrefetchError::InvalidConfig(
                "预读块帧数必须不小于 256 且为 2 的幂".to_string(),
            ));
        }
        if !matches!(self.bytes_per_sample, 2 | 3 | 4) {
            return Err(PrefetchError::InvalidConfig(
                "每采样字节数仅支持 2、3 或 4".to_string(),
            ));
        }
        let min_block_bytes = self.block_bytes(2)?;
        if self.max_pool_bytes < min_block_bytes {
            return Err(PrefetchError::InvalidConfig(
                "缓冲池上限至少需容纳一个立体声预读块".to_string(),
            ));
        }
        if self.max_inflight_reads == 0 {
            return Err(PrefetchError::InvalidConfig(
                "最大并发预读请求数必须大于 0".to_string(),
            ));
        }
        if self.low_watermark_permille == 0 || self.low_watermark_permille >= 1000 {
            return Err(PrefetchError::InvalidConfig(
                "低水位千分比必须在 1 到 999 之间".to_string(),
            ));
        }
        if self.high_watermark_permille <= self.low_watermark_permille
            || self.high_watermark_permille > 1000
        {
            return Err(PrefetchError::InvalidConfig(
                "高水位千分比必须大于低水位且不超过 1000".to_string(),
            ));
        }
        if self.loop_enabled && self.loop_end_frame <= self.loop_start_frame {
            return Err(PrefetchError::InvalidWindow {
                start_frame: self.loop_start_frame,
                end_frame: self.loop_end_frame,
            });
        }
        if self.playback_rate_permille < -8000 || self.playback_rate_permille > 8000 {
            return Err(PrefetchError::InvalidPlaybackRate(
                self.playback_rate_permille,
            ));
        }
        Ok(())
    }

    pub fn block_bytes(&self, channels: u16) -> Result<u64, PrefetchError> {
        if channels == 0 || channels > 64 {
            return Err(PrefetchError::InvalidConfig(
                "声道数必须在 1 到 64 之间".to_string(),
            ));
        }
        self.block_frames
            .checked_mul(u64::from(channels))
            .and_then(|v| v.checked_mul(u64::from(self.bytes_per_sample)))
            .ok_or(PrefetchError::ArithmeticOverflow)
    }

    pub fn effective_pool_limit_bytes(&self) -> u64 {
        let ratio = u128::from(self.high_watermark_permille);
        let max_bytes = u128::from(self.max_pool_bytes);
        ((max_bytes * ratio) / 1000) as u64
    }

    pub fn low_watermark_bytes(&self) -> u64 {
        let ratio = u128::from(self.low_watermark_permille);
        let max_bytes = u128::from(self.max_pool_bytes);
        ((max_bytes * ratio) / 1000) as u64
    }

    pub fn lookahead_blocks_for(&self, priority: TrackPriority, direction: StreamDirection) -> u64 {
        if direction == StreamDirection::Paused {
            return 1;
        }
        let base = self.disk_tier.default_lookahead_blocks();
        let speed_abs = self.playback_rate_permille.unsigned_abs().max(1000) as u64;
        let speed_factor = speed_abs.div_ceil(1000);
        base.saturating_mul(priority.lookahead_multiplier())
            .saturating_mul(speed_factor)
            .min(64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackStreamSpec {
    pub track_id: u64,
    pub channels: u16,
    pub priority: TrackPriority,
    pub muted: bool,
    pub soloed: bool,
    pub clip_start_frame: u64,
    pub clip_end_frame: u64,
}

impl TrackStreamSpec {
    pub fn validate(&self) -> Result<(), PrefetchError> {
        if self.channels == 0 || self.channels > 64 {
            return Err(PrefetchError::InvalidConfig(
                "音轨声道数必须在 1 到 64 之间".to_string(),
            ));
        }
        if self.clip_end_frame <= self.clip_start_frame {
            return Err(PrefetchError::InvalidWindow {
                start_frame: self.clip_start_frame,
                end_frame: self.clip_end_frame,
            });
        }
        Ok(())
    }

    pub fn is_audible(&self, any_solo: bool) -> bool {
        if any_solo { self.soloed } else { !self.muted }
    }

    pub fn effective_priority(&self, any_solo: bool) -> TrackPriority {
        if any_solo && self.soloed {
            TrackPriority::Critical
        } else if !self.is_audible(any_solo) {
            TrackPriority::Background
        } else {
            self.priority
        }
    }

    pub fn overlaps_window(&self, start_frame: u64, end_frame: u64) -> bool {
        start_frame < self.clip_end_frame && end_frame > self.clip_start_frame
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BufferSlotKey {
    pub track_id: u64,
    pub block_index: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferSlot {
    pub key: BufferSlotKey,
    pub state: BlockState,
    pub byte_len: u64,
    pub last_access_tick: u64,
    pub read_revision: u64,
    pub distance_blocks: u64,
    pub pin_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefetchAction {
    pub kind: PrefetchActionKind,
    pub track_id: u64,
    pub block_index: u64,
    pub start_frame: u64,
    pub end_frame: u64,
    pub byte_len: u64,
    pub urgency_score: u64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnderrunRisk {
    pub track_id: u64,
    pub missing_block_index: u64,
    pub frames_until_playback: u64,
    pub severity_permille: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleReport {
    pub tick: u64,
    pub playhead_frame: u64,
    pub revision: u64,
    pub pool_used_bytes: u64,
    pub pool_capacity_bytes: u64,
    pub inflight_reads: usize,
    pub actions: Vec<PrefetchAction>,
    pub underrun_risks: Vec<UnderrunRisk>,
    pub evicted_blocks: usize,
    pub issued_reads: usize,
    pub cancelled_stale: usize,
    pub skipped_muted_tracks: usize,
}

impl ScheduleReport {
    pub fn utilization_permille(&self) -> u16 {
        if self.pool_capacity_bytes == 0 {
            return 0;
        }
        let ratio =
            (u128::from(self.pool_used_bytes) * 1000) / u128::from(self.pool_capacity_bytes);
        ratio.min(1000) as u16
    }

    pub fn has_critical_risk(&self) -> bool {
        self.underrun_risks
            .iter()
            .any(|risk| risk.severity_permille >= 800)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReadCandidate {
    track_id: u64,
    block_index: u64,
    distance: u64,
    start_frame: u64,
    end_frame: u64,
    byte_len: u64,
    urgency_score: u64,
}

pub struct ReadaheadPrefetchScheduler {
    config: PrefetchConfig,
    tracks: BTreeMap<u64, TrackStreamSpec>,
    slots: BTreeMap<BufferSlotKey, BufferSlot>,
    tick: u64,
    revision: u64,
    playhead_frame: u64,
    direction: StreamDirection,
    pool_used_bytes: u64,
    inflight_count: usize,
}

impl ReadaheadPrefetchScheduler {
    pub fn new(config: PrefetchConfig) -> Result<Self, PrefetchError> {
        config.validate()?;
        Ok(Self {
            config,
            tracks: BTreeMap::new(),
            slots: BTreeMap::new(),
            tick: 0,
            revision: 1,
            playhead_frame: 0,
            direction: StreamDirection::Forward,
            pool_used_bytes: 0,
            inflight_count: 0,
        })
    }

    pub fn register_track(&mut self, spec: TrackStreamSpec) -> Result<(), PrefetchError> {
        spec.validate()?;
        let _ = self.config.block_bytes(spec.channels)?;
        if self.tracks.contains_key(&spec.track_id) {
            return Err(PrefetchError::DuplicateTrack(spec.track_id));
        }
        self.tracks.insert(spec.track_id, spec);
        Ok(())
    }

    pub fn remove_track(&mut self, track_id: u64) -> Result<(), PrefetchError> {
        if self.tracks.remove(&track_id).is_none() {
            return Err(PrefetchError::TrackNotFound(track_id));
        }
        let keys_to_remove: Vec<BufferSlotKey> = self
            .slots
            .keys()
            .copied()
            .filter(|k| k.track_id == track_id)
            .collect();
        for key in keys_to_remove {
            if let Some(slot) = self.slots.remove(&key) {
                self.release_slot_accounting(&slot);
            }
        }
        Ok(())
    }

    pub fn set_track_mute(&mut self, track_id: u64, muted: bool) -> Result<(), PrefetchError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(PrefetchError::TrackNotFound(track_id))?;
        track.muted = muted;
        Ok(())
    }

    pub fn set_track_solo(&mut self, track_id: u64, soloed: bool) -> Result<(), PrefetchError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(PrefetchError::TrackNotFound(track_id))?;
        track.soloed = soloed;
        Ok(())
    }

    pub fn set_track_priority(
        &mut self,
        track_id: u64,
        priority: TrackPriority,
    ) -> Result<(), PrefetchError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(PrefetchError::TrackNotFound(track_id))?;
        track.priority = priority;
        Ok(())
    }

    pub fn set_direction(&mut self, direction: StreamDirection) {
        if self.direction != direction {
            self.direction = direction;
            self.revision = self.revision.saturating_add(1);
        }
    }

    pub fn seek(&mut self, target_frame: u64) {
        self.playhead_frame = target_frame;
        self.revision = self.revision.saturating_add(1);
    }

    pub fn pin_slot(&mut self, track_id: u64, block_index: u64) -> Result<(), PrefetchError> {
        let key = BufferSlotKey {
            track_id,
            block_index,
        };
        let slot = self
            .slots
            .get_mut(&key)
            .ok_or(PrefetchError::SlotNotFound {
                track_id,
                block_index,
            })?;
        slot.pin_count = slot.pin_count.saturating_add(1);
        if slot.state == BlockState::Ready {
            slot.state = BlockState::Pinned;
        }
        Ok(())
    }

    pub fn unpin_slot(&mut self, track_id: u64, block_index: u64) -> Result<(), PrefetchError> {
        let key = BufferSlotKey {
            track_id,
            block_index,
        };
        let slot = self
            .slots
            .get_mut(&key)
            .ok_or(PrefetchError::SlotNotFound {
                track_id,
                block_index,
            })?;
        slot.pin_count = slot.pin_count.saturating_sub(1);
        if slot.pin_count == 0 && slot.state == BlockState::Pinned {
            slot.state = BlockState::Ready;
        }
        Ok(())
    }

    pub fn mark_block_ready(
        &mut self,
        track_id: u64,
        block_index: u64,
    ) -> Result<(), PrefetchError> {
        let key = BufferSlotKey {
            track_id,
            block_index,
        };
        let slot = self
            .slots
            .get_mut(&key)
            .ok_or(PrefetchError::SlotNotFound {
                track_id,
                block_index,
            })?;
        if matches!(slot.state, BlockState::Queued | BlockState::Loading) {
            self.inflight_count = self.inflight_count.saturating_sub(1);
        }
        slot.state = if slot.pin_count > 0 {
            BlockState::Pinned
        } else {
            BlockState::Ready
        };
        slot.last_access_tick = self.tick;
        Ok(())
    }

    pub fn compute_target_blocks(
        &self,
        track: &TrackStreamSpec,
        any_solo: bool,
    ) -> Vec<(u64, u64)> {
        let block_frames = self.config.block_frames;
        let priority = track.effective_priority(any_solo);
        let lookahead = self.config.lookahead_blocks_for(priority, self.direction);
        let current_block = self.playhead_frame / block_frames;
        let mut targets = Vec::new();
        let mut seen = BTreeSet::new();

        for distance in 0..lookahead {
            let block_index = match self.direction {
                StreamDirection::Forward | StreamDirection::Paused => {
                    let raw_block = current_block.saturating_add(distance);
                    if self.config.loop_enabled {
                        let loop_start_block = self.config.loop_start_frame / block_frames;
                        let loop_end_block = self
                            .config
                            .loop_end_frame
                            .div_ceil(block_frames)
                            .max(loop_start_block + 1);
                        if raw_block >= loop_end_block && current_block < loop_end_block {
                            let span = loop_end_block - loop_start_block;
                            loop_start_block + ((raw_block - loop_start_block) % span)
                        } else {
                            raw_block
                        }
                    } else {
                        raw_block
                    }
                }
                StreamDirection::Reverse => {
                    if let Some(back) = current_block.checked_sub(distance) {
                        if self.config.loop_enabled {
                            let loop_start_block = self.config.loop_start_frame / block_frames;
                            let loop_end_block = self
                                .config
                                .loop_end_frame
                                .div_ceil(block_frames)
                                .max(loop_start_block + 1);
                            if back < loop_start_block && current_block >= loop_start_block {
                                let span = loop_end_block - loop_start_block;
                                let offset = (loop_start_block - back) % span;
                                if offset == 0 {
                                    loop_start_block
                                } else {
                                    loop_end_block - offset
                                }
                            } else {
                                back
                            }
                        } else {
                            back
                        }
                    } else {
                        continue;
                    }
                }
            };

            let start_frame = block_index.saturating_mul(block_frames);
            let end_frame = start_frame.saturating_add(block_frames);
            if track.overlaps_window(start_frame, end_frame) && seen.insert(block_index) {
                targets.push((block_index, distance));
            }
        }

        targets
    }

    pub fn schedule_tick(&mut self) -> Result<ScheduleReport, PrefetchError> {
        self.tick = self.tick.saturating_add(1);
        let any_solo = self.tracks.values().any(|t| t.soloed);
        let effective_limit = self.config.effective_pool_limit_bytes();
        let seek_penalty = self.config.disk_tier.seek_penalty_weight();

        let mut actions = Vec::new();
        let mut underrun_risks = Vec::new();
        let mut candidates = Vec::new();
        let mut active_target_keys = BTreeSet::new();
        let mut skipped_muted_tracks = 0usize;
        let mut cancelled_stale = 0usize;
        let mut evicted_blocks = 0usize;
        let mut issued_reads = 0usize;

        for track in self.tracks.values() {
            if !track.is_audible(any_solo) {
                skipped_muted_tracks += 1;
                actions.push(PrefetchAction {
                    kind: PrefetchActionKind::SkipMuted,
                    track_id: track.track_id,
                    block_index: 0,
                    start_frame: self.playhead_frame,
                    end_frame: self.playhead_frame,
                    byte_len: 0,
                    urgency_score: 0,
                    reason: "音轨已静音或未独奏，跳过预读调度".to_string(),
                });
                continue;
            }

            let byte_len = self.config.block_bytes(track.channels)?;
            let eff_priority = track.effective_priority(any_solo);
            let targets = self.compute_target_blocks(track, any_solo);

            for (block_index, distance) in targets {
                let key = BufferSlotKey {
                    track_id: track.track_id,
                    block_index,
                };
                active_target_keys.insert(key);

                let start_frame = block_index.saturating_mul(self.config.block_frames);
                let end_frame = start_frame.saturating_add(self.config.block_frames);
                let distance_penalty = distance.saturating_mul(seek_penalty.saturating_mul(10));
                let urgency_score = eff_priority.urgency_base().saturating_sub(distance_penalty);

                if let Some(existing) = self.slots.get_mut(&key) {
                    existing.distance_blocks = distance;
                    existing.last_access_tick = self.tick;
                    match existing.state {
                        BlockState::Ready | BlockState::Pinned => {
                            if distance <= 1 {
                                actions.push(PrefetchAction {
                                    kind: PrefetchActionKind::HoldReady,
                                    track_id: track.track_id,
                                    block_index,
                                    start_frame,
                                    end_frame,
                                    byte_len: existing.byte_len,
                                    urgency_score,
                                    reason: "播放头邻近块已就绪，保持驻留".to_string(),
                                });
                            }
                        }
                        BlockState::Queued | BlockState::Loading => {
                            if existing.read_revision < self.revision {
                                existing.read_revision = self.revision;
                            }
                            if distance <= 1 {
                                actions.push(PrefetchAction {
                                    kind: PrefetchActionKind::PromoteUrgent,
                                    track_id: track.track_id,
                                    block_index,
                                    start_frame,
                                    end_frame,
                                    byte_len: existing.byte_len,
                                    urgency_score: urgency_score.saturating_add(500),
                                    reason: "临近播放头仍未就绪，提升为紧急预读".to_string(),
                                });
                                let frames_until =
                                    distance.saturating_mul(self.config.block_frames);
                                let severity = if distance == 0 { 950 } else { 700 };
                                underrun_risks.push(UnderrunRisk {
                                    track_id: track.track_id,
                                    missing_block_index: block_index,
                                    frames_until_playback: frames_until,
                                    severity_permille: severity,
                                });
                            }
                        }
                        BlockState::Empty | BlockState::Evicting => {
                            candidates.push(ReadCandidate {
                                track_id: track.track_id,
                                block_index,
                                distance,
                                start_frame,
                                end_frame,
                                byte_len,
                                urgency_score,
                            });
                        }
                    }
                } else {
                    if distance <= 2 {
                        let frames_until = distance.saturating_mul(self.config.block_frames);
                        let severity = match distance {
                            0 => 1000,
                            1 => 800,
                            _ => 500,
                        };
                        underrun_risks.push(UnderrunRisk {
                            track_id: track.track_id,
                            missing_block_index: block_index,
                            frames_until_playback: frames_until,
                            severity_permille: severity,
                        });
                    }
                    candidates.push(ReadCandidate {
                        track_id: track.track_id,
                        block_index,
                        distance,
                        start_frame,
                        end_frame,
                        byte_len,
                        urgency_score,
                    });
                }
            }
        }

        let stale_keys: Vec<BufferSlotKey> = self
            .slots
            .iter()
            .filter(|(key, slot)| {
                matches!(slot.state, BlockState::Queued | BlockState::Loading)
                    && slot.read_revision < self.revision
                    && !active_target_keys.contains(key)
            })
            .map(|(key, _)| *key)
            .collect();

        for key in stale_keys {
            if let Some(slot) = self.slots.remove(&key) {
                self.release_slot_accounting(&slot);
                cancelled_stale += 1;
                let start_frame = key.block_index.saturating_mul(self.config.block_frames);
                let end_frame = start_frame.saturating_add(self.config.block_frames);
                actions.push(PrefetchAction {
                    kind: PrefetchActionKind::CancelStale,
                    track_id: key.track_id,
                    block_index: key.block_index,
                    start_frame,
                    end_frame,
                    byte_len: slot.byte_len,
                    urgency_score: 0,
                    reason: "跳转后旧版本预读请求已失效，执行取消".to_string(),
                });
            }
        }

        candidates.sort_by(|a, b| {
            b.urgency_score
                .cmp(&a.urgency_score)
                .then_with(|| a.distance.cmp(&b.distance))
                .then_with(|| a.track_id.cmp(&b.track_id))
                .then_with(|| a.block_index.cmp(&b.block_index))
        });

        for cand in candidates {
            if self.inflight_count >= self.config.max_inflight_reads {
                break;
            }

            while self.pool_used_bytes.saturating_add(cand.byte_len) > effective_limit {
                let victim_key =
                    self.select_eviction_victim(&active_target_keys, cand.distance == 0);
                let Some(victim_key) = victim_key else {
                    if cand.distance == 0 {
                        return Err(PrefetchError::BufferPoolExhausted {
                            required_bytes: cand.byte_len,
                            available_bytes: effective_limit.saturating_sub(self.pool_used_bytes),
                        });
                    }
                    break;
                };
                if let Some(victim) = self.slots.remove(&victim_key) {
                    self.release_slot_accounting(&victim);
                    evicted_blocks += 1;
                    let start_frame = victim_key
                        .block_index
                        .saturating_mul(self.config.block_frames);
                    let end_frame = start_frame.saturating_add(self.config.block_frames);
                    actions.push(PrefetchAction {
                        kind: PrefetchActionKind::EvictCold,
                        track_id: victim_key.track_id,
                        block_index: victim_key.block_index,
                        start_frame,
                        end_frame,
                        byte_len: victim.byte_len,
                        urgency_score: 0,
                        reason: "缓冲池接近高水位，淘汰最冷未锁定块".to_string(),
                    });
                }
            }

            if self.pool_used_bytes.saturating_add(cand.byte_len) > effective_limit {
                continue;
            }

            let key = BufferSlotKey {
                track_id: cand.track_id,
                block_index: cand.block_index,
            };
            if let Some(existing) = self.slots.get_mut(&key) {
                existing.state = BlockState::Queued;
                existing.read_revision = self.revision;
                existing.last_access_tick = self.tick;
                existing.distance_blocks = cand.distance;
            } else {
                self.slots.insert(
                    key,
                    BufferSlot {
                        key,
                        state: BlockState::Queued,
                        byte_len: cand.byte_len,
                        last_access_tick: self.tick,
                        read_revision: self.revision,
                        distance_blocks: cand.distance,
                        pin_count: 0,
                    },
                );
                self.pool_used_bytes = self.pool_used_bytes.saturating_add(cand.byte_len);
            }

            self.inflight_count = self.inflight_count.saturating_add(1);
            issued_reads += 1;
            actions.push(PrefetchAction {
                kind: PrefetchActionKind::IssueRead,
                track_id: cand.track_id,
                block_index: cand.block_index,
                start_frame: cand.start_frame,
                end_frame: cand.end_frame,
                byte_len: cand.byte_len,
                urgency_score: cand.urgency_score,
                reason: "按优先级下发磁盘流式预读请求".to_string(),
            });
        }

        underrun_risks.sort_by(|a, b| {
            b.severity_permille
                .cmp(&a.severity_permille)
                .then_with(|| a.frames_until_playback.cmp(&b.frames_until_playback))
                .then_with(|| a.track_id.cmp(&b.track_id))
        });

        Ok(ScheduleReport {
            tick: self.tick,
            playhead_frame: self.playhead_frame,
            revision: self.revision,
            pool_used_bytes: self.pool_used_bytes,
            pool_capacity_bytes: effective_limit,
            inflight_reads: self.inflight_count,
            actions,
            underrun_risks,
            evicted_blocks,
            issued_reads,
            cancelled_stale,
            skipped_muted_tracks,
        })
    }

    pub fn snapshot_pool_bytes(&self) -> u64 {
        self.pool_used_bytes
    }

    pub fn active_track_ids(&self) -> BTreeSet<u64> {
        let any_solo = self.tracks.values().any(|t| t.soloed);
        self.tracks
            .values()
            .filter(|t| t.is_audible(any_solo))
            .map(|t| t.track_id)
            .collect()
    }

    pub fn slot_state(&self, track_id: u64, block_index: u64) -> Option<BlockState> {
        self.slots
            .get(&BufferSlotKey {
                track_id,
                block_index,
            })
            .map(|slot| slot.state)
    }

    pub fn current_revision(&self) -> u64 {
        self.revision
    }

    pub fn current_tick(&self) -> u64 {
        self.tick
    }

    fn select_eviction_victim(
        &self,
        active_target_keys: &BTreeSet<BufferSlotKey>,
        allow_active_eviction: bool,
    ) -> Option<BufferSlotKey> {
        self.slots
            .values()
            .filter(|slot| slot.pin_count == 0 && slot.state != BlockState::Pinned)
            .filter(|slot| {
                if !active_target_keys.contains(&slot.key) {
                    true
                } else {
                    allow_active_eviction && slot.distance_blocks > 0
                }
            })
            .min_by_key(|slot| {
                let is_active = u8::from(active_target_keys.contains(&slot.key));
                let is_inflight = u8::from(matches!(
                    slot.state,
                    BlockState::Queued | BlockState::Loading
                ));
                (
                    is_active,
                    is_inflight,
                    slot.last_access_tick,
                    u64::MAX.saturating_sub(slot.distance_blocks),
                    slot.key,
                )
            })
            .map(|slot| slot.key)
    }

    fn release_slot_accounting(&mut self, slot: &BufferSlot) {
        self.pool_used_bytes = self.pool_used_bytes.saturating_sub(slot.byte_len);
        if matches!(slot.state, BlockState::Queued | BlockState::Loading) {
            self.inflight_count = self.inflight_count.saturating_sub(1);
        }
    }
}
