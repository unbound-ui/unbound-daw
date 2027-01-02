use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MIN_PITCH_CENTS: i32 = -4800;
const MAX_PITCH_CENTS: i32 = 4800;
const MIN_FORMANT_SHIFT_CENTS: i16 = -2400;
const MAX_FORMANT_SHIFT_CENTS: i16 = 2400;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SourceMediaRevision(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SampleRateHz(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Surround51,
}

impl ChannelLayout {
    fn tag_byte(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Surround51 => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StretchQualityTier {
    DraftRealtime,
    StudioBalanced,
    MasteringHighPrecision,
}

impl StretchQualityTier {
    fn tag_byte(self) -> u8 {
        match self {
            Self::DraftRealtime => 1,
            Self::StudioBalanced => 2,
            Self::MasteringHighPrecision => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FormantPreservationMode {
    Bypass,
    VocalAdaptive,
    StrictSpectralEnvelope,
    CustomShiftCents(i16),
}

impl FormantPreservationMode {
    pub fn validate(self) -> Result<(), PitchFormantCacheError> {
        if let Self::CustomShiftCents(cents) = self
            && !(MIN_FORMANT_SHIFT_CENTS..=MAX_FORMANT_SHIFT_CENTS).contains(&cents)
        {
            return Err(PitchFormantCacheError::InvalidParameter {
                reason: format!(
                    "自定义共振峰偏移音分 {} 超出允许范围 {}..={}",
                    cents, MIN_FORMANT_SHIFT_CENTS, MAX_FORMANT_SHIFT_CENTS
                ),
            });
        }
        Ok(())
    }

    fn feed_hash(self, hasher: &mut Fnv64Hasher) {
        match self {
            Self::Bypass => {
                hasher.write_u8(0);
                hasher.write_i16(0);
            }
            Self::VocalAdaptive => {
                hasher.write_u8(1);
                hasher.write_i16(0);
            }
            Self::StrictSpectralEnvelope => {
                hasher.write_u8(2);
                hasher.write_i16(0);
            }
            Self::CustomShiftCents(cents) => {
                hasher.write_u8(3);
                hasher.write_i16(cents);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PitchShiftSpec {
    pub semitones: i16,
    pub cents: i16,
}

impl PitchShiftSpec {
    pub fn new(semitones: i16, cents: i16) -> Result<Self, PitchFormantCacheError> {
        if !(-99..=99).contains(&cents) {
            return Err(PitchFormantCacheError::InvalidParameter {
                reason: format!("音分微调 {} 超出单半音规范区间 -99..=99", cents),
            });
        }
        let total = i32::from(semitones)
            .saturating_mul(100)
            .saturating_add(i32::from(cents));
        Self::from_total_cents(total)
    }

    pub fn from_total_cents(total_cents: i32) -> Result<Self, PitchFormantCacheError> {
        if !(MIN_PITCH_CENTS..=MAX_PITCH_CENTS).contains(&total_cents) {
            return Err(PitchFormantCacheError::InvalidParameter {
                reason: format!(
                    "总变调音分 {} 超出允许范围 {}..={}",
                    total_cents, MIN_PITCH_CENTS, MAX_PITCH_CENTS
                ),
            });
        }
        let semitones = (total_cents / 100) as i16;
        let cents = (total_cents % 100) as i16;
        Ok(Self { semitones, cents })
    }

    pub fn total_cents(&self) -> i32 {
        i32::from(self.semitones)
            .saturating_mul(100)
            .saturating_add(i32::from(self.cents))
    }

    pub fn validate(&self) -> Result<(), PitchFormantCacheError> {
        let total = self.total_cents();
        if !(MIN_PITCH_CENTS..=MAX_PITCH_CENTS).contains(&total) {
            return Err(PitchFormantCacheError::InvalidParameter {
                reason: format!(
                    "总变调音分 {} 超出允许范围 {}..={}",
                    total, MIN_PITCH_CENTS, MAX_PITCH_CENTS
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SegmentRange {
    pub start_frame: u64,
    pub frame_count: u64,
}

impl SegmentRange {
    pub fn new(start_frame: u64, frame_count: u64) -> Result<Self, PitchFormantCacheError> {
        if frame_count == 0 {
            return Err(PitchFormantCacheError::InvalidParameter {
                reason: String::from("缓存分片帧数必须大于零"),
            });
        }
        if start_frame.checked_add(frame_count).is_none() {
            return Err(PitchFormantCacheError::InvalidParameter {
                reason: String::from("缓存分片起止帧号发生整数溢出"),
            });
        }
        Ok(Self {
            start_frame,
            frame_count,
        })
    }

    pub fn end_frame(&self) -> u64 {
        self.start_frame.saturating_add(self.frame_count)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchFormantRenderParams {
    pub source_revision: SourceMediaRevision,
    pub pitch_shift: PitchShiftSpec,
    pub formant_mode: FormantPreservationMode,
    pub quality_tier: StretchQualityTier,
    pub sample_rate: SampleRateHz,
    pub channel_layout: ChannelLayout,
}

impl PitchFormantRenderParams {
    pub fn validate(&self) -> Result<(), PitchFormantCacheError> {
        self.pitch_shift.validate()?;
        self.formant_mode.validate()?;
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate.0) {
            return Err(PitchFormantCacheError::InvalidParameter {
                reason: format!(
                    "采样率 {} 赫兹超出支持范围 {}..={}",
                    self.sample_rate.0, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                ),
            });
        }
        Ok(())
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hasher = Fnv64Hasher::new();
        hasher.write_u64(self.source_revision.0);
        hasher.write_i32(self.pitch_shift.total_cents());
        self.formant_mode.feed_hash(&mut hasher);
        hasher.write_u8(self.quality_tier.tag_byte());
        hasher.write_u32(self.sample_rate.0);
        hasher.write_u8(self.channel_layout.tag_byte());
        hasher.finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PitchFormantCacheKey {
    pub clip_id: ClipId,
    pub segment: SegmentRange,
    pub param_fingerprint: u64,
}

impl PitchFormantCacheKey {
    pub fn from_params(
        clip_id: ClipId,
        segment: SegmentRange,
        params: &PitchFormantRenderParams,
    ) -> Result<Self, PitchFormantCacheError> {
        if segment.frame_count == 0 {
            return Err(PitchFormantCacheError::InvalidParameter {
                reason: String::from("缓存键分片帧数必须大于零"),
            });
        }
        params.validate()?;
        Ok(Self {
            clip_id,
            segment,
            param_fingerprint: params.fingerprint(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimelinePlacement {
    pub timeline_start_frame: u64,
    pub timeline_end_frame: u64,
}

impl TimelinePlacement {
    pub fn new(start_frame: u64, end_frame: u64) -> Result<Self, PitchFormantCacheError> {
        if end_frame <= start_frame {
            return Err(PitchFormantCacheError::InvalidParameter {
                reason: format!(
                    "时间轴区间无效：结束帧 {} 必须严格大于起始帧 {}",
                    end_frame, start_frame
                ),
            });
        }
        Ok(Self {
            timeline_start_frame: start_frame,
            timeline_end_frame: end_frame,
        })
    }

    pub fn intersects_window(&self, window_start: u64, window_end: u64) -> bool {
        self.timeline_start_frame <= window_end && self.timeline_end_frame >= window_start
    }

    pub fn distance_to_frame(&self, frame: u64) -> u64 {
        if frame < self.timeline_start_frame {
            self.timeline_start_frame - frame
        } else if frame > self.timeline_end_frame {
            frame - self.timeline_end_frame
        } else {
            0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheBudgetConfig {
    pub max_memory_bytes: u64,
    pub pinned_reserve_bytes: u64,
    pub max_entry_bytes: u64,
    pub playhead_guard_radius_frames: u64,
    pub prefetch_ahead_frames: u64,
    pub max_concurrent_prefetch_jobs: usize,
}

impl CacheBudgetConfig {
    pub fn validate(&self) -> Result<(), PitchFormantCacheError> {
        if self.max_memory_bytes == 0 {
            return Err(PitchFormantCacheError::InvalidBudget {
                reason: String::from("最大缓存内存预算必须大于零字节"),
            });
        }
        if self.max_entry_bytes == 0 {
            return Err(PitchFormantCacheError::InvalidBudget {
                reason: String::from("单条缓存条目上限必须大于零字节"),
            });
        }
        if self.max_entry_bytes > self.max_memory_bytes {
            return Err(PitchFormantCacheError::InvalidBudget {
                reason: format!(
                    "单条缓存上限 {} 字节不得超过总内存预算 {} 字节",
                    self.max_entry_bytes, self.max_memory_bytes
                ),
            });
        }
        if self.pinned_reserve_bytes > self.max_memory_bytes {
            return Err(PitchFormantCacheError::InvalidBudget {
                reason: format!(
                    "播放头钉住保留配额 {} 字节不得超过总内存预算 {} 字节",
                    self.pinned_reserve_bytes, self.max_memory_bytes
                ),
            });
        }
        if self.max_concurrent_prefetch_jobs == 0 {
            return Err(PitchFormantCacheError::InvalidBudget {
                reason: String::from("并发预取最大任务数必须至少为 1"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackDirection {
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineClipCandidate {
    pub key: PitchFormantCacheKey,
    pub placement: TimelinePlacement,
    pub estimated_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrefetchJob {
    pub key: PitchFormantCacheKey,
    pub placement: TimelinePlacement,
    pub estimated_bytes: u64,
    pub distance_to_playhead: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefetchDispatchPlan {
    pub scheduled_jobs: Vec<PrefetchJob>,
    pub skipped_already_cached: usize,
    pub skipped_in_flight: usize,
    pub deferred_by_concurrency: usize,
    pub deferred_by_memory: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvictionReason {
    LruMemoryPressure,
    ParameterChanged,
    ClipInvalidated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvictedEntryRecord {
    pub key: PitchFormantCacheKey,
    pub byte_size: u64,
    pub reason: EvictionReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InsertOutcome {
    pub replaced_existing: bool,
    pub evicted_entries: Vec<EvictedEntryRecord>,
    pub used_bytes_after: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidationReport {
    pub removed_entries: usize,
    pub reclaimed_bytes: u64,
    pub cancelled_prefetch_jobs: usize,
    pub removed_keys: Vec<PitchFormantCacheKey>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheTelemetrySnapshot {
    pub lookup_hits: u64,
    pub lookup_misses: u64,
    pub insert_count: u64,
    pub lru_eviction_count: u64,
    pub lru_evicted_bytes: u64,
    pub invalidation_eviction_count: u64,
    pub invalidation_reclaimed_bytes: u64,
    pub pinned_eviction_block_count: u64,
    pub prefetch_scheduled_count: u64,
    pub prefetch_completed_count: u64,
    pub prefetch_cancelled_count: u64,
    pub current_entry_count: usize,
    pub pinned_entry_count: usize,
    pub in_flight_prefetch_count: usize,
    pub used_bytes: u64,
    pub pinned_bytes: u64,
    pub max_memory_bytes: u64,
}

impl CacheTelemetrySnapshot {
    pub fn hit_rate_bps(&self) -> u32 {
        let total = self.lookup_hits.saturating_add(self.lookup_misses);
        if total == 0 {
            return 0;
        }
        let numerator = u128::from(self.lookup_hits).saturating_mul(10_000);
        (numerator / u128::from(total)) as u32
    }

    pub fn memory_utilization_bps(&self) -> u32 {
        if self.max_memory_bytes == 0 {
            return 0;
        }
        let numerator = u128::from(self.used_bytes).saturating_mul(10_000);
        (numerator / u128::from(self.max_memory_bytes)) as u32
    }

    pub fn diagnostic_summary(&self) -> String {
        format!(
            "离线变调共振峰缓存遥测：命中率 {}.{:02}%，内存占用 {}/{} 字节（{}.{:02}%），当前条目 {}（受保护 {}），淘汰 {} 次，钉住拦截 {} 次",
            self.hit_rate_bps() / 100,
            self.hit_rate_bps() % 100,
            self.used_bytes,
            self.max_memory_bytes,
            self.memory_utilization_bps() / 100,
            self.memory_utilization_bps() % 100,
            self.current_entry_count,
            self.pinned_entry_count,
            self.lru_eviction_count,
            self.pinned_eviction_block_count
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PitchFormantCacheError {
    InvalidBudget {
        reason: String,
    },
    InvalidParameter {
        reason: String,
    },
    EntryExceedsLimit {
        entry_bytes: u64,
        limit_bytes: u64,
    },
    BudgetExhaustedByPinned {
        required_bytes: u64,
        available_reclaimable_bytes: u64,
        pinned_bytes: u64,
        max_memory_bytes: u64,
    },
    EntryNotFound {
        clip_id: ClipId,
    },
    StaleOrUnknownPrefetchJob {
        clip_id: ClipId,
        param_fingerprint: u64,
    },
}

impl fmt::Display for PitchFormantCacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBudget { reason } => write!(f, "缓存内存预算配置非法：{}", reason),
            Self::InvalidParameter { reason } => write!(f, "变调或共振峰参数非法：{}", reason),
            Self::EntryExceedsLimit {
                entry_bytes,
                limit_bytes,
            } => write!(
                f,
                "待写入缓存条目大小 {} 字节超过允许上限 {} 字节",
                entry_bytes, limit_bytes
            ),
            Self::BudgetExhaustedByPinned {
                required_bytes,
                available_reclaimable_bytes,
                pinned_bytes,
                max_memory_bytes,
            } => write!(
                f,
                "受播放头或显式钉住条目保护，无法腾出所需 {} 字节（可回收 {} 字节，已钉住 {} 字节，总预算 {} 字节）",
                required_bytes, available_reclaimable_bytes, pinned_bytes, max_memory_bytes
            ),
            Self::EntryNotFound { clip_id } => {
                write!(f, "未找到音频片段 {} 对应的缓存条目", clip_id.0)
            }
            Self::StaleOrUnknownPrefetchJob {
                clip_id,
                param_fingerprint,
            } => write!(
                f,
                "音频片段 {} 的预取任务（指纹 {:#018x}）已失效或未登记，拒绝写入缓存",
                clip_id.0, param_fingerprint
            ),
        }
    }
}

impl std::error::Error for PitchFormantCacheError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchFormantCacheEntry {
    pub key: PitchFormantCacheKey,
    pub placement: TimelinePlacement,
    pub byte_size: u64,
    pub rendered_frame_count: u64,
    pub last_access_tick: u64,
    pub explicit_pin_count: u32,
}

#[derive(Debug, Clone)]
pub struct PitchFormantLruCache {
    config: CacheBudgetConfig,
    playhead_frame: u64,
    logical_clock: u64,
    used_bytes: u64,
    entries: BTreeMap<PitchFormantCacheKey, PitchFormantCacheEntry>,
    lru_index: BTreeMap<(u64, PitchFormantCacheKey), ()>,
    in_flight_prefetches: BTreeMap<PitchFormantCacheKey, PrefetchJob>,
    lookup_hits: u64,
    lookup_misses: u64,
    insert_count: u64,
    lru_eviction_count: u64,
    lru_evicted_bytes: u64,
    invalidation_eviction_count: u64,
    invalidation_reclaimed_bytes: u64,
    pinned_eviction_block_count: u64,
    prefetch_scheduled_count: u64,
    prefetch_completed_count: u64,
    prefetch_cancelled_count: u64,
}

impl PitchFormantLruCache {
    pub fn new(config: CacheBudgetConfig) -> Result<Self, PitchFormantCacheError> {
        config.validate()?;
        Ok(Self {
            config,
            playhead_frame: 0,
            logical_clock: 0,
            used_bytes: 0,
            entries: BTreeMap::new(),
            lru_index: BTreeMap::new(),
            in_flight_prefetches: BTreeMap::new(),
            lookup_hits: 0,
            lookup_misses: 0,
            insert_count: 0,
            lru_eviction_count: 0,
            lru_evicted_bytes: 0,
            invalidation_eviction_count: 0,
            invalidation_reclaimed_bytes: 0,
            pinned_eviction_block_count: 0,
            prefetch_scheduled_count: 0,
            prefetch_completed_count: 0,
            prefetch_cancelled_count: 0,
        })
    }

    pub fn config(&self) -> &CacheBudgetConfig {
        &self.config
    }

    pub fn playhead_frame(&self) -> u64 {
        self.playhead_frame
    }

    pub fn set_playhead_frame(&mut self, playhead_frame: u64) {
        self.playhead_frame = playhead_frame;
    }

    pub fn contains_key(&self, key: &PitchFormantCacheKey) -> bool {
        self.entries.contains_key(key)
    }

    pub fn is_entry_protected(&self, key: &PitchFormantCacheKey) -> bool {
        let Some(entry) = self.entries.get(key) else {
            return false;
        };
        self.is_entry_ref_protected(entry)
    }

    pub fn pin_entry(&mut self, key: &PitchFormantCacheKey) -> Result<u32, PitchFormantCacheError> {
        let Some(entry) = self.entries.get_mut(key) else {
            return Err(PitchFormantCacheError::EntryNotFound {
                clip_id: key.clip_id,
            });
        };
        entry.explicit_pin_count = entry.explicit_pin_count.saturating_add(1);
        Ok(entry.explicit_pin_count)
    }

    pub fn unpin_entry(
        &mut self,
        key: &PitchFormantCacheKey,
    ) -> Result<u32, PitchFormantCacheError> {
        let Some(entry) = self.entries.get_mut(key) else {
            return Err(PitchFormantCacheError::EntryNotFound {
                clip_id: key.clip_id,
            });
        };
        entry.explicit_pin_count = entry.explicit_pin_count.saturating_sub(1);
        Ok(entry.explicit_pin_count)
    }

    pub fn get(&mut self, key: &PitchFormantCacheKey) -> Option<&PitchFormantCacheEntry> {
        let old_tick = match self.entries.get(key) {
            Some(entry) => entry.last_access_tick,
            None => {
                self.lookup_misses = self.lookup_misses.saturating_add(1);
                return None;
            }
        };
        self.lookup_hits = self.lookup_hits.saturating_add(1);
        let new_tick = self.next_tick();
        self.lru_index.remove(&(old_tick, *key));
        self.lru_index.insert((new_tick, *key), ());
        if let Some(entry) = self.entries.get_mut(key) {
            entry.last_access_tick = new_tick;
        }
        self.entries.get(key)
    }

    pub fn insert(
        &mut self,
        key: PitchFormantCacheKey,
        placement: TimelinePlacement,
        byte_size: u64,
        rendered_frame_count: u64,
    ) -> Result<InsertOutcome, PitchFormantCacheError> {
        if byte_size == 0 {
            return Err(PitchFormantCacheError::InvalidParameter {
                reason: String::from("缓存条目字节大小必须大于零"),
            });
        }
        if rendered_frame_count == 0 {
            return Err(PitchFormantCacheError::InvalidParameter {
                reason: String::from("已渲染音频帧数必须大于零"),
            });
        }
        if byte_size > self.config.max_entry_bytes {
            return Err(PitchFormantCacheError::EntryExceedsLimit {
                entry_bytes: byte_size,
                limit_bytes: self.config.max_entry_bytes,
            });
        }
        if byte_size > self.config.max_memory_bytes {
            return Err(PitchFormantCacheError::EntryExceedsLimit {
                entry_bytes: byte_size,
                limit_bytes: self.config.max_memory_bytes,
            });
        }

        let existing_bytes = self.entries.get(&key).map_or(0, |entry| entry.byte_size);
        let projected_bytes = self
            .used_bytes
            .saturating_sub(existing_bytes)
            .saturating_add(byte_size);

        let mut planned_evictions: Vec<(u64, PitchFormantCacheKey, u64)> = Vec::new();
        if projected_bytes > self.config.max_memory_bytes {
            let deficit = projected_bytes - self.config.max_memory_bytes;
            let mut reclaimable: u64 = 0;

            for &(tick, candidate_key) in self.lru_index.keys() {
                if candidate_key == key {
                    continue;
                }
                let Some(candidate) = self.entries.get(&candidate_key) else {
                    continue;
                };
                if self.is_entry_ref_protected(candidate) {
                    continue;
                }
                planned_evictions.push((tick, candidate_key, candidate.byte_size));
                reclaimable = reclaimable.saturating_add(candidate.byte_size);
                if reclaimable >= deficit {
                    break;
                }
            }

            if reclaimable < deficit {
                self.pinned_eviction_block_count =
                    self.pinned_eviction_block_count.saturating_add(1);
                let pinned_bytes = self.compute_protected_stats().1;
                return Err(PitchFormantCacheError::BudgetExhaustedByPinned {
                    required_bytes: deficit,
                    available_reclaimable_bytes: reclaimable,
                    pinned_bytes,
                    max_memory_bytes: self.config.max_memory_bytes,
                });
            }
        }

        let mut evicted_entries = Vec::with_capacity(planned_evictions.len());
        for (tick, evict_key, evict_bytes) in planned_evictions {
            self.lru_index.remove(&(tick, evict_key));
            if self.entries.remove(&evict_key).is_some() {
                self.used_bytes = self.used_bytes.saturating_sub(evict_bytes);
                self.lru_eviction_count = self.lru_eviction_count.saturating_add(1);
                self.lru_evicted_bytes = self.lru_evicted_bytes.saturating_add(evict_bytes);
                evicted_entries.push(EvictedEntryRecord {
                    key: evict_key,
                    byte_size: evict_bytes,
                    reason: EvictionReason::LruMemoryPressure,
                });
            }
        }

        let mut preserved_pin_count = 0;
        let replaced_existing = if let Some(previous) = self.entries.remove(&key) {
            self.lru_index.remove(&(previous.last_access_tick, key));
            self.used_bytes = self.used_bytes.saturating_sub(previous.byte_size);
            preserved_pin_count = previous.explicit_pin_count;
            true
        } else {
            false
        };

        let tick = self.next_tick();
        let entry = PitchFormantCacheEntry {
            key,
            placement,
            byte_size,
            rendered_frame_count,
            last_access_tick: tick,
            explicit_pin_count: preserved_pin_count,
        };
        self.entries.insert(key, entry);
        self.lru_index.insert((tick, key), ());
        self.used_bytes = self.used_bytes.saturating_add(byte_size);
        self.insert_count = self.insert_count.saturating_add(1);

        Ok(InsertOutcome {
            replaced_existing,
            evicted_entries,
            used_bytes_after: self.used_bytes,
        })
    }

    pub fn schedule_prefetch_window(
        &mut self,
        direction: PlaybackDirection,
        candidates: &[TimelineClipCandidate],
    ) -> PrefetchDispatchPlan {
        let (window_start, window_end) = match direction {
            PlaybackDirection::Forward => (
                self.playhead_frame,
                self.playhead_frame
                    .saturating_add(self.config.prefetch_ahead_frames),
            ),
            PlaybackDirection::Reverse => (
                self.playhead_frame
                    .saturating_sub(self.config.prefetch_ahead_frames),
                self.playhead_frame,
            ),
        };

        let mut skipped_already_cached = 0;
        let mut skipped_in_flight = 0;
        let mut deferred_by_concurrency = 0;
        let mut deferred_by_memory = 0;
        let mut eligible: Vec<PrefetchJob> = Vec::new();
        let mut seen_keys: BTreeSet<PitchFormantCacheKey> = BTreeSet::new();

        for candidate in candidates {
            if !candidate
                .placement
                .intersects_window(window_start, window_end)
            {
                continue;
            }
            if !seen_keys.insert(candidate.key) {
                continue;
            }
            if self.entries.contains_key(&candidate.key) {
                skipped_already_cached += 1;
                continue;
            }
            if self.in_flight_prefetches.contains_key(&candidate.key) {
                skipped_in_flight += 1;
                continue;
            }
            eligible.push(PrefetchJob {
                key: candidate.key,
                placement: candidate.placement,
                estimated_bytes: candidate.estimated_bytes,
                distance_to_playhead: candidate.placement.distance_to_frame(self.playhead_frame),
            });
        }

        eligible.sort_by_key(|job| {
            (
                job.distance_to_playhead,
                job.key.clip_id,
                job.key.segment.start_frame,
                job.key.param_fingerprint,
            )
        });

        let pinned_bytes = self.compute_protected_stats().1;
        let in_flight_bytes: u64 = self
            .in_flight_prefetches
            .values()
            .fold(0u64, |acc, job| acc.saturating_add(job.estimated_bytes));
        let mut remaining_headroom = self
            .config
            .max_memory_bytes
            .saturating_sub(pinned_bytes)
            .saturating_sub(in_flight_bytes);

        let mut scheduled_jobs = Vec::new();
        for job in eligible {
            if self.in_flight_prefetches.len() >= self.config.max_concurrent_prefetch_jobs {
                deferred_by_concurrency += 1;
                continue;
            }
            if job.estimated_bytes == 0
                || job.estimated_bytes > self.config.max_entry_bytes
                || job.estimated_bytes > remaining_headroom
            {
                deferred_by_memory += 1;
                continue;
            }
            remaining_headroom = remaining_headroom.saturating_sub(job.estimated_bytes);
            self.in_flight_prefetches.insert(job.key, job);
            self.prefetch_scheduled_count = self.prefetch_scheduled_count.saturating_add(1);
            scheduled_jobs.push(job);
        }

        PrefetchDispatchPlan {
            scheduled_jobs,
            skipped_already_cached,
            skipped_in_flight,
            deferred_by_concurrency,
            deferred_by_memory,
        }
    }

    pub fn complete_prefetch_job(
        &mut self,
        key: PitchFormantCacheKey,
        actual_byte_size: u64,
        rendered_frame_count: u64,
    ) -> Result<InsertOutcome, PitchFormantCacheError> {
        let Some(job) = self.in_flight_prefetches.remove(&key) else {
            return Err(PitchFormantCacheError::StaleOrUnknownPrefetchJob {
                clip_id: key.clip_id,
                param_fingerprint: key.param_fingerprint,
            });
        };
        let outcome = self.insert(key, job.placement, actual_byte_size, rendered_frame_count)?;
        self.prefetch_completed_count = self.prefetch_completed_count.saturating_add(1);
        Ok(outcome)
    }

    pub fn cancel_prefetch_job(&mut self, key: &PitchFormantCacheKey) -> bool {
        if self.in_flight_prefetches.remove(key).is_some() {
            self.prefetch_cancelled_count = self.prefetch_cancelled_count.saturating_add(1);
            true
        } else {
            false
        }
    }

    pub fn invalidate_on_param_change(
        &mut self,
        clip_id: ClipId,
        active_fingerprint: u64,
    ) -> InvalidationReport {
        self.invalidate_matching(clip_id, Some(active_fingerprint))
    }

    pub fn invalidate_clip(&mut self, clip_id: ClipId) -> InvalidationReport {
        self.invalidate_matching(clip_id, None)
    }

    pub fn telemetry_snapshot(&self) -> CacheTelemetrySnapshot {
        let (pinned_entry_count, pinned_bytes) = self.compute_protected_stats();
        CacheTelemetrySnapshot {
            lookup_hits: self.lookup_hits,
            lookup_misses: self.lookup_misses,
            insert_count: self.insert_count,
            lru_eviction_count: self.lru_eviction_count,
            lru_evicted_bytes: self.lru_evicted_bytes,
            invalidation_eviction_count: self.invalidation_eviction_count,
            invalidation_reclaimed_bytes: self.invalidation_reclaimed_bytes,
            pinned_eviction_block_count: self.pinned_eviction_block_count,
            prefetch_scheduled_count: self.prefetch_scheduled_count,
            prefetch_completed_count: self.prefetch_completed_count,
            prefetch_cancelled_count: self.prefetch_cancelled_count,
            current_entry_count: self.entries.len(),
            pinned_entry_count,
            in_flight_prefetch_count: self.in_flight_prefetches.len(),
            used_bytes: self.used_bytes,
            pinned_bytes,
            max_memory_bytes: self.config.max_memory_bytes,
        }
    }

    fn invalidate_matching(
        &mut self,
        clip_id: ClipId,
        keep_fingerprint: Option<u64>,
    ) -> InvalidationReport {
        let keys_to_remove: Vec<PitchFormantCacheKey> = self
            .entries
            .keys()
            .copied()
            .filter(|key| key.clip_id == clip_id && keep_fingerprint != Some(key.param_fingerprint))
            .collect();

        let mut reclaimed_bytes: u64 = 0;
        for key in &keys_to_remove {
            if let Some(removed) = self.entries.remove(key) {
                self.lru_index.remove(&(removed.last_access_tick, *key));
                self.used_bytes = self.used_bytes.saturating_sub(removed.byte_size);
                reclaimed_bytes = reclaimed_bytes.saturating_add(removed.byte_size);
                self.invalidation_eviction_count =
                    self.invalidation_eviction_count.saturating_add(1);
                self.invalidation_reclaimed_bytes = self
                    .invalidation_reclaimed_bytes
                    .saturating_add(removed.byte_size);
            }
        }

        let stale_jobs: Vec<PitchFormantCacheKey> = self
            .in_flight_prefetches
            .keys()
            .copied()
            .filter(|key| key.clip_id == clip_id && keep_fingerprint != Some(key.param_fingerprint))
            .collect();

        let cancelled_prefetch_jobs = stale_jobs.len();
        for key in stale_jobs {
            self.in_flight_prefetches.remove(&key);
            self.prefetch_cancelled_count = self.prefetch_cancelled_count.saturating_add(1);
        }

        InvalidationReport {
            removed_entries: keys_to_remove.len(),
            reclaimed_bytes,
            cancelled_prefetch_jobs,
            removed_keys: keys_to_remove,
        }
    }

    fn is_entry_ref_protected(&self, entry: &PitchFormantCacheEntry) -> bool {
        if entry.explicit_pin_count > 0 {
            return true;
        }
        let guard_start = self
            .playhead_frame
            .saturating_sub(self.config.playhead_guard_radius_frames);
        let guard_end = self
            .playhead_frame
            .saturating_add(self.config.playhead_guard_radius_frames);
        entry.placement.intersects_window(guard_start, guard_end)
    }

    fn compute_protected_stats(&self) -> (usize, u64) {
        let mut count = 0usize;
        let mut bytes = 0u64;
        for entry in self.entries.values() {
            if self.is_entry_ref_protected(entry) {
                count += 1;
                bytes = bytes.saturating_add(entry.byte_size);
            }
        }
        (count, bytes)
    }

    fn next_tick(&mut self) -> u64 {
        self.logical_clock = self.logical_clock.saturating_add(1);
        self.logical_clock
    }
}

struct Fnv64Hasher {
    state: u64,
}

impl Fnv64Hasher {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.write_bytes(&[value]);
    }

    fn write_i16(&mut self, value: i16) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_i32(&mut self, value: i32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn finish(self) -> u64 {
        self.state
    }
}
