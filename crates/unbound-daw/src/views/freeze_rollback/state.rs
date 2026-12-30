use unbound_daw_core::freeze_rollback::{
    BounceSnapshotId, LoudnessMatchedAbState, OrphanCacheAudit, ProjectFreezeRollbackState,
    extract_ordered_fx_slots,
};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_ui::theme::ThemeKind;

use crate::views::design_system::PeakHoldBallistics;

use super::copy::{
    COPY_STATUS_BATCH_FREEZE_QUEUED, COPY_STATUS_BATCH_UNFREEZE_QUEUED,
    COPY_STATUS_CACHE_CLEANUP_QUEUED, COPY_STATUS_DERIVE_QUEUED, COPY_STATUS_PARTIAL_QUEUED,
    COPY_STATUS_READY, COPY_STATUS_ROLLBACK_QUEUED, COPY_STATUS_UNFREEZE_QUEUED,
};
use super::types::{
    BatchTrackRowUi, FreezeRollbackAction, FreezeRollbackTab, FxSlotRowUi, RollbackSnapshotRowUi,
};

#[derive(Debug, Clone)]
pub struct FreezeRollbackViewState {
    pub active_tab: FreezeRollbackTab,
    pub theme: ThemeKind,
    pub selected_track_id: TrackId,
    pub selected_track_name: String,
    pub rollback_rows: Vec<RollbackSnapshotRowUi>,
    pub selected_snapshot_id: Option<BounceSnapshotId>,
    pub pending_rollback_confirm: Option<BounceSnapshotId>,
    pub confirmed_rollback_request: Option<BounceSnapshotId>,
    pub derive_track_request: Option<BounceSnapshotId>,
    pub fx_slots: Vec<FxSlotRowUi>,
    pub selected_freeze_slot: usize,
    pub active_freeze_up_to_slot: Option<usize>,
    pub partial_freeze_requested: bool,
    pub unfreeze_requested: bool,
    pub ab_state: LoudnessMatchedAbState,
    pub frozen_peak_hold: PeakHoldBallistics,
    pub live_peak_hold: PeakHoldBallistics,
    pub batch_rows: Vec<BatchTrackRowUi>,
    pub total_cache_bytes: u64,
    pub reclaimable_orphan_bytes: u64,
    pub orphan_file_count: usize,
    pub pending_cleanup_confirm: bool,
    pub batch_freeze_requested: bool,
    pub batch_unfreeze_requested: bool,
    pub orphan_cleanup_requested: bool,
    pub status_message: String,
}

impl Default for FreezeRollbackViewState {
    fn default() -> Self {
        let default_track = TrackId::new(1);
        let ab_state =
            LoudnessMatchedAbState::new(default_track, -14.2, -14.0, -1.2, -1.1, 1200, 1220);
        let mut frozen_peak_hold = PeakHoldBallistics::new();
        frozen_peak_hold.update(ab_state.frozen_true_peak_dbtp, 0.0);
        let mut live_peak_hold = PeakHoldBallistics::new();
        live_peak_hold.update(ab_state.live_true_peak_dbtp, 0.0);
        Self {
            active_tab: FreezeRollbackTab::RollbackStack,
            theme: ThemeKind::Dark,
            selected_track_id: default_track,
            selected_track_name: "主合成器轨".to_owned(),
            rollback_rows: Vec::new(),
            selected_snapshot_id: None,
            pending_rollback_confirm: None,
            confirmed_rollback_request: None,
            derive_track_request: None,
            fx_slots: Vec::new(),
            selected_freeze_slot: 0,
            active_freeze_up_to_slot: None,
            partial_freeze_requested: false,
            unfreeze_requested: false,
            ab_state,
            frozen_peak_hold,
            live_peak_hold,
            batch_rows: Vec::new(),
            total_cache_bytes: 0,
            reclaimable_orphan_bytes: 0,
            orphan_file_count: 0,
            pending_cleanup_confirm: false,
            batch_freeze_requested: false,
            batch_unfreeze_requested: false,
            orphan_cleanup_requested: false,
            status_message: COPY_STATUS_READY.to_owned(),
        }
    }
}

