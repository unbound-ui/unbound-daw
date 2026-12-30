pub mod ab_compare;
pub mod cache_manager;
pub mod error;
pub mod partial_freeze;
pub mod stack;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::TrackId;
use crate::model::Project;

pub use ab_compare::{
    AbDifferenceSummary, AbListenSource, LoudnessMatchedAbState, MAX_AB_COMPENSATION_DB,
    PEAK_DIFF_WARNING_THRESHOLD_DB, TAIL_TRUNCATION_TOLERANCE_MS, TRUE_PEAK_CLIP_THRESHOLD_DBTP,
    compute_ab_difference_summary,
};
pub use cache_manager::{
    BatchFreezeOperation, BatchFreezeQueue, BatchFreezeQueueItem, BatchQueueItemStatus,
    FreezeCacheFileEntry, OrphanCacheAudit, OrphanCleanupReport, TrackCacheUsage,
    audit_freeze_cache, clean_orphan_cache_files, collect_referenced_audio_assets,
    enqueue_batch_freeze_tracks, execute_batch_freeze_queue,
};
pub use error::FreezeRollbackError;
pub use partial_freeze::{
    FxSlotDescriptor, PartialFreezeBlockReason, PartialFreezeState, TrackWriteTarget,
    WriteGuardDecision, apply_partial_slot_freeze, check_partial_freeze_write_guard,
    extract_ordered_fx_slots, unfreeze_partial_slot,
};
pub use stack::{
    BounceInPlaceSnapshotOutcome, BounceInPlaceSnapshotRequest, BounceRollbackSnapshot,
    BounceRollbackStack, BounceSnapshotId, RollbackOutcome, TrackStateFingerprint,
    capture_bounce_snapshot, compute_track_fingerprint, derive_comparison_track_from_snapshot,
    execute_bounce_in_place_with_snapshot, rollback_track_to_snapshot,
};

pub const FREEZE_ROLLBACK_EXTENSION_KEY: &str = "freeze_rollback_v1";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectFreezeRollbackState {
    pub next_snapshot_id: u64,
    #[serde(default)]
    pub rollback_stacks: BTreeMap<TrackId, BounceRollbackStack>,
    #[serde(default)]
    pub partial_freezes: BTreeMap<TrackId, PartialFreezeState>,
    #[serde(default)]
    pub ab_states: BTreeMap<TrackId, LoudnessMatchedAbState>,
    #[serde(default)]
    pub batch_queue: BatchFreezeQueue,
}

impl Default for ProjectFreezeRollbackState {
    fn default() -> Self {
        Self {
            next_snapshot_id: 1,
            rollback_stacks: BTreeMap::new(),
            partial_freezes: BTreeMap::new(),
            ab_states: BTreeMap::new(),
            batch_queue: BatchFreezeQueue::default(),
        }
    }
}

impl ProjectFreezeRollbackState {
    pub fn allocate_snapshot_id(&mut self) -> BounceSnapshotId {
        let id = self.next_snapshot_id.max(1);
        self.next_snapshot_id = id.saturating_add(1);
        BounceSnapshotId::new(id)
    }

    pub fn stack_for_track(&self, track_id: TrackId) -> Option<&BounceRollbackStack> {
        self.rollback_stacks.get(&track_id)
    }

    pub fn partial_freeze_for_track(&self, track_id: TrackId) -> Option<&PartialFreezeState> {
        self.partial_freezes.get(&track_id)
    }

    pub fn ab_state_for_track(&self, track_id: TrackId) -> Option<&LoudnessMatchedAbState> {
        self.ab_states.get(&track_id)
    }
}

pub fn load_project_freeze_rollback(
    project: &Project,
) -> Result<ProjectFreezeRollbackState, FreezeRollbackError> {
    let Some(raw) = project.extra_fields.get(FREEZE_ROLLBACK_EXTENSION_KEY) else {
        return Ok(ProjectFreezeRollbackState::default());
    };
    serde_json::from_value(raw.clone())
        .map_err(|err| FreezeRollbackError::Serialization(err.to_string()))
}

pub fn store_project_freeze_rollback(
    project: &mut Project,
    state: &ProjectFreezeRollbackState,
) -> Result<(), FreezeRollbackError> {
    let value = serde_json::to_value(state)
        .map_err(|err| FreezeRollbackError::Serialization(err.to_string()))?;
    project
        .extra_fields
        .insert(FREEZE_ROLLBACK_EXTENSION_KEY.to_owned(), value);
    Ok(())
}
