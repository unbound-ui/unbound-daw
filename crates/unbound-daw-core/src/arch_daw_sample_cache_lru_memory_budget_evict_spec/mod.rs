use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AssetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StreamId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockKey {
    pub asset_id: AssetId,
    pub block_index: u32,
}

impl BlockKey {
    pub fn new(asset_id: AssetId, block_index: u32) -> Self {
        Self {
            asset_id,
            block_index,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PinReason {
    HeadResident,
    PlaybackHold,
    LoopRegion,
    ManualLock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackDirection {
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvictionPolicy {
    StrictLru,
    WindowProtectedLru,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrefetchState {
    Queued,
    InFlight,
    Resident,
    Canceled,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnderrunRiskLevel {
    Low,
    Moderate,
    High,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheError {
    InvalidBudget {
        total_budget_bytes: u64,
        max_pinned_bytes: u64,
    },
    InvalidWatermark {
        soft_pct: u8,
        hard_pct: u8,
    },
    InvalidBlockSize {
        byte_size: u64,
    },
    InvalidAssetSpec {
        asset_id: u64,
        reason: &'static str,
    },
    DuplicateAsset {
        asset_id: u64,
    },
    AssetNotFound {
        asset_id: u64,
    },
    BlockOutOfRange {
        asset_id: u64,
        block_index: u32,
        total_blocks: u32,
    },
    BlockNotResident {
        asset_id: u64,
        block_index: u32,
    },
    StreamNotFound {
        stream_id: u64,
    },
    InvalidPlayhead {
        stream_id: u64,
        reason: &'static str,
    },
    InvalidPinOperation {
        asset_id: u64,
        block_index: u32,
        reason: &'static str,
    },
    BudgetExhausted {
        requested_bytes: u64,
        available_bytes: u64,
        pinned_bytes: u64,
        total_budget_bytes: u64,
    },
    PinnedBudgetExceeded {
        requested_bytes: u64,
        current_pinned_bytes: u64,
        max_pinned_bytes: u64,
    },
    BudgetBelowPinned {
        new_budget_bytes: u64,
        pinned_bytes: u64,
    },
    PrefetchQueueFull {
        current_len: usize,
        max_len: usize,
    },
    PrefetchNotFound {
        asset_id: u64,
        block_index: u32,
    },
    InvalidPrefetchTransition {
        asset_id: u64,
        block_index: u32,
        from: PrefetchState,
        to: PrefetchState,
    },
    SequenceOverflow,
}

impl CacheError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidBudget {
                total_budget_bytes,
                max_pinned_bytes,
            } => format!(
                "无效内存预算配置：总预算 {total_budget_bytes} 字节，锁定上限 {max_pinned_bytes} 字节"
            ),
            Self::InvalidWatermark { soft_pct, hard_pct } => {
                format!("无效水位线百分比：软水位 {soft_pct}%，硬水位 {hard_pct}%")
            }
            Self::InvalidBlockSize { byte_size } => {
                format!("无效样本块字节大小：{byte_size} 字节")
            }
            Self::InvalidAssetSpec { asset_id, reason } => {
                format!("资产 {asset_id} 的流式规格无效：{reason}")
            }
            Self::DuplicateAsset { asset_id } => {
                format!("资产 {asset_id} 已注册，禁止重复登记")
            }
            Self::AssetNotFound { asset_id } => {
                format!("未找到已注册的音频资产 {asset_id}")
            }
            Self::BlockOutOfRange {
                asset_id,
                block_index,
                total_blocks,
            } => format!("资产 {asset_id} 的块索引 {block_index} 越界，总块数为 {total_blocks}"),
            Self::BlockNotResident {
                asset_id,
                block_index,
            } => format!("资产 {asset_id} 的块 {block_index} 当前未驻留内存"),
            Self::StreamNotFound { stream_id } => {
                format!("未找到播放流 {stream_id}")
            }
            Self::InvalidPlayhead { stream_id, reason } => {
                format!("播放流 {stream_id} 参数无效：{reason}")
            }
            Self::InvalidPinOperation {
                asset_id,
                block_index,
                reason,
            } => format!("资产 {asset_id} 块 {block_index} 锁定操作无效：{reason}"),
            Self::BudgetExhausted {
                requested_bytes,
                available_bytes,
                pinned_bytes,
                total_budget_bytes,
            } => format!(
                "缓存字节预算不足：请求 {requested_bytes} 字节，可释放空间 {available_bytes} 字节，已锁定 {pinned_bytes} 字节，总预算 {total_budget_bytes} 字节"
            ),
            Self::PinnedBudgetExceeded {
                requested_bytes,
                current_pinned_bytes,
                max_pinned_bytes,
            } => format!(
                "常驻锁定字节数超出上限：请求 {requested_bytes} 字节，当前锁定 {current_pinned_bytes} 字节，锁定上限 {max_pinned_bytes} 字节"
            ),
            Self::BudgetBelowPinned {
                new_budget_bytes,
                pinned_bytes,
            } => format!(
                "新内存预算 {new_budget_bytes} 字节低于当前已锁定字节数 {pinned_bytes} 字节"
            ),
            Self::PrefetchQueueFull {
                current_len,
                max_len,
            } => format!("盘流预读队列已满：当前 {current_len}，上限 {max_len}"),
            Self::PrefetchNotFound {
                asset_id,
                block_index,
            } => format!("未找到资产 {asset_id} 块 {block_index} 的预读任务"),
            Self::InvalidPrefetchTransition {
                asset_id,
                block_index,
                from,
                to,
            } => format!("资产 {asset_id} 块 {block_index} 预读状态非法迁移：{from:?} -> {to:?}"),
            Self::SequenceOverflow => "LRU 单调序号已溢出".to_string(),
        }
    }
}

impl fmt::Display for CacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for CacheError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheBudgetConfig {
    pub total_budget_bytes: u64,
    pub max_pinned_bytes: u64,
    pub soft_watermark_pct: u8,
    pub hard_watermark_pct: u8,
    pub max_prefetch_queue_len: usize,
    pub max_inflight_prefetches: usize,
    pub eviction_policy: EvictionPolicy,
    pub disk_bandwidth_blocks_per_sec: u32,
}

impl CacheBudgetConfig {
    pub fn validate(&self) -> Result<(), CacheError> {
        if self.total_budget_bytes == 0 || self.max_pinned_bytes > self.total_budget_bytes {
            return Err(CacheError::InvalidBudget {
                total_budget_bytes: self.total_budget_bytes,
                max_pinned_bytes: self.max_pinned_bytes,
            });
        }
        if self.soft_watermark_pct == 0
            || self.hard_watermark_pct > 100
            || self.soft_watermark_pct > self.hard_watermark_pct
        {
            return Err(CacheError::InvalidWatermark {
                soft_pct: self.soft_watermark_pct,
                hard_pct: self.hard_watermark_pct,
            });
        }
        Ok(())
    }

    pub fn soft_watermark_bytes(&self) -> u64 {
        self.total_budget_bytes
            .saturating_mul(u64::from(self.soft_watermark_pct))
            / 100
    }

    pub fn hard_watermark_bytes(&self) -> u64 {
        self.total_budget_bytes
            .saturating_mul(u64::from(self.hard_watermark_pct))
            / 100
    }
}

impl Default for CacheBudgetConfig {
    fn default() -> Self {
        Self {
            total_budget_bytes: 64 * 1024 * 1024,
            max_pinned_bytes: 32 * 1024 * 1024,
            soft_watermark_pct: 80,
            hard_watermark_pct: 95,
            max_prefetch_queue_len: 128,
            max_inflight_prefetches: 16,
            eviction_policy: EvictionPolicy::WindowProtectedLru,
            disk_bandwidth_blocks_per_sec: 256,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetStreamSpec {
    pub asset_id: AssetId,
    pub total_blocks: u32,
    pub block_bytes: u64,
    pub tail_block_bytes: u64,
    pub head_pin_blocks: u32,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub frames_per_block: u32,
}

impl AssetStreamSpec {
    pub fn validate(&self) -> Result<(), CacheError> {
        if self.total_blocks == 0 {
            return Err(CacheError::InvalidAssetSpec {
                asset_id: self.asset_id.0,
                reason: "总块数必须大于零",
            });
        }
        if self.block_bytes == 0 || self.tail_block_bytes == 0 {
            return Err(CacheError::InvalidAssetSpec {
                asset_id: self.asset_id.0,
                reason: "块字节大小必须大于零",
            });
        }
        if self.tail_block_bytes > self.block_bytes {
            return Err(CacheError::InvalidAssetSpec {
                asset_id: self.asset_id.0,
                reason: "尾块字节数不能大于标准块字节数",
            });
        }
        if self.head_pin_blocks > self.total_blocks {
            return Err(CacheError::InvalidAssetSpec {
                asset_id: self.asset_id.0,
                reason: "头部常驻锁定块数不能超过总块数",
            });
        }
        if self.sample_rate_hz == 0 || self.channel_count == 0 || self.frames_per_block == 0 {
            return Err(CacheError::InvalidAssetSpec {
                asset_id: self.asset_id.0,
                reason: "采样率、声道数与每块帧数必须大于零",
            });
        }
        Ok(())
    }

    pub fn byte_size_of(&self, block_index: u32) -> Result<u64, CacheError> {
        if block_index >= self.total_blocks {
            return Err(CacheError::BlockOutOfRange {
                asset_id: self.asset_id.0,
                block_index,
                total_blocks: self.total_blocks,
            });
        }
        if block_index + 1 == self.total_blocks {
            Ok(self.tail_block_bytes)
        } else {
            Ok(self.block_bytes)
        }
    }

    pub fn is_head_block(&self, block_index: u32) -> bool {
        block_index < self.head_pin_blocks
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayheadState {
    pub stream_id: StreamId,
    pub asset_id: AssetId,
    pub current_block: u32,
    pub direction: PlaybackDirection,
    pub speed_milli: u32,
    pub lookahead_blocks: u32,
    pub lookbehind_blocks: u32,
    pub loop_range: Option<(u32, u32)>,
}

impl PlayheadState {
    pub fn validate(&self, spec: &AssetStreamSpec) -> Result<(), CacheError> {
        if self.current_block >= spec.total_blocks {
            return Err(CacheError::BlockOutOfRange {
                asset_id: self.asset_id.0,
                block_index: self.current_block,
                total_blocks: spec.total_blocks,
            });
        }
        if self.speed_milli == 0 {
            return Err(CacheError::InvalidPlayhead {
                stream_id: self.stream_id.0,
                reason: "播放倍率必须大于零",
            });
        }
        if let Some((start, end)) = self.loop_range
            && (start > end || end >= spec.total_blocks)
        {
            return Err(CacheError::InvalidPlayhead {
                stream_id: self.stream_id.0,
                reason: "循环区间非法或超出资产总块数",
            });
        }
        Ok(())
    }

    pub fn window_blocks(&self, total_blocks: u32) -> Vec<(u32, u32)> {
        let mut out = Vec::new();
        let mut seen = BTreeSet::new();
        if total_blocks == 0 {
            return out;
        }
        if seen.insert(self.current_block) {
            out.push((self.current_block, 0));
        }
        let step_dir: i64 = match self.direction {
            PlaybackDirection::Forward => 1,
            PlaybackDirection::Reverse => -1,
        };
        for dist in 1..=self.lookahead_blocks {
            if let Some(idx) = self.step_block(self.current_block, step_dir, dist, total_blocks)
                && seen.insert(idx)
            {
                let urgency = dist.saturating_mul(2);
                out.push((idx, urgency));
            }
        }
        let back_dir = -step_dir;
        for dist in 1..=self.lookbehind_blocks {
            if let Some(idx) = self.step_block(self.current_block, back_dir, dist, total_blocks)
                && seen.insert(idx)
            {
                let urgency = dist.saturating_mul(4).saturating_add(1);
                out.push((idx, urgency));
            }
        }
        out
    }

    fn step_block(&self, base: u32, dir: i64, dist: u32, total_blocks: u32) -> Option<u32> {
        let offset = i64::from(dist).checked_mul(dir)?;
        if let Some((loop_start, loop_end)) = self.loop_range
            && base >= loop_start
            && base <= loop_end
        {
            let span = i64::from(loop_end - loop_start + 1);
            let rel = (i64::from(base - loop_start) + offset).rem_euclid(span);
            let mapped = u32::try_from(rel).ok()?;
            return Some(loop_start + mapped);
        }
        let raw = i64::from(base).checked_add(offset)?;
        if raw < 0 || raw >= i64::from(total_blocks) {
            None
        } else {
            u32::try_from(raw).ok()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheBlockEntry {
    pub key: BlockKey,
    pub byte_size: u64,
    pub last_access_seq: u64,
    pub access_count: u64,
    pub pin_reasons: BTreeMap<PinReason, u32>,
    pub from_prefetch: bool,
    pub payload_checksum: u64,
}

impl CacheBlockEntry {
    pub fn total_pin_count(&self) -> u32 {
        self.pin_reasons
            .values()
            .fold(0u32, |acc, v| acc.saturating_add(*v))
    }

    pub fn is_pinned(&self) -> bool {
        self.total_pin_count() > 0
    }

    pub fn is_head_pinned(&self) -> bool {
        self.pin_reasons
            .get(&PinReason::HeadResident)
            .copied()
            .unwrap_or(0)
            > 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefetchRequest {
    pub key: BlockKey,
    pub stream_id: StreamId,
    pub byte_size: u64,
    pub priority: u32,
    pub state: PrefetchState,
    pub enqueued_seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionRecord {
    pub key: BlockKey,
    pub freed_bytes: u64,
    pub last_access_seq: u64,
    pub was_in_window: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadOutcome {
    pub key: BlockKey,
    pub hit: bool,
    pub head_pinned: bool,
    pub prefetched: bool,
    pub byte_size: u64,
    pub underrun: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CacheTelemetry {
    pub total_reads: u64,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub head_pin_hits: u64,
    pub prefetch_hits: u64,
    pub evictions: u64,
    pub evicted_bytes: u64,
    pub window_evictions: u64,
    pub prefetch_enqueued: u64,
    pub prefetch_completed: u64,
    pub prefetch_canceled: u64,
    pub prefetch_failed: u64,
    pub budget_rejections: u64,
    pub peak_resident_bytes: u64,
    pub underrun_events: u64,
}

impl CacheTelemetry {
    pub fn hit_rate_bps(&self) -> u32 {
        ratio_bps(self.cache_hits, self.total_reads)
    }

    pub fn miss_rate_bps(&self) -> u32 {
        if self.total_reads == 0 {
            0
        } else {
            10_000u32.saturating_sub(self.hit_rate_bps())
        }
    }

    pub fn prefetch_effectiveness_bps(&self) -> u32 {
        ratio_bps(self.prefetch_hits, self.prefetch_completed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnderrunRiskAssessment {
    pub level: UnderrunRiskLevel,
    pub risk_score: u32,
    pub active_window_blocks: u32,
    pub resident_window_blocks: u32,
    pub missing_window_blocks: u32,
    pub window_coverage_bps: u32,
    pub hit_rate_bps: u32,
    pub utilization_bps: u32,
    pub pinned_ratio_bps: u32,
    pub inflight_prefetches: usize,
    pub queued_prefetches: usize,
    pub estimated_drain_pressure_bps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheSnapshot {
    pub total_budget_bytes: u64,
    pub resident_bytes: u64,
    pub pinned_bytes: u64,
    pub evictable_bytes: u64,
    pub resident_blocks: usize,
    pub pinned_blocks: usize,
    pub registered_assets: usize,
    pub active_streams: usize,
    pub queued_prefetches: usize,
    pub inflight_prefetches: usize,
    pub telemetry: CacheTelemetry,
    pub risk: UnderrunRiskAssessment,
    pub state_digest: u64,
}

fn ratio_bps(numer: u64, denom: u64) -> u32 {
    if denom == 0 {
        return 0;
    }
    let scaled = numer.saturating_mul(10_000) / denom;
    let clamped = scaled.min(10_000);
    clamped as u32
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

pub struct SampleCacheEngine {
    config: CacheBudgetConfig,
    assets: BTreeMap<AssetId, AssetStreamSpec>,
    entries: BTreeMap<BlockKey, CacheBlockEntry>,
    lru_order: BTreeMap<u64, BlockKey>,
    streams: BTreeMap<StreamId, PlayheadState>,
    prefetch_queue: BTreeMap<BlockKey, PrefetchRequest>,
    eviction_log: Vec<EvictionRecord>,
    next_seq: u64,
    resident_bytes: u64,
    pinned_bytes: u64,
    telemetry: CacheTelemetry,
}

impl SampleCacheEngine {
    pub fn new(config: CacheBudgetConfig) -> Result<Self, CacheError> {
        config.validate()?;
        Ok(Self {
            config,
            assets: BTreeMap::new(),
            entries: BTreeMap::new(),
            lru_order: BTreeMap::new(),
            streams: BTreeMap::new(),
            prefetch_queue: BTreeMap::new(),
            eviction_log: Vec::new(),
            next_seq: 1,
            resident_bytes: 0,
            pinned_bytes: 0,
            telemetry: CacheTelemetry::default(),
        })
    }

    pub fn config(&self) -> &CacheBudgetConfig {
        &self.config
    }

    pub fn resident_bytes(&self) -> u64 {
        self.resident_bytes
    }

    pub fn pinned_bytes(&self) -> u64 {
        self.pinned_bytes
    }

    pub fn evictable_bytes(&self) -> u64 {
        self.resident_bytes.saturating_sub(self.pinned_bytes)
    }

    pub fn resident_block_count(&self) -> usize {
        self.entries.len()
    }

    pub fn telemetry(&self) -> &CacheTelemetry {
        &self.telemetry
    }

    pub fn eviction_log(&self) -> &[EvictionRecord] {
        &self.eviction_log
    }

    pub fn is_resident(&self, key: BlockKey) -> bool {
        self.entries.contains_key(&key)
    }

    pub fn get_entry(&self, key: BlockKey) -> Option<&CacheBlockEntry> {
        self.entries.get(&key)
    }

    pub fn register_asset(
        &mut self,
        spec: AssetStreamSpec,
        preload_head: bool,
    ) -> Result<Vec<BlockKey>, CacheError> {
        spec.validate()?;
        if self.assets.contains_key(&spec.asset_id) {
            return Err(CacheError::DuplicateAsset {
                asset_id: spec.asset_id.0,
            });
        }
        let head_count = spec.head_pin_blocks;
        let asset_id = spec.asset_id;
        let mut required_head_bytes = 0u64;
        if preload_head {
            for idx in 0..head_count {
                required_head_bytes = required_head_bytes.saturating_add(spec.byte_size_of(idx)?);
            }
            if self.pinned_bytes.saturating_add(required_head_bytes) > self.config.max_pinned_bytes
            {
                self.telemetry.budget_rejections =
                    self.telemetry.budget_rejections.saturating_add(1);
                return Err(CacheError::PinnedBudgetExceeded {
                    requested_bytes: required_head_bytes,
                    current_pinned_bytes: self.pinned_bytes,
                    max_pinned_bytes: self.config.max_pinned_bytes,
                });
            }
            let evictable = self.compute_evictable_capacity(false);
            let max_available = self
                .config
                .total_budget_bytes
                .saturating_sub(self.resident_bytes)
                .saturating_add(evictable);
            if required_head_bytes > max_available {
                self.telemetry.budget_rejections =
                    self.telemetry.budget_rejections.saturating_add(1);
                return Err(CacheError::BudgetExhausted {
                    requested_bytes: required_head_bytes,
                    available_bytes: max_available,
                    pinned_bytes: self.pinned_bytes,
                    total_budget_bytes: self.config.total_budget_bytes,
                });
            }
        }
        self.assets.insert(asset_id, spec);
        let mut loaded = Vec::new();
        if preload_head {
            for idx in 0..head_count {
                let key = BlockKey::new(asset_id, idx);
                let checksum = 0x517c_c1b7_2722_0a95u64
                    ^ asset_id.0.rotate_left(13)
                    ^ u64::from(idx).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                self.insert_block(key, checksum, false)?;
                self.pin_block(key, PinReason::HeadResident)?;
                loaded.push(key);
            }
        }
        Ok(loaded)
    }

    pub fn unregister_asset(&mut self, asset_id: AssetId) -> Result<u64, CacheError> {
        if self.assets.remove(&asset_id).is_none() {
            return Err(CacheError::AssetNotFound {
                asset_id: asset_id.0,
            });
        }
        self.streams.retain(|_, s| s.asset_id != asset_id);
        let keys_to_remove: Vec<BlockKey> = self
            .entries
            .keys()
            .copied()
            .filter(|k| k.asset_id == asset_id)
            .collect();
        let mut freed = 0u64;
        for key in keys_to_remove {
            if let Some(entry) = self.entries.remove(&key) {
                self.lru_order.remove(&entry.last_access_seq);
                self.resident_bytes = self.resident_bytes.saturating_sub(entry.byte_size);
                if entry.is_pinned() {
                    self.pinned_bytes = self.pinned_bytes.saturating_sub(entry.byte_size);
                }
                freed = freed.saturating_add(entry.byte_size);
            }
        }
        let canceled: Vec<BlockKey> = self
            .prefetch_queue
            .keys()
            .copied()
            .filter(|k| k.asset_id == asset_id)
            .collect();
        for key in canceled {
            self.prefetch_queue.remove(&key);
            self.telemetry.prefetch_canceled = self.telemetry.prefetch_canceled.saturating_add(1);
        }
        Ok(freed)
    }

    pub fn insert_block(
        &mut self,
        key: BlockKey,
        payload_checksum: u64,
        from_prefetch: bool,
    ) -> Result<Vec<EvictionRecord>, CacheError> {
        let spec = self
            .assets
            .get(&key.asset_id)
            .ok_or(CacheError::AssetNotFound {
                asset_id: key.asset_id.0,
            })?;
        let byte_size = spec.byte_size_of(key.block_index)?;
        let auto_head_pin = spec.is_head_block(key.block_index);
        if self.entries.contains_key(&key) {
            self.touch_entry(key)?;
            if let Some(entry) = self.entries.get_mut(&key) {
                entry.payload_checksum = payload_checksum;
            }
            return Ok(Vec::new());
        }
        if byte_size > self.config.total_budget_bytes {
            self.telemetry.budget_rejections = self.telemetry.budget_rejections.saturating_add(1);
            return Err(CacheError::BudgetExhausted {
                requested_bytes: byte_size,
                available_bytes: 0,
                pinned_bytes: self.pinned_bytes,
                total_budget_bytes: self.config.total_budget_bytes,
            });
        }
        if auto_head_pin
            && self.pinned_bytes.saturating_add(byte_size) > self.config.max_pinned_bytes
        {
            self.telemetry.budget_rejections = self.telemetry.budget_rejections.saturating_add(1);
            return Err(CacheError::PinnedBudgetExceeded {
                requested_bytes: byte_size,
                current_pinned_bytes: self.pinned_bytes,
                max_pinned_bytes: self.config.max_pinned_bytes,
            });
        }
        let target_resident = self.config.total_budget_bytes.saturating_sub(byte_size);
        let evicted = self.evict_down_to(target_resident, Some(key))?;
        let seq = self.alloc_seq()?;
        let mut pin_reasons = BTreeMap::new();
        if auto_head_pin {
            pin_reasons.insert(PinReason::HeadResident, 1);
            self.pinned_bytes = self.pinned_bytes.saturating_add(byte_size);
        }
        let entry = CacheBlockEntry {
            key,
            byte_size,
            last_access_seq: seq,
            access_count: 1,
            pin_reasons,
            from_prefetch,
            payload_checksum,
        };
        self.entries.insert(key, entry);
        self.lru_order.insert(seq, key);
        self.resident_bytes = self.resident_bytes.saturating_add(byte_size);
        if self.resident_bytes > self.telemetry.peak_resident_bytes {
            self.telemetry.peak_resident_bytes = self.resident_bytes;
        }
        self.prefetch_queue.remove(&key);
        Ok(evicted)
    }

    pub fn pin_block(&mut self, key: BlockKey, reason: PinReason) -> Result<u32, CacheError> {
        let (byte_size, was_pinned) = match self.entries.get(&key) {
            Some(entry) => (entry.byte_size, entry.is_pinned()),
            None => {
                return Err(CacheError::BlockNotResident {
                    asset_id: key.asset_id.0,
                    block_index: key.block_index,
                });
            }
        };
        if !was_pinned && self.pinned_bytes.saturating_add(byte_size) > self.config.max_pinned_bytes
        {
            return Err(CacheError::PinnedBudgetExceeded {
                requested_bytes: byte_size,
                current_pinned_bytes: self.pinned_bytes,
                max_pinned_bytes: self.config.max_pinned_bytes,
            });
        }
        let entry = match self.entries.get_mut(&key) {
            Some(e) => e,
            None => {
                return Err(CacheError::BlockNotResident {
                    asset_id: key.asset_id.0,
                    block_index: key.block_index,
                });
            }
        };
        let count = entry.pin_reasons.entry(reason).or_insert(0);
        *count = count.saturating_add(1);
        if !was_pinned {
            self.pinned_bytes = self.pinned_bytes.saturating_add(byte_size);
        }
        Ok(entry.total_pin_count())
    }

    pub fn unpin_block(&mut self, key: BlockKey, reason: PinReason) -> Result<u32, CacheError> {
        let entry = match self.entries.get_mut(&key) {
            Some(e) => e,
            None => {
                return Err(CacheError::BlockNotResident {
                    asset_id: key.asset_id.0,
                    block_index: key.block_index,
                });
            }
        };
        let current = entry.pin_reasons.get(&reason).copied().unwrap_or(0);
        if current == 0 {
            return Err(CacheError::InvalidPinOperation {
                asset_id: key.asset_id.0,
                block_index: key.block_index,
                reason: "当前块未持有指定类型的锁定",
            });
        }
        let byte_size = entry.byte_size;
        if current == 1 {
            entry.pin_reasons.remove(&reason);
        } else {
            entry.pin_reasons.insert(reason, current - 1);
        }
        let remaining = entry.total_pin_count();
        if remaining == 0 {
            self.pinned_bytes = self.pinned_bytes.saturating_sub(byte_size);
        }
        Ok(remaining)
    }

    pub fn read_block(
        &mut self,
        key: BlockKey,
        realtime_playback: bool,
    ) -> Result<ReadOutcome, CacheError> {
        let spec = self
            .assets
            .get(&key.asset_id)
            .ok_or(CacheError::AssetNotFound {
                asset_id: key.asset_id.0,
            })?;
        let byte_size = spec.byte_size_of(key.block_index)?;
        self.telemetry.total_reads = self.telemetry.total_reads.saturating_add(1);
        if self.entries.contains_key(&key) {
            self.touch_entry(key)?;
            let (head_pinned, prefetched) = match self.entries.get(&key) {
                Some(e) => (e.is_head_pinned(), e.from_prefetch),
                None => (false, false),
            };
            self.telemetry.cache_hits = self.telemetry.cache_hits.saturating_add(1);
            if head_pinned {
                self.telemetry.head_pin_hits = self.telemetry.head_pin_hits.saturating_add(1);
            }
            if prefetched {
                self.telemetry.prefetch_hits = self.telemetry.prefetch_hits.saturating_add(1);
            }
            return Ok(ReadOutcome {
                key,
                hit: true,
                head_pinned,
                prefetched,
                byte_size,
                underrun: false,
            });
        }
        self.telemetry.cache_misses = self.telemetry.cache_misses.saturating_add(1);
        if realtime_playback {
            self.telemetry.underrun_events = self.telemetry.underrun_events.saturating_add(1);
        }
        Ok(ReadOutcome {
            key,
            hit: false,
            head_pinned: false,
            prefetched: false,
            byte_size,
            underrun: realtime_playback,
        })
    }

    pub fn upsert_playhead(&mut self, state: PlayheadState) -> Result<(), CacheError> {
        let spec = self
            .assets
            .get(&state.asset_id)
            .ok_or(CacheError::AssetNotFound {
                asset_id: state.asset_id.0,
            })?;
        state.validate(spec)?;
        self.streams.insert(state.stream_id, state);
        Ok(())
    }

    pub fn remove_playhead(&mut self, stream_id: StreamId) -> Result<(), CacheError> {
        if self.streams.remove(&stream_id).is_none() {
            return Err(CacheError::StreamNotFound {
                stream_id: stream_id.0,
            });
        }
        Ok(())
    }

    pub fn plan_prefetch(
        &mut self,
        stream_id: StreamId,
    ) -> Result<Vec<PrefetchRequest>, CacheError> {
        let playhead = self
            .streams
            .get(&stream_id)
            .cloned()
            .ok_or(CacheError::StreamNotFound {
                stream_id: stream_id.0,
            })?;
        let spec =
            self.assets
                .get(&playhead.asset_id)
                .cloned()
                .ok_or(CacheError::AssetNotFound {
                    asset_id: playhead.asset_id.0,
                })?;
        let window = playhead.window_blocks(spec.total_blocks);
        let mut planned = Vec::new();
        let mut candidates = Vec::new();
        for (block_idx, priority) in window {
            let key = BlockKey::new(playhead.asset_id, block_idx);
            if self.entries.contains_key(&key) || self.prefetch_queue.contains_key(&key) {
                continue;
            }
            candidates.push((priority, key));
        }
        candidates.sort_by_key(|(prio, k)| (*prio, k.asset_id, k.block_index));
        for (priority, key) in candidates {
            if self.prefetch_queue.len() >= self.config.max_prefetch_queue_len {
                break;
            }
            let byte_size = spec.byte_size_of(key.block_index)?;
            let seq = self.alloc_seq()?;
            let req = PrefetchRequest {
                key,
                stream_id,
                byte_size,
                priority,
                state: PrefetchState::Queued,
                enqueued_seq: seq,
            };
            self.prefetch_queue.insert(key, req.clone());
            self.telemetry.prefetch_enqueued = self.telemetry.prefetch_enqueued.saturating_add(1);
            planned.push(req);
        }
        Ok(planned)
    }

    pub fn dispatch_inflight_prefetches(&mut self) -> Vec<BlockKey> {
        let current_inflight = self
            .prefetch_queue
            .values()
            .filter(|r| r.state == PrefetchState::InFlight)
            .count();
        let slots = self
            .config
            .max_inflight_prefetches
            .saturating_sub(current_inflight);
        if slots == 0 {
            return Vec::new();
        }
        let mut queued: Vec<(u32, u64, BlockKey)> = self
            .prefetch_queue
            .values()
            .filter(|r| r.state == PrefetchState::Queued)
            .map(|r| (r.priority, r.enqueued_seq, r.key))
            .collect();
        queued.sort();
        let mut dispatched = Vec::new();
        for (_, _, key) in queued.into_iter().take(slots) {
            if let Some(req) = self.prefetch_queue.get_mut(&key) {
                req.state = PrefetchState::InFlight;
                dispatched.push(key);
            }
        }
        dispatched
    }

    pub fn complete_prefetch_load(
        &mut self,
        key: BlockKey,
        payload_checksum: u64,
    ) -> Result<Vec<EvictionRecord>, CacheError> {
        let state = match self.prefetch_queue.get(&key) {
            Some(r) => r.state,
            None => {
                return Err(CacheError::PrefetchNotFound {
                    asset_id: key.asset_id.0,
                    block_index: key.block_index,
                });
            }
        };
        if state != PrefetchState::InFlight && state != PrefetchState::Queued {
            return Err(CacheError::InvalidPrefetchTransition {
                asset_id: key.asset_id.0,
                block_index: key.block_index,
                from: state,
                to: PrefetchState::Resident,
            });
        }
        let evicted = self.insert_block(key, payload_checksum, true)?;
        self.telemetry.prefetch_completed = self.telemetry.prefetch_completed.saturating_add(1);
        Ok(evicted)
    }

    pub fn fail_prefetch(&mut self, key: BlockKey) -> Result<(), CacheError> {
        let req = match self.prefetch_queue.get_mut(&key) {
            Some(r) => r,
            None => {
                return Err(CacheError::PrefetchNotFound {
                    asset_id: key.asset_id.0,
                    block_index: key.block_index,
                });
            }
        };
        if req.state != PrefetchState::InFlight && req.state != PrefetchState::Queued {
            return Err(CacheError::InvalidPrefetchTransition {
                asset_id: key.asset_id.0,
                block_index: key.block_index,
                from: req.state,
                to: PrefetchState::Failed,
            });
        }
        req.state = PrefetchState::Failed;
        self.prefetch_queue.remove(&key);
        self.telemetry.prefetch_failed = self.telemetry.prefetch_failed.saturating_add(1);
        Ok(())
    }

    pub fn cancel_out_of_window_prefetches(&mut self) -> usize {
        let active_window = self.collect_active_window_keys();
        let to_cancel: Vec<BlockKey> = self
            .prefetch_queue
            .iter()
            .filter(|(k, r)| r.state == PrefetchState::Queued && !active_window.contains(k))
            .map(|(k, _)| *k)
            .collect();
        let count = to_cancel.len();
        for key in to_cancel {
            self.prefetch_queue.remove(&key);
            self.telemetry.prefetch_canceled = self.telemetry.prefetch_canceled.saturating_add(1);
        }
        count
    }

    pub fn trim_to_soft_watermark(&mut self) -> Result<Vec<EvictionRecord>, CacheError> {
        let target = self.config.soft_watermark_bytes();
        if self.resident_bytes <= target {
            return Ok(Vec::new());
        }
        self.evict_down_to_best_effort(target)
    }

    pub fn reconfigure_budget(
        &mut self,
        new_config: CacheBudgetConfig,
    ) -> Result<Vec<EvictionRecord>, CacheError> {
        new_config.validate()?;
        if new_config.total_budget_bytes < self.pinned_bytes {
            return Err(CacheError::BudgetBelowPinned {
                new_budget_bytes: new_config.total_budget_bytes,
                pinned_bytes: self.pinned_bytes,
            });
        }
        if new_config.max_pinned_bytes < self.pinned_bytes {
            return Err(CacheError::PinnedBudgetExceeded {
                requested_bytes: self.pinned_bytes,
                current_pinned_bytes: self.pinned_bytes,
                max_pinned_bytes: new_config.max_pinned_bytes,
            });
        }
        self.config = new_config;
        let target = self.config.total_budget_bytes;
        if self.resident_bytes > target {
            self.evict_down_to(target, None)
        } else {
            Ok(Vec::new())
        }
    }

    pub fn assess_underrun_risk(&self) -> UnderrunRiskAssessment {
        let active_window = self.collect_active_window_keys();
        let active_count = active_window.len() as u32;
        let mut resident_in_window = 0u32;
        for key in &active_window {
            if self.entries.contains_key(key) {
                resident_in_window = resident_in_window.saturating_add(1);
            }
        }
        let missing_in_window = active_count.saturating_sub(resident_in_window);
        let window_coverage_bps = if active_count == 0 {
            10_000
        } else {
            ratio_bps(u64::from(resident_in_window), u64::from(active_count))
        };
        let hit_rate_bps = self.telemetry.hit_rate_bps();
        let utilization_bps = ratio_bps(self.resident_bytes, self.config.total_budget_bytes);
        let pinned_ratio_bps = ratio_bps(self.pinned_bytes, self.config.total_budget_bytes);
        let inflight_prefetches = self
            .prefetch_queue
            .values()
            .filter(|r| r.state == PrefetchState::InFlight)
            .count();
        let queued_prefetches = self
            .prefetch_queue
            .values()
            .filter(|r| r.state == PrefetchState::Queued)
            .count();
        let demand_blocks_per_sec = self.streams.values().fold(0u64, |acc, s| {
            let spec_fps = self
                .assets
                .get(&s.asset_id)
                .map(|a| {
                    u64::from(a.sample_rate_hz) * u64::from(s.speed_milli)
                        / 1000
                        / u64::from(a.frames_per_block.max(1))
                })
                .unwrap_or(0);
            acc.saturating_add(spec_fps.max(1))
        });
        let estimated_drain_pressure_bps = ratio_bps(
            demand_blocks_per_sec,
            u64::from(self.config.disk_bandwidth_blocks_per_sec.max(1)),
        );
        let missing_penalty = if active_count == 0 {
            0
        } else {
            (10_000u32.saturating_sub(window_coverage_bps)) * 45 / 10_000
        };
        let miss_penalty = if self.telemetry.total_reads == 0 {
            0
        } else {
            self.telemetry.miss_rate_bps() * 25 / 10_000
        };
        let pin_penalty = if pinned_ratio_bps >= 8_500 {
            15
        } else if pinned_ratio_bps >= 7_000 {
            8
        } else {
            0
        };
        let drain_penalty = (estimated_drain_pressure_bps * 15 / 10_000).min(15);
        let risk_score = missing_penalty
            .saturating_add(miss_penalty)
            .saturating_add(pin_penalty)
            .saturating_add(drain_penalty)
            .min(100);
        let level = if risk_score >= 70 || (active_count > 0 && resident_in_window == 0) {
            UnderrunRiskLevel::Critical
        } else if risk_score >= 45 {
            UnderrunRiskLevel::High
        } else if risk_score >= 20 {
            UnderrunRiskLevel::Moderate
        } else {
            UnderrunRiskLevel::Low
        };
        UnderrunRiskAssessment {
            level,
            risk_score,
            active_window_blocks: active_count,
            resident_window_blocks: resident_in_window,
            missing_window_blocks: missing_in_window,
            window_coverage_bps,
            hit_rate_bps,
            utilization_bps,
            pinned_ratio_bps,
            inflight_prefetches,
            queued_prefetches,
            estimated_drain_pressure_bps,
        }
    }

    pub fn snapshot(&self) -> CacheSnapshot {
        let risk = self.assess_underrun_risk();
        let pinned_blocks = self.entries.values().filter(|e| e.is_pinned()).count();
        let mut digest = 0xcbf2_9ce4_8422_2325u64;
        fnv1a_update(&mut digest, &self.config.total_budget_bytes.to_le_bytes());
        fnv1a_update(&mut digest, &self.resident_bytes.to_le_bytes());
        fnv1a_update(&mut digest, &self.pinned_bytes.to_le_bytes());
        fnv1a_update(&mut digest, &self.telemetry.total_reads.to_le_bytes());
        fnv1a_update(&mut digest, &self.telemetry.cache_hits.to_le_bytes());
        fnv1a_update(&mut digest, &self.telemetry.evictions.to_le_bytes());
        for (key, entry) in &self.entries {
            fnv1a_update(&mut digest, &key.asset_id.0.to_le_bytes());
            fnv1a_update(&mut digest, &key.block_index.to_le_bytes());
            fnv1a_update(&mut digest, &entry.last_access_seq.to_le_bytes());
            fnv1a_update(&mut digest, &entry.total_pin_count().to_le_bytes());
            fnv1a_update(&mut digest, &entry.payload_checksum.to_le_bytes());
        }
        CacheSnapshot {
            total_budget_bytes: self.config.total_budget_bytes,
            resident_bytes: self.resident_bytes,
            pinned_bytes: self.pinned_bytes,
            evictable_bytes: self.evictable_bytes(),
            resident_blocks: self.entries.len(),
            pinned_blocks,
            registered_assets: self.assets.len(),
            active_streams: self.streams.len(),
            queued_prefetches: risk.queued_prefetches,
            inflight_prefetches: risk.inflight_prefetches,
            telemetry: self.telemetry.clone(),
            risk,
            state_digest: digest,
        }
    }

    fn alloc_seq(&mut self) -> Result<u64, CacheError> {
        let seq = self.next_seq;
        self.next_seq = seq.checked_add(1).ok_or(CacheError::SequenceOverflow)?;
        Ok(seq)
    }

    fn touch_entry(&mut self, key: BlockKey) -> Result<(), CacheError> {
        let new_seq = self.alloc_seq()?;
        let entry = match self.entries.get_mut(&key) {
            Some(e) => e,
            None => {
                return Err(CacheError::BlockNotResident {
                    asset_id: key.asset_id.0,
                    block_index: key.block_index,
                });
            }
        };
        let old_seq = entry.last_access_seq;
        entry.last_access_seq = new_seq;
        entry.access_count = entry.access_count.saturating_add(1);
        self.lru_order.remove(&old_seq);
        self.lru_order.insert(new_seq, key);
        Ok(())
    }

    fn collect_active_window_keys(&self) -> BTreeSet<BlockKey> {
        let mut keys = BTreeSet::new();
        for stream in self.streams.values() {
            if let Some(spec) = self.assets.get(&stream.asset_id) {
                for (block_idx, _) in stream.window_blocks(spec.total_blocks) {
                    keys.insert(BlockKey::new(stream.asset_id, block_idx));
                }
            }
        }
        keys
    }

    fn compute_evictable_capacity(&self, exclude_window: bool) -> u64 {
        let window_keys = if exclude_window {
            self.collect_active_window_keys()
        } else {
            BTreeSet::new()
        };
        self.entries
            .values()
            .filter(|e| !e.is_pinned() && (!exclude_window || !window_keys.contains(&e.key)))
            .fold(0u64, |acc, e| acc.saturating_add(e.byte_size))
    }

    fn evict_down_to(
        &mut self,
        target_resident_bytes: u64,
        incoming: Option<BlockKey>,
    ) -> Result<Vec<EvictionRecord>, CacheError> {
        if self.resident_bytes <= target_resident_bytes {
            return Ok(Vec::new());
        }
        let need_to_free = self.resident_bytes.saturating_sub(target_resident_bytes);
        let max_evictable = self.compute_evictable_capacity(false);
        if max_evictable < need_to_free {
            self.telemetry.budget_rejections = self.telemetry.budget_rejections.saturating_add(1);
            return Err(CacheError::BudgetExhausted {
                requested_bytes: incoming
                    .and_then(|k| {
                        self.assets
                            .get(&k.asset_id)?
                            .byte_size_of(k.block_index)
                            .ok()
                    })
                    .unwrap_or(need_to_free),
                available_bytes: self
                    .config
                    .total_budget_bytes
                    .saturating_sub(self.resident_bytes)
                    .saturating_add(max_evictable),
                pinned_bytes: self.pinned_bytes,
                total_budget_bytes: self.config.total_budget_bytes,
            });
        }
        self.evict_down_to_best_effort(target_resident_bytes)
    }

    fn evict_down_to_best_effort(
        &mut self,
        target_resident_bytes: u64,
    ) -> Result<Vec<EvictionRecord>, CacheError> {
        let mut evicted = Vec::new();
        let active_window = self.collect_active_window_keys();
        let prefer_non_window = self.config.eviction_policy == EvictionPolicy::WindowProtectedLru;
        if prefer_non_window {
            let candidates: Vec<(u64, BlockKey)> = self
                .lru_order
                .iter()
                .filter_map(|(seq, key)| {
                    let entry = self.entries.get(key)?;
                    if entry.is_pinned() || active_window.contains(key) {
                        None
                    } else {
                        Some((*seq, *key))
                    }
                })
                .collect();
            for (seq, key) in candidates {
                if self.resident_bytes <= target_resident_bytes {
                    break;
                }
                if let Some(rec) = self.remove_evicted_entry(seq, key, false) {
                    evicted.push(rec);
                }
            }
        }
        if self.resident_bytes > target_resident_bytes {
            let fallback: Vec<(u64, BlockKey)> = self
                .lru_order
                .iter()
                .filter_map(|(seq, key)| {
                    let entry = self.entries.get(key)?;
                    if entry.is_pinned() {
                        None
                    } else {
                        Some((*seq, *key))
                    }
                })
                .collect();
            for (seq, key) in fallback {
                if self.resident_bytes <= target_resident_bytes {
                    break;
                }
                let was_in_window = active_window.contains(&key);
                if let Some(rec) = self.remove_evicted_entry(seq, key, was_in_window) {
                    evicted.push(rec);
                }
            }
        }
        Ok(evicted)
    }

    fn remove_evicted_entry(
        &mut self,
        seq: u64,
        key: BlockKey,
        was_in_window: bool,
    ) -> Option<EvictionRecord> {
        let entry = self.entries.remove(&key)?;
        self.lru_order.remove(&seq);
        self.resident_bytes = self.resident_bytes.saturating_sub(entry.byte_size);
        self.telemetry.evictions = self.telemetry.evictions.saturating_add(1);
        self.telemetry.evicted_bytes = self.telemetry.evicted_bytes.saturating_add(entry.byte_size);
        if was_in_window {
            self.telemetry.window_evictions = self.telemetry.window_evictions.saturating_add(1);
        }
        let rec = EvictionRecord {
            key,
            freed_bytes: entry.byte_size,
            last_access_seq: seq,
            was_in_window,
        };
        self.eviction_log.push(rec.clone());
        Some(rec)
    }
}

#[cfg(test)]
mod tests;