impl FreezeRollbackViewState {
    pub fn sync_from_core(
        &mut self,
        project: &Project,
        core_state: &ProjectFreezeRollbackState,
        track_id: TrackId,
        audit: Option<&OrphanCacheAudit>,
    ) {
        self.selected_track_id = track_id;
        if let Some(track) = project.tracks.get(&track_id) {
            self.selected_track_name = track.name.as_str().to_owned();
            let slots = extract_ordered_fx_slots(track);
            let active_cutoff = core_state
                .partial_freezes
                .get(&track_id)
                .map(|p| p.freeze_up_to_slot);
            self.active_freeze_up_to_slot = active_cutoff;
            self.fx_slots = slots
                .into_iter()
                .map(|slot| FxSlotRowUi {
                    is_frozen: active_cutoff.is_some_and(|cutoff| slot.slot_index <= cutoff),
                    slot_index: slot.slot_index,
                    node_id: slot.node_id,
                    display_name: slot.node_kind,
                    is_instrument: slot.is_instrument,
                    is_bypassed: slot.bypassed,
                })
                .collect();
            if !self.fx_slots.is_empty() {
                let max_idx = self.fx_slots.len() - 1;
                self.selected_freeze_slot = active_cutoff
                    .unwrap_or(self.selected_freeze_slot)
                    .min(max_idx);
            } else {
                self.selected_freeze_slot = 0;
            }
        }

        self.rollback_rows = core_state
            .rollback_stacks
            .get(&track_id)
            .map(|stack| {
                stack
                    .entries
                    .iter()
                    .rev()
                    .map(|snap| RollbackSnapshotRowUi {
                        snapshot_id: snap.id,
                        version_number: snap.version_number,
                        label: snap.label.clone(),
                        note: snap.note.clone(),
                        created_at_unix_secs: snap.created_at_unix_secs,
                        midi_clip_count: snap.source_clips.len(),
                        automation_lane_count: snap.source_automation_lanes.len(),
                        is_active: stack.active_snapshot_id == Some(snap.id),
                    })
                    .collect()
            })
            .unwrap_or_default();

        if self.selected_snapshot_id.is_none() {
            self.selected_snapshot_id = self.rollback_rows.first().map(|r| r.snapshot_id);
        }

        if let Some(ab) = core_state.ab_states.get(&track_id) {
            self.ab_state = ab.clone();
            self.frozen_peak_hold.update(ab.frozen_true_peak_dbtp, 16.0);
            self.live_peak_hold.update(ab.live_true_peak_dbtp, 16.0);
        }

        let mut rows = Vec::with_capacity(project.tracks.len());
        for (&tid, track) in &project.tracks {
            let partial_slot = core_state
                .partial_freezes
                .get(&tid)
                .map(|p| p.freeze_up_to_slot);
            let usage = audit.and_then(|a| a.track_usages.iter().find(|u| u.track_id == tid));
            let queue_item = core_state
                .batch_queue
                .items
                .iter()
                .rev()
                .find(|item| item.track_id == tid);
            rows.push(BatchTrackRowUi {
                track_id: tid,
                track_name: track.name.as_str().to_owned(),
                selected: tid == track_id,
                is_frozen: track.freeze_state.is_frozen(),
                partial_freeze_slot: partial_slot,
                active_cache_bytes: usage.map_or(0, |u| u.active_freeze_bytes),
                rollback_cache_bytes: usage.map_or(0, |u| u.rollback_stack_bytes),
                snapshot_count: core_state
                    .rollback_stacks
                    .get(&tid)
                    .map_or(0, |stack| stack.len()),
                last_operation: queue_item.map(|item| item.operation),
                queue_status: queue_item.map(|item| item.status.clone()),
            });
        }
        self.batch_rows = rows;

        if let Some(audit) = audit {
            self.total_cache_bytes = audit.total_cache_bytes;
            self.reclaimable_orphan_bytes = audit.reclaimable_orphan_bytes;
            self.orphan_file_count = audit.orphan_entries.len();
        }
    }

    pub fn selected_batch_track_ids(&self) -> Vec<TrackId> {
        self.batch_rows
            .iter()
            .filter(|row| row.selected)
            .map(|row| row.track_id)
            .collect()
    }
}

