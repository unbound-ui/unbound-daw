use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::audio_clip::WaveformPeaks;
use crate::id::AudioAssetId;

use super::budget::MemoryBudgetError;
use super::estimator::estimate_waveform_peaks_bytes;

#[derive(Debug, Clone, PartialEq)]
pub struct PeakCacheEntry {
    pub asset_id: AudioAssetId,
    pub peaks: Arc<WaveformPeaks>,
    pub bytes: u64,
    pub last_access_tick: u64,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PeakLookupOutcome {
    Hit(Arc<WaveformPeaks>),
    NeedsRegeneration {
        asset_id: AudioAssetId,
        previously_evicted: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeakInsertReport {
    pub asset_id: AudioAssetId,
    pub entry_bytes: u64,
    pub evicted_assets: Vec<AudioAssetId>,
    pub freed_bytes: u64,
    pub current_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct WaveformPeakLruCache {
    max_bytes: u64,
    current_bytes: u64,
    pinned_bytes: u64,
    access_tick: u64,
    entries: BTreeMap<AudioAssetId, PeakCacheEntry>,
    unpinned_lru: BTreeSet<(u64, AudioAssetId)>,
    regeneration_required: BTreeSet<AudioAssetId>,
    eviction_count: u64,
    hit_count: u64,
    miss_count: u64,
}

impl WaveformPeakLruCache {
    pub fn new(max_bytes: u64) -> Result<Self, MemoryBudgetError> {
        if max_bytes == 0 {
            return Err(MemoryBudgetError::ZeroBudgetCap {
                field: "peak_cache_max_bytes",
            });
        }
        Ok(Self {
            max_bytes,
            current_bytes: 0,
            pinned_bytes: 0,
            access_tick: 0,
            entries: BTreeMap::new(),
            unpinned_lru: BTreeSet::new(),
            regeneration_required: BTreeSet::new(),
            eviction_count: 0,
            hit_count: 0,
            miss_count: 0,
        })
    }

    pub const fn max_bytes(&self) -> u64 {
        self.max_bytes
    }

    pub const fn current_bytes(&self) -> u64 {
        self.current_bytes
    }

    pub const fn pinned_bytes(&self) -> u64 {
        self.pinned_bytes
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn pinned_count(&self) -> usize {
        self.entries.values().filter(|entry| entry.pinned).count()
    }

    pub const fn eviction_count(&self) -> u64 {
        self.eviction_count
    }

    pub const fn hit_count(&self) -> u64 {
        self.hit_count
    }

    pub const fn miss_count(&self) -> u64 {
        self.miss_count
    }

    pub fn contains(&self, asset_id: AudioAssetId) -> bool {
        self.entries.contains_key(&asset_id)
    }

    pub fn is_pinned(&self, asset_id: AudioAssetId) -> bool {
        self.entries
            .get(&asset_id)
            .is_some_and(|entry| entry.pinned)
    }

    pub fn needs_regeneration(&self, asset_id: AudioAssetId) -> bool {
        self.regeneration_required.contains(&asset_id)
    }

    pub fn regeneration_queue(&self) -> &BTreeSet<AudioAssetId> {
        &self.regeneration_required
    }

    pub fn snapshot_map(&self) -> BTreeMap<AudioAssetId, WaveformPeaks> {
        self.entries
            .iter()
            .map(|(asset_id, entry)| (*asset_id, (*entry.peaks).clone()))
            .collect()
    }

    pub fn insert(
        &mut self,
        asset_id: AudioAssetId,
        peaks: WaveformPeaks,
        pinned: bool,
    ) -> Result<PeakInsertReport, MemoryBudgetError> {
        let entry_bytes = estimate_waveform_peaks_bytes(&peaks);
        if entry_bytes > self.max_bytes {
            return Err(MemoryBudgetError::EntryExceedsBudget {
                entry_bytes,
                max_bytes: self.max_bytes,
            });
        }

        let existing_bytes = self.entries.get(&asset_id).map_or(0, |entry| entry.bytes);
        let existing_pinned_bytes = self
            .entries
            .get(&asset_id)
            .filter(|entry| entry.pinned)
            .map_or(0, |entry| entry.bytes);
        let remaining_pinned = self.pinned_bytes.saturating_sub(existing_pinned_bytes);
        let projected_pinned = if pinned {
            remaining_pinned.saturating_add(entry_bytes)
        } else {
            remaining_pinned
        };
        if remaining_pinned.saturating_add(entry_bytes) > self.max_bytes
            || projected_pinned > self.max_bytes
        {
            return Err(MemoryBudgetError::EvictionBlockedByPins {
                required_bytes: entry_bytes,
                pinned_bytes: remaining_pinned,
                max_bytes: self.max_bytes,
            });
        }

        let tick = self.next_tick()?;

        if let Some(old_entry) = self.entries.remove(&asset_id) {
            self.current_bytes = self.current_bytes.saturating_sub(old_entry.bytes);
            if old_entry.pinned {
                self.pinned_bytes = self.pinned_bytes.saturating_sub(old_entry.bytes);
            } else {
                self.unpinned_lru
                    .remove(&(old_entry.last_access_tick, asset_id));
            }
        }

        let mut evicted_assets = Vec::new();
        let mut freed_bytes = 0_u64;
        while self.current_bytes.saturating_add(entry_bytes) > self.max_bytes {
            let Some((_, victim_id)) = self.unpinned_lru.pop_first() else {
                return Err(MemoryBudgetError::EvictionBlockedByPins {
                    required_bytes: entry_bytes,
                    pinned_bytes: self.pinned_bytes,
                    max_bytes: self.max_bytes,
                });
            };
            if let Some(victim) = self.entries.remove(&victim_id) {
                self.current_bytes = self.current_bytes.saturating_sub(victim.bytes);
                freed_bytes = freed_bytes.saturating_add(victim.bytes);
                self.eviction_count = self.eviction_count.saturating_add(1);
                self.regeneration_required.insert(victim_id);
                evicted_assets.push(victim_id);
            }
        }

        let entry = PeakCacheEntry {
            asset_id,
            peaks: Arc::new(peaks),
            bytes: entry_bytes,
            last_access_tick: tick,
            pinned,
        };
        self.entries.insert(asset_id, entry);
        self.current_bytes = self.current_bytes.saturating_add(entry_bytes);
        if pinned {
            self.pinned_bytes = self.pinned_bytes.saturating_add(entry_bytes);
        } else {
            self.unpinned_lru.insert((tick, asset_id));
        }
        self.regeneration_required.remove(&asset_id);

        let _ = existing_bytes;
        Ok(PeakInsertReport {
            asset_id,
            entry_bytes,
            evicted_assets,
            freed_bytes,
            current_bytes: self.current_bytes,
        })
    }

    pub fn lookup(
        &mut self,
        asset_id: AudioAssetId,
    ) -> Result<PeakLookupOutcome, MemoryBudgetError> {
        if !self.entries.contains_key(&asset_id) {
            self.miss_count = self.miss_count.saturating_add(1);
            let previously_evicted = self.regeneration_required.contains(&asset_id);
            self.regeneration_required.insert(asset_id);
            return Ok(PeakLookupOutcome::NeedsRegeneration {
                asset_id,
                previously_evicted,
            });
        }

        let tick = self.next_tick()?;
        let Some(entry) = self.entries.get_mut(&asset_id) else {
            return Err(MemoryBudgetError::MissingAudioAsset(asset_id));
        };
        if !entry.pinned {
            self.unpinned_lru
                .remove(&(entry.last_access_tick, asset_id));
            self.unpinned_lru.insert((tick, asset_id));
        }
        entry.last_access_tick = tick;
        self.hit_count = self.hit_count.saturating_add(1);
        Ok(PeakLookupOutcome::Hit(Arc::clone(&entry.peaks)))
    }

    pub fn pin(&mut self, asset_id: AudioAssetId) -> bool {
        let Some(entry) = self.entries.get_mut(&asset_id) else {
            return false;
        };
        if !entry.pinned {
            entry.pinned = true;
            self.pinned_bytes = self.pinned_bytes.saturating_add(entry.bytes);
            self.unpinned_lru
                .remove(&(entry.last_access_tick, asset_id));
        }
        true
    }

    pub fn unpin(&mut self, asset_id: AudioAssetId) -> bool {
        let Some(entry) = self.entries.get_mut(&asset_id) else {
            return false;
        };
        if entry.pinned {
            entry.pinned = false;
            self.pinned_bytes = self.pinned_bytes.saturating_sub(entry.bytes);
            self.unpinned_lru.insert((entry.last_access_tick, asset_id));
        }
        true
    }

    pub fn set_viewport_pins(&mut self, visible_assets: &BTreeSet<AudioAssetId>) {
        let ids: Vec<AudioAssetId> = self.entries.keys().copied().collect();
        for asset_id in ids {
            if visible_assets.contains(&asset_id) {
                self.pin(asset_id);
            } else {
                self.unpin(asset_id);
            }
        }
    }

    pub fn remove(&mut self, asset_id: AudioAssetId) -> Option<Arc<WaveformPeaks>> {
        let entry = self.entries.remove(&asset_id)?;
        self.current_bytes = self.current_bytes.saturating_sub(entry.bytes);
        if entry.pinned {
            self.pinned_bytes = self.pinned_bytes.saturating_sub(entry.bytes);
        } else {
            self.unpinned_lru
                .remove(&(entry.last_access_tick, asset_id));
        }
        Some(entry.peaks)
    }

    pub fn clear_unpinned(&mut self) -> u64 {
        let mut freed = 0_u64;
        while let Some((_, asset_id)) = self.unpinned_lru.pop_first() {
            if let Some(entry) = self.entries.remove(&asset_id) {
                self.current_bytes = self.current_bytes.saturating_sub(entry.bytes);
                freed = freed.saturating_add(entry.bytes);
                self.eviction_count = self.eviction_count.saturating_add(1);
                self.regeneration_required.insert(asset_id);
            }
        }
        freed
    }

    pub fn set_max_bytes(&mut self, max_bytes: u64) -> Result<u64, MemoryBudgetError> {
        if max_bytes == 0 {
            return Err(MemoryBudgetError::ZeroBudgetCap {
                field: "peak_cache_max_bytes",
            });
        }
        if self.pinned_bytes > max_bytes {
            return Err(MemoryBudgetError::EvictionBlockedByPins {
                required_bytes: self.pinned_bytes,
                pinned_bytes: self.pinned_bytes,
                max_bytes,
            });
        }
        self.max_bytes = max_bytes;
        let mut freed = 0_u64;
        while self.current_bytes > self.max_bytes {
            let Some((_, victim_id)) = self.unpinned_lru.pop_first() else {
                break;
            };
            if let Some(victim) = self.entries.remove(&victim_id) {
                self.current_bytes = self.current_bytes.saturating_sub(victim.bytes);
                freed = freed.saturating_add(victim.bytes);
                self.eviction_count = self.eviction_count.saturating_add(1);
                self.regeneration_required.insert(victim_id);
            }
        }
        Ok(freed)
    }

    fn next_tick(&mut self) -> Result<u64, MemoryBudgetError> {
        let next = self
            .access_tick
            .checked_add(1)
            .ok_or(MemoryBudgetError::TickOverflow)?;
        self.access_tick = next;
        Ok(next)
    }
}
