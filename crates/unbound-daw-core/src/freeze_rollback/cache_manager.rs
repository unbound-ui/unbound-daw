use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

use crate::freeze::{FreezeAssetMeta, TrackFreezeState};
use crate::id::{AudioAssetId, TrackId};
use crate::model::Project;

use super::ProjectFreezeRollbackState;
use super::error::FreezeRollbackError;
use super::partial_freeze::{apply_partial_slot_freeze, unfreeze_partial_slot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BatchFreezeOperation {
    FreezeFull,
    FreezeUpToSlot(usize),
    Unfreeze,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BatchQueueItemStatus {
    Pending,
    Completed,
    SkippedAlreadyInState,
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchFreezeQueueItem {
    pub track_id: TrackId,
    pub track_name: String,
    pub operation: BatchFreezeOperation,
    pub status: BatchQueueItemStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct BatchFreezeQueue {
    pub items: Vec<BatchFreezeQueueItem>,
    pub processed_count: usize,
}

impl BatchFreezeQueue {
    pub fn pending_count(&self) -> usize {
        self.items
            .iter()
            .filter(|item| item.status == BatchQueueItemStatus::Pending)
            .count()
    }

    pub fn completed_count(&self) -> usize {
        self.items
            .iter()
            .filter(|item| item.status == BatchQueueItemStatus::Completed)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreezeCacheFileEntry {
    pub relative_path: String,
    pub asset_id: Option<AudioAssetId>,
    pub byte_size: u64,
    pub owner_track_id: Option<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackCacheUsage {
    pub track_id: TrackId,
    pub track_name: String,
    pub active_freeze_bytes: u64,
    pub rollback_stack_bytes: u64,
    pub total_bytes: u64,
    pub snapshot_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanCacheAudit {
    pub referenced_asset_ids: BTreeSet<AudioAssetId>,
    pub referenced_paths: BTreeSet<String>,
    pub track_usages: Vec<TrackCacheUsage>,
    pub orphan_entries: Vec<FreezeCacheFileEntry>,
    pub total_cache_bytes: u64,
    pub reclaimable_orphan_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrphanCleanupReport {
    pub removed_paths: Vec<String>,
    pub kept_referenced_paths: Vec<String>,
    pub reclaimed_bytes: u64,
}

pub fn enqueue_batch_freeze_tracks(
    project: &Project,
    queue: &mut BatchFreezeQueue,
    track_ids: &[TrackId],
    operation: BatchFreezeOperation,
) {
    for &track_id in track_ids {
        let track_name = project.tracks.get(&track_id).map_or_else(
            || format!("轨道 {}", track_id.get()),
            |t| t.name.as_str().to_owned(),
        );
        queue.items.push(BatchFreezeQueueItem {
            track_id,
            track_name,
            operation,
            status: BatchQueueItemStatus::Pending,
        });
    }
}

pub fn execute_batch_freeze_queue<F>(
    project: &mut Project,
    state: &mut ProjectFreezeRollbackState,
    queue: &mut BatchFreezeQueue,
    mut render_freeze_asset: F,
) where
    F: FnMut(
        &Project,
        TrackId,
        BatchFreezeOperation,
    ) -> Result<FreezeAssetMeta, FreezeRollbackError>,
{
    for item in &mut queue.items {
        if item.status != BatchQueueItemStatus::Pending {
            continue;
        }
        queue.processed_count = queue.processed_count.saturating_add(1);
        match item.operation {
            BatchFreezeOperation::Unfreeze => {
                match unfreeze_partial_slot(project, state, item.track_id) {
                    Ok(true) => item.status = BatchQueueItemStatus::Completed,
                    Ok(false) => item.status = BatchQueueItemStatus::SkippedAlreadyInState,
                    Err(err) => item.status = BatchQueueItemStatus::Failed(err.to_string()),
                }
            }
            BatchFreezeOperation::FreezeFull => {
                let already_frozen = project
                    .tracks
                    .get(&item.track_id)
                    .is_some_and(|t| t.freeze_state.is_frozen());
                if already_frozen {
                    item.status = BatchQueueItemStatus::SkippedAlreadyInState;
                    continue;
                }
                match render_freeze_asset(project, item.track_id, item.operation) {
                    Ok(meta) => {
                        let valid = project
                            .audio_assets
                            .get(&meta.asset_id)
                            .ok_or(FreezeRollbackError::AudioAssetNotFound {
                                track_id: item.track_id,
                                asset_id: meta.asset_id,
                            })
                            .and_then(|asset| {
                                meta.validate_against_asset(asset).map_err(|err| {
                                    FreezeRollbackError::InvalidFreezeAsset {
                                        track_id: item.track_id,
                                        reason: err.to_string(),
                                    }
                                })
                            });
                        match valid {
                            Ok(()) => {
                                if let Some(track) = project.tracks.get_mut(&item.track_id) {
                                    track.freeze_state = TrackFreezeState::Frozen(meta);
                                    state.partial_freezes.remove(&item.track_id);
                                    item.status = BatchQueueItemStatus::Completed;
                                } else {
                                    item.status = BatchQueueItemStatus::Failed(
                                        FreezeRollbackError::TrackNotFound(item.track_id)
                                            .to_string(),
                                    );
                                }
                            }
                            Err(err) => {
                                item.status = BatchQueueItemStatus::Failed(err.to_string());
                            }
                        }
                    }
                    Err(err) => {
                        item.status = BatchQueueItemStatus::Failed(err.to_string());
                    }
                }
            }
            BatchFreezeOperation::FreezeUpToSlot(slot_index) => {
                let already_same = state
                    .partial_freezes
                    .get(&item.track_id)
                    .is_some_and(|p| p.freeze_up_to_slot == slot_index);
                if already_same {
                    item.status = BatchQueueItemStatus::SkippedAlreadyInState;
                    continue;
                }
                match render_freeze_asset(project, item.track_id, item.operation) {
                    Ok(meta) => {
                        match apply_partial_slot_freeze(
                            project,
                            state,
                            item.track_id,
                            slot_index,
                            meta,
                        ) {
                            Ok(_) => item.status = BatchQueueItemStatus::Completed,
                            Err(err) => {
                                item.status = BatchQueueItemStatus::Failed(err.to_string());
                            }
                        }
                    }
                    Err(err) => {
                        item.status = BatchQueueItemStatus::Failed(err.to_string());
                    }
                }
            }
        }
    }
}

pub fn collect_referenced_audio_assets(
    project: &Project,
    state: &ProjectFreezeRollbackState,
) -> (BTreeSet<AudioAssetId>, BTreeSet<String>) {
    let mut asset_ids = BTreeSet::new();

    for track in project.tracks.values() {
        if let Some(meta) = track.freeze_state.meta() {
            asset_ids.insert(meta.asset_id);
        }
        for clip in track.audio_clips.values() {
            asset_ids.insert(clip.asset_id);
        }
    }

    for partial in state.partial_freezes.values() {
        asset_ids.insert(partial.frozen_asset.asset_id);
    }

    for stack in state.rollback_stacks.values() {
        for snapshot in &stack.entries {
            asset_ids.extend(snapshot.referenced_asset_ids());
        }
    }

    let mut paths = BTreeSet::new();
    for asset_id in &asset_ids {
        if let Some(asset) = project.audio_assets.get(asset_id) {
            paths.insert(normalize_rel_path(&asset.relative_path));
        }
    }

    (asset_ids, paths)
}

fn normalize_rel_path(path: &str) -> String {
    path.trim()
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_owned()
}

fn is_safe_relative_path(rel_path: &str) -> bool {
    let normalized = normalize_rel_path(rel_path);
    if normalized.is_empty() || normalized.starts_with('/') {
        return false;
    }
    Path::new(&normalized)
        .components()
        .all(|component| matches!(component, Component::Normal(_)))
}

pub fn audit_freeze_cache(
    project: &Project,
    state: &ProjectFreezeRollbackState,
    cache_entries: &[FreezeCacheFileEntry],
) -> OrphanCacheAudit {
    let (referenced_asset_ids, referenced_paths) = collect_referenced_audio_assets(project, state);

    let mut active_freeze_assets_by_track: BTreeMap<TrackId, BTreeSet<AudioAssetId>> =
        BTreeMap::new();
    for (&track_id, track) in &project.tracks {
        if let Some(meta) = track.freeze_state.meta() {
            active_freeze_assets_by_track
                .entry(track_id)
                .or_default()
                .insert(meta.asset_id);
        }
    }
    for (&track_id, partial) in &state.partial_freezes {
        active_freeze_assets_by_track
            .entry(track_id)
            .or_default()
            .insert(partial.frozen_asset.asset_id);
    }

    let mut stack_assets_by_track: BTreeMap<TrackId, BTreeSet<AudioAssetId>> = BTreeMap::new();
    for (&track_id, stack) in &state.rollback_stacks {
        let set = stack_assets_by_track.entry(track_id).or_default();
        for snap in &stack.entries {
            set.extend(snap.referenced_asset_ids());
        }
    }

    let mut usage_map: BTreeMap<TrackId, (u64, u64)> = project
        .tracks
        .keys()
        .map(|&tid| (tid, (0_u64, 0_u64)))
        .collect();

    let mut orphan_entries = Vec::new();
    let mut total_cache_bytes = 0_u64;
    let mut reclaimable_orphan_bytes = 0_u64;

    for entry in cache_entries {
        total_cache_bytes = total_cache_bytes.saturating_add(entry.byte_size);
        let norm_path = normalize_rel_path(&entry.relative_path);
        let is_referenced = entry
            .asset_id
            .is_some_and(|id| referenced_asset_ids.contains(&id))
            || referenced_paths.contains(&norm_path);

        if !is_referenced {
            reclaimable_orphan_bytes = reclaimable_orphan_bytes.saturating_add(entry.byte_size);
            orphan_entries.push(entry.clone());
            continue;
        }

        if let Some(asset_id) = entry.asset_id {
            for (&track_id, assets) in &active_freeze_assets_by_track {
                if assets.contains(&asset_id)
                    && let Some(slot) = usage_map.get_mut(&track_id)
                {
                    slot.0 = slot.0.saturating_add(entry.byte_size);
                }
            }
            for (&track_id, assets) in &stack_assets_by_track {
                if assets.contains(&asset_id)
                    && let Some(slot) = usage_map.get_mut(&track_id)
                {
                    slot.1 = slot.1.saturating_add(entry.byte_size);
                }
            }
        } else if let Some(track_id) = entry.owner_track_id
            && let Some(slot) = usage_map.get_mut(&track_id)
        {
            slot.0 = slot.0.saturating_add(entry.byte_size);
        }
    }

    let mut track_usages = Vec::with_capacity(usage_map.len());
    for (track_id, (active_freeze_bytes, rollback_stack_bytes)) in usage_map {
        let track_name = project.tracks.get(&track_id).map_or_else(
            || format!("轨道 {}", track_id.get()),
            |t| t.name.as_str().to_owned(),
        );
        let snapshot_count = state
            .rollback_stacks
            .get(&track_id)
            .map_or(0, |stack| stack.len());
        track_usages.push(TrackCacheUsage {
            track_id,
            track_name,
            active_freeze_bytes,
            rollback_stack_bytes,
            total_bytes: active_freeze_bytes.saturating_add(rollback_stack_bytes),
            snapshot_count,
        });
    }

    OrphanCacheAudit {
        referenced_asset_ids,
        referenced_paths,
        track_usages,
        orphan_entries,
        total_cache_bytes,
        reclaimable_orphan_bytes,
    }
}

pub fn clean_orphan_cache_files(
    cache_root: &Path,
    project: &Project,
    state: &ProjectFreezeRollbackState,
    cache_entries: &[FreezeCacheFileEntry],
) -> Result<OrphanCleanupReport, FreezeRollbackError> {
    let audit = audit_freeze_cache(project, state, cache_entries);
    let orphan_paths: BTreeSet<String> = audit
        .orphan_entries
        .iter()
        .map(|entry| normalize_rel_path(&entry.relative_path))
        .collect();

    let mut removed_paths = Vec::new();
    let mut kept_referenced_paths = Vec::new();
    let mut reclaimed_bytes = 0_u64;

    for entry in cache_entries {
        let norm_path = normalize_rel_path(&entry.relative_path);
        if !orphan_paths.contains(&norm_path) {
            kept_referenced_paths.push(entry.relative_path.clone());
            continue;
        }
        if !is_safe_relative_path(&entry.relative_path) {
            return Err(FreezeRollbackError::UnsafeCachePath(
                entry.relative_path.clone(),
            ));
        }
        let full_path = cache_root.join(&norm_path);
        if full_path.exists() {
            fs::remove_file(&full_path)
                .map_err(|err| FreezeRollbackError::CacheIo(err.to_string()))?;
        }
        removed_paths.push(entry.relative_path.clone());
        reclaimed_bytes = reclaimed_bytes.saturating_add(entry.byte_size);
    }

    Ok(OrphanCleanupReport {
        removed_paths,
        kept_referenced_paths,
        reclaimed_bytes,
    })
}
