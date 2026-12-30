use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::{AudioAssetId, TrackId};

use super::RecordingPipelineError;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TakePoolEntry {
    pub asset_id: AudioAssetId,
    pub track_id: TrackId,
    pub recorded_timestamp_ms: u64,
    pub channels: u16,
    pub sample_rate_hz: u32,
    pub frame_count: u64,
    pub peak_dbfs: f64,
    pub clipped: bool,
    pub byte_size: u64,
    pub ref_count: u32,
    pub trashed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OrphanAuditReport {
    pub active_count: usize,
    pub trashed_count: usize,
    pub unreferenced_active_assets: Vec<AudioAssetId>,
    pub reclaimable_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TakePoolRegistry {
    entries: BTreeMap<AudioAssetId, TakePoolEntry>,
}

impl TakePoolRegistry {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn register_take(&mut self, entry: TakePoolEntry) -> Result<(), RecordingPipelineError> {
        if self.entries.contains_key(&entry.asset_id) {
            return Err(RecordingPipelineError::DuplicatePoolAsset {
                asset_id: entry.asset_id.get(),
            });
        }
        self.entries.insert(entry.asset_id, entry);
        Ok(())
    }

    #[must_use]
    pub fn get(&self, asset_id: AudioAssetId) -> Option<&TakePoolEntry> {
        self.entries.get(&asset_id)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn increment_ref(&mut self, asset_id: AudioAssetId) -> Result<u32, RecordingPipelineError> {
        let entry =
            self.entries
                .get_mut(&asset_id)
                .ok_or(RecordingPipelineError::PoolAssetNotFound {
                    asset_id: asset_id.get(),
                })?;
        entry.ref_count = entry.ref_count.saturating_add(1);
        entry.trashed = false;
        Ok(entry.ref_count)
    }

    pub fn decrement_ref(&mut self, asset_id: AudioAssetId) -> Result<u32, RecordingPipelineError> {
        let entry =
            self.entries
                .get_mut(&asset_id)
                .ok_or(RecordingPipelineError::PoolAssetNotFound {
                    asset_id: asset_id.get(),
                })?;
        if entry.ref_count == 0 {
            return Err(RecordingPipelineError::PoolRefUnderflow {
                asset_id: asset_id.get(),
            });
        }
        entry.ref_count -= 1;
        Ok(entry.ref_count)
    }

    pub fn soft_delete_asset(
        &mut self,
        asset_id: AudioAssetId,
    ) -> Result<(), RecordingPipelineError> {
        let entry =
            self.entries
                .get_mut(&asset_id)
                .ok_or(RecordingPipelineError::PoolAssetNotFound {
                    asset_id: asset_id.get(),
                })?;
        if entry.ref_count > 0 {
            return Err(RecordingPipelineError::PoolAssetStillReferenced {
                asset_id: asset_id.get(),
                ref_count: entry.ref_count,
            });
        }
        entry.trashed = true;
        Ok(())
    }

    pub fn soft_delete_unused(&mut self) -> Vec<AudioAssetId> {
        let mut moved = Vec::new();
        for (id, entry) in &mut self.entries {
            if entry.ref_count == 0 && !entry.trashed {
                entry.trashed = true;
                moved.push(*id);
            }
        }
        moved
    }

    pub fn restore_from_trash(
        &mut self,
        asset_id: AudioAssetId,
    ) -> Result<(), RecordingPipelineError> {
        let entry =
            self.entries
                .get_mut(&asset_id)
                .ok_or(RecordingPipelineError::PoolAssetNotFound {
                    asset_id: asset_id.get(),
                })?;
        if !entry.trashed {
            return Err(RecordingPipelineError::PoolAssetNotTrashed {
                asset_id: asset_id.get(),
            });
        }
        entry.trashed = false;
        Ok(())
    }

    pub fn purge_trash(&mut self) -> Vec<TakePoolEntry> {
        let trashed_ids: Vec<AudioAssetId> = self
            .entries
            .iter()
            .filter_map(|(&id, entry)| {
                if entry.trashed && entry.ref_count == 0 {
                    Some(id)
                } else {
                    None
                }
            })
            .collect();
        let mut purged = Vec::with_capacity(trashed_ids.len());
        for id in trashed_ids {
            if let Some(removed) = self.entries.remove(&id) {
                purged.push(removed);
            }
        }
        purged
    }

    #[must_use]
    pub fn audit_orphan_assets(&self) -> OrphanAuditReport {
        let mut report = OrphanAuditReport::default();
        for (&id, entry) in &self.entries {
            if entry.trashed {
                report.trashed_count += 1;
                report.reclaimable_bytes = report.reclaimable_bytes.saturating_add(entry.byte_size);
            } else {
                report.active_count += 1;
                if entry.ref_count == 0 {
                    report.unreferenced_active_assets.push(id);
                    report.reclaimable_bytes =
                        report.reclaimable_bytes.saturating_add(entry.byte_size);
                }
            }
        }
        report
    }

    #[must_use]
    pub fn total_active_bytes(&self) -> u64 {
        self.entries
            .values()
            .filter(|e| !e.trashed)
            .fold(0_u64, |acc, e| acc.saturating_add(e.byte_size))
    }

    #[must_use]
    pub fn total_trashed_bytes(&self) -> u64 {
        self.entries
            .values()
            .filter(|e| e.trashed)
            .fold(0_u64, |acc, e| acc.saturating_add(e.byte_size))
    }
}