pub fn apply_freeze_rollback_action(
    state: &mut FreezeRollbackViewState,
    action: &FreezeRollbackAction,
) -> bool {
    match action {
        FreezeRollbackAction::SelectTab(tab) => {
            if state.active_tab == *tab {
                return false;
            }
            state.active_tab = *tab;
            true
        }
        FreezeRollbackAction::SelectSnapshot(snapshot_id) => {
            state.selected_snapshot_id = Some(*snapshot_id);
            true
        }
        FreezeRollbackAction::RequestRollback(snapshot_id) => {
            state.selected_snapshot_id = Some(*snapshot_id);
            state.pending_rollback_confirm = Some(*snapshot_id);
            true
        }
        FreezeRollbackAction::ConfirmRollback => {
            if let Some(snapshot_id) = state.pending_rollback_confirm.take() {
                state.confirmed_rollback_request = Some(snapshot_id);
                state.status_message = COPY_STATUS_ROLLBACK_QUEUED.to_owned();
                true
            } else {
                false
            }
        }
        FreezeRollbackAction::CancelRollbackConfirm => {
            state.pending_rollback_confirm.take().is_some()
        }
        FreezeRollbackAction::RequestDeriveComparisonTrack(snapshot_id) => {
            state.derive_track_request = Some(*snapshot_id);
            state.status_message = COPY_STATUS_DERIVE_QUEUED.to_owned();
            true
        }
        FreezeRollbackAction::SelectFreezeSlot(slot_index) => {
            if *slot_index < state.fx_slots.len() {
                state.selected_freeze_slot = *slot_index;
                true
            } else {
                false
            }
        }
        FreezeRollbackAction::ApplyPartialSlotFreeze => {
            if state.fx_slots.is_empty() {
                return false;
            }
            let cutoff = state.selected_freeze_slot.min(state.fx_slots.len() - 1);
            state.active_freeze_up_to_slot = Some(cutoff);
            for slot in &mut state.fx_slots {
                slot.is_frozen = slot.slot_index <= cutoff;
            }
            state.partial_freeze_requested = true;
            state.status_message = COPY_STATUS_PARTIAL_QUEUED.to_owned();
            true
        }
        FreezeRollbackAction::UnfreezeTrack => {
            state.active_freeze_up_to_slot = None;
            for slot in &mut state.fx_slots {
                slot.is_frozen = false;
            }
            state.unfreeze_requested = true;
            state.status_message = COPY_STATUS_UNFREEZE_QUEUED.to_owned();
            true
        }
        FreezeRollbackAction::ToggleAbSource => {
            state.ab_state.toggle_source();
            true
        }
        FreezeRollbackAction::ToggleLoudnessMatch => {
            let next = !state.ab_state.loudness_match_enabled;
            state.ab_state.set_loudness_match(next);
            true
        }
        FreezeRollbackAction::ToggleBatchTrackSelection(track_id) => {
            if let Some(row) = state
                .batch_rows
                .iter_mut()
                .find(|row| row.track_id == *track_id)
            {
                row.selected = !row.selected;
                true
            } else {
                false
            }
        }
        FreezeRollbackAction::ExecuteBatchFreeze => {
            state.batch_freeze_requested = true;
            state.status_message = COPY_STATUS_BATCH_FREEZE_QUEUED.to_owned();
            true
        }
        FreezeRollbackAction::ExecuteBatchUnfreeze => {
            state.batch_unfreeze_requested = true;
            state.status_message = COPY_STATUS_BATCH_UNFREEZE_QUEUED.to_owned();
            true
        }
        FreezeRollbackAction::RequestOrphanCacheCleanup => {
            state.pending_cleanup_confirm = true;
            true
        }
        FreezeRollbackAction::ConfirmOrphanCacheCleanup => {
            if state.pending_cleanup_confirm {
                state.pending_cleanup_confirm = false;
                state.orphan_cleanup_requested = true;
                state.status_message = COPY_STATUS_CACHE_CLEANUP_QUEUED.to_owned();
                true
            } else {
                false
            }
        }
        FreezeRollbackAction::CancelOrphanCacheCleanup => {
            let changed = state.pending_cleanup_confirm;
            state.pending_cleanup_confirm = false;
            changed
        }
        FreezeRollbackAction::TickPeakBallistics { delta_ms } => {
            let dt = *delta_ms as f32;
            state
                .frozen_peak_hold
                .update(state.ab_state.frozen_true_peak_dbtp, dt);
            state
                .live_peak_hold
                .update(state.ab_state.live_true_peak_dbtp, dt);
            true
        }
        FreezeRollbackAction::ResetPeakBallistics => {
            state.frozen_peak_hold.reset();
            state.live_peak_hold.reset();
            true
        }
    }
}
