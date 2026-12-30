use std::collections::BTreeMap;

use super::error::TweakRollbackError;
use super::model::{
    AuditionSlot, MAX_ROLLBACK_SNAPSHOTS, MixRollbackSnapshot, RollbackHistoryState,
};
use super::patch::{canonical_param_key, validate_draft};

pub fn commit_draft_atomic(
    state: &mut RollbackHistoryState,
    current_params: &BTreeMap<String, f32>,
    snapshot_id: String,
    label: String,
    created_epoch_ms: u64,
) -> Result<BTreeMap<String, f32>, TweakRollbackError> {
    if state.max_snapshots == 0 {
        return Err(TweakRollbackError::InvalidSnapshotCapacity { actual: 0 });
    }
    if snapshot_id.trim().is_empty() {
        return Err(TweakRollbackError::EmptySnapshotId);
    }
    let Some(draft) = state.active_draft.as_ref() else {
        return Err(TweakRollbackError::EmptyDraft);
    };
    validate_draft(draft)?;
    for (key, &val) in current_params {
        if !val.is_finite() {
            return Err(TweakRollbackError::NonFiniteValue { key: key.clone() });
        }
    }

    let mut next_params = current_params.clone();
    let mut applied_count = 0usize;
    for &idx in &draft.selected_indices {
        if let Some(entry) = draft.entries.get(idx) {
            let key = canonical_param_key(&entry.address);
            next_params.insert(key, entry.after_value);
            applied_count += 1;
        }
    }

    let snapshot = MixRollbackSnapshot {
        snapshot_id,
        sequence_no: state.next_sequence_no,
        label,
        restored_from_id: None,
        captured_params: current_params.clone(),
        applied_patch_entries: applied_count,
        created_epoch_ms,
    };

    state.next_sequence_no = state.next_sequence_no.saturating_add(1);
    state.loudness_match_enabled = draft.loudness_match_enabled;
    state.active_slot = AuditionSlot::TweakedB;
    state.snapshots.push(snapshot);

    let effective_cap = state.max_snapshots.min(MAX_ROLLBACK_SNAPSHOTS);
    if state.snapshots.len() > effective_cap {
        let excess = state.snapshots.len() - effective_cap;
        state.snapshots.drain(0..excess);
    }

    state.active_draft = None;
    Ok(next_params)
}

pub fn rollback_to_snapshot(
    state: &mut RollbackHistoryState,
    snapshot_id: &str,
) -> Result<BTreeMap<String, f32>, TweakRollbackError> {
    let Some(snapshot) = state
        .snapshots
        .iter()
        .find(|item| item.snapshot_id == snapshot_id)
    else {
        return Err(TweakRollbackError::SnapshotNotFound(
            snapshot_id.to_string(),
        ));
    };
    let restored = snapshot.captured_params.clone();
    state.active_slot = AuditionSlot::BaselineA;
    state.active_draft = None;
    Ok(restored)
}
