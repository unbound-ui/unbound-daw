use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::disk_stream_cache::watermark::{
    DiskStreamCacheError, EvictionSummary, MemoryWatermarkGuard, MemoryWatermarkPolicy,
    WatermarkLevel,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct StreamBlockKey {
    pub asset_id: u64,
    pub block_index: u64,
}

impl StreamBlockKey {
    #[must_use]
    pub const fn new(asset_id: u64, block_index: u64) -> Self {
        Self {
            asset_id,
            block_index,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamBlockEntry {
    pub key: StreamBlockKey,
    pub frame_count: u32,
    pub byte_size: usize,
    pub pinned: bool,
    pub last_access_seq: u64,
    pub checksum_fnv1a: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CacheMetrics {
    pub hits: u64,
    pub misses: u64,
    pub inserts: u64,
    pub evictions: u64,
    pub rejected_hard_limit: u64,
    pub resident_blocks: usize,
    pub pinned_blocks: usize,
    pub resident_bytes: usize,
    pub peak_resident_bytes: usize,
}

impl CacheMetrics {
    #[must_use]
    pub fn hit_rate(&self) -> f64 {
        let total = self.hits.saturating_add(self.misses);
        if total == 0 {
            return 1.0;
        }
        self.hits as f64 / total as f64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheLookupOutcome {
    Hit {
        key: StreamBlockKey,
        frame_count: u32,
        checksum_fnv1a: u64,
    },
    Miss {
        key: StreamBlockKey,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheInsertOutcome {
    pub replaced_existing: bool,
    pub evicted_blocks: usize,
    pub reclaimed_bytes: usize,
    pub watermark_level: WatermarkLevel,
}

#[derive(Debug, Clone)]
pub struct BoundedBlockCache {
    entries: BTreeMap<StreamBlockKey, StreamBlockEntry>,
    lru_order: BTreeMap<u64, StreamBlockKey>,
    next_seq: u64,
    watermark: MemoryWatermarkGuard,
    metrics: CacheMetrics,
}

impl BoundedBlockCache {
    pub fn new(policy: MemoryWatermarkPolicy) -> Result<Self, DiskStreamCacheError> {
        let watermark = MemoryWatermarkGuard::new(policy)?;
        Ok(Self {
            entries: BTreeMap::new(),
            lru_order: BTreeMap::new(),
            next_seq: 1,
            watermark,
            metrics: CacheMetrics::default(),
        })
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub const fn watermark(&self) -> &MemoryWatermarkGuard {
        &self.watermark
    }

    #[must_use]
    pub const fn metrics(&self) -> CacheMetrics {
        self.metrics
    }

    #[must_use]
    pub fn contains(&self, key: StreamBlockKey) -> bool {
        self.entries.contains_key(&key)
    }

    pub fn lookup(&mut self, key: StreamBlockKey) -> CacheLookupOutcome {
        if !self.entries.contains_key(&key) {
            self.metrics.misses = self.metrics.misses.saturating_add(1);
            return CacheLookupOutcome::Miss { key };
        }

        let new_seq = self.alloc_seq();
        let (old_seq, frame_count, checksum_fnv1a) = match self.entries.get_mut(&key) {
            Some(existing) => {
                let prev = existing.last_access_seq;
                existing.last_access_seq = new_seq;
                (prev, existing.frame_count, existing.checksum_fnv1a)
            }
            None => {
                self.metrics.misses = self.metrics.misses.saturating_add(1);
                return CacheLookupOutcome::Miss { key };
            }
        };

        self.lru_order.remove(&old_seq);
        self.lru_order.insert(new_seq, key);
        self.metrics.hits = self.metrics.hits.saturating_add(1);

        CacheLookupOutcome::Hit {
            key,
            frame_count,
            checksum_fnv1a,
        }
    }

    pub fn insert(
        &mut self,
        key: StreamBlockKey,
        frame_count: u32,
        byte_size: usize,
        pinned: bool,
        checksum_fnv1a: u64,
    ) -> Result<CacheInsertOutcome, DiskStreamCacheError> {
        let hard_limit = self.watermark.policy().hard_watermark_bytes;
        if byte_size == 0 || byte_size > hard_limit {
            self.metrics.rejected_hard_limit = self.metrics.rejected_hard_limit.saturating_add(1);
            return Err(DiskStreamCacheError::BlockExceedsHardLimit {
                block_bytes: byte_size,
                hard_bytes: hard_limit,
            });
        }

        let replaced_existing = if let Some(prev) = self.entries.remove(&key) {
            self.lru_order.remove(&prev.last_access_seq);
            self.watermark.record_remove(prev.byte_size, prev.pinned);
            true
        } else {
            false
        };

        let mut evicted_blocks = 0usize;
        let mut reclaimed_bytes = 0usize;

        let needed_bytes = self.watermark.bytes_to_reclaim_for(byte_size);
        if needed_bytes > 0 {
            let summary = self.evict_lru_bytes(needed_bytes);
            evicted_blocks = evicted_blocks.saturating_add(summary.evicted_blocks);
            reclaimed_bytes = reclaimed_bytes.saturating_add(summary.reclaimed_bytes);
        }

        if !self.watermark.can_admit(byte_size) {
            self.metrics.rejected_hard_limit = self.metrics.rejected_hard_limit.saturating_add(1);
            self.sync_metrics();
            return Err(DiskStreamCacheError::HardWatermarkExhausted {
                resident_bytes: self.watermark.resident_bytes(),
                hard_bytes: hard_limit,
            });
        }

        let seq = self.alloc_seq();
        let entry = StreamBlockEntry {
            key,
            frame_count,
            byte_size,
            pinned,
            last_access_seq: seq,
            checksum_fnv1a,
        };
        self.entries.insert(key, entry);
        self.lru_order.insert(seq, key);
        self.watermark.record_insert(byte_size, pinned);
        self.metrics.inserts = self.metrics.inserts.saturating_add(1);

        let soft_excess = self.watermark.soft_reclaim_target_bytes();
        if soft_excess > 0 {
            let summary = self.evict_lru_bytes_excluding(soft_excess, Some(key));
            evicted_blocks = evicted_blocks.saturating_add(summary.evicted_blocks);
            reclaimed_bytes = reclaimed_bytes.saturating_add(summary.reclaimed_bytes);
        }

        self.sync_metrics();
        Ok(CacheInsertOutcome {
            replaced_existing,
            evicted_blocks,
            reclaimed_bytes,
            watermark_level: self.watermark.level(),
        })
    }

    pub fn set_pinned(&mut self, key: StreamBlockKey, pinned: bool) -> bool {
        let Some(entry) = self.entries.get_mut(&key) else {
            return false;
        };
        if entry.pinned != pinned {
            entry.pinned = pinned;
            self.watermark.record_pin_change(entry.byte_size, pinned);
            self.sync_metrics();
        }
        true
    }

    pub fn remove(&mut self, key: StreamBlockKey) -> Option<StreamBlockEntry> {
        let entry = self.entries.remove(&key)?;
        self.lru_order.remove(&entry.last_access_seq);
        self.watermark.record_remove(entry.byte_size, entry.pinned);
        self.sync_metrics();
        Some(entry)
    }

    pub fn evict_to_soft_target(&mut self) -> EvictionSummary {
        let target = self.watermark.soft_reclaim_target_bytes();
        if target == 0 {
            return EvictionSummary {
                evicted_blocks: 0,
                reclaimed_bytes: 0,
                remaining_bytes: self.watermark.resident_bytes(),
            };
        }
        let summary = self.evict_lru_bytes(target);
        self.sync_metrics();
        summary
    }

    pub fn evict_lru_bytes(&mut self, bytes_needed: usize) -> EvictionSummary {
        let summary = self.evict_lru_bytes_excluding(bytes_needed, None);
        self.sync_metrics();
        summary
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.lru_order.clear();
        if let Ok(fresh) = MemoryWatermarkGuard::new(self.watermark.policy()) {
            self.watermark = fresh;
        }
        self.sync_metrics();
    }

    fn evict_lru_bytes_excluding(
        &mut self,
        bytes_needed: usize,
        protected_key: Option<StreamBlockKey>,
    ) -> EvictionSummary {
        if bytes_needed == 0 {
            return EvictionSummary {
                evicted_blocks: 0,
                reclaimed_bytes: 0,
                remaining_bytes: self.watermark.resident_bytes(),
            };
        }

        let mut victims: Vec<(u64, StreamBlockKey)> = Vec::new();
        let mut planned_reclaim = 0usize;

        for (&seq, &key) in &self.lru_order {
            if planned_reclaim >= bytes_needed {
                break;
            }
            if protected_key == Some(key) {
                continue;
            }
            if let Some(entry) = self.entries.get(&key)
                && !entry.pinned
            {
                victims.push((seq, key));
                planned_reclaim = planned_reclaim.saturating_add(entry.byte_size);
            }
        }

        let mut evicted_blocks = 0usize;
        let mut reclaimed_bytes = 0usize;
        for (seq, key) in victims {
            self.lru_order.remove(&seq);
            if let Some(entry) = self.entries.remove(&key) {
                self.watermark.record_remove(entry.byte_size, entry.pinned);
                evicted_blocks = evicted_blocks.saturating_add(1);
                reclaimed_bytes = reclaimed_bytes.saturating_add(entry.byte_size);
            }
        }

        self.metrics.evictions = self.metrics.evictions.saturating_add(evicted_blocks as u64);

        EvictionSummary {
            evicted_blocks,
            reclaimed_bytes,
            remaining_bytes: self.watermark.resident_bytes(),
        }
    }

    fn alloc_seq(&mut self) -> u64 {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        seq
    }

    fn sync_metrics(&mut self) {
        self.metrics.resident_blocks = self.entries.len();
        self.metrics.pinned_blocks = self.entries.values().filter(|entry| entry.pinned).count();
        self.metrics.resident_bytes = self.watermark.resident_bytes();
        self.metrics.peak_resident_bytes = self.watermark.peak_resident_bytes();
    }
}
