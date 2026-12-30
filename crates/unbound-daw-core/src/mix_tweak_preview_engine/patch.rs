use std::collections::{BTreeMap, BTreeSet};

use super::error::TweakRollbackError;
use super::model::{
    AuditionSlot, MAX_PATCH_ENTRIES, ParamAddress, ParamDiffRow, ParamPatchEntry, TweakPatchDraft,
};

pub fn canonical_param_key(addr: &ParamAddress) -> String {
    format!(
        "{}/{}/{}",
        addr.track_id, addr.processor_slot, addr.param_id
    )
}

pub fn toggle_draft_entry_with_deps(draft: &mut TweakPatchDraft, index: usize, selected: bool) {
    let Some(target) = draft.entries.get(index) else {
        return;
    };
    match target.dependency_group.as_deref() {
        Some(group) if !group.is_empty() => {
            let group_owned = group.to_string();
            for (idx, entry) in draft.entries.iter().enumerate() {
                if entry.dependency_group.as_deref() == Some(group_owned.as_str()) {
                    if selected {
                        draft.selected_indices.insert(idx);
                    } else {
                        draft.selected_indices.remove(&idx);
                    }
                }
            }
        }
        _ => {
            if selected {
                draft.selected_indices.insert(index);
            } else {
                draft.selected_indices.remove(&index);
            }
        }
    }
}

pub fn switch_audition_slot(draft: &mut TweakPatchDraft, slot: AuditionSlot) -> AuditionSlot {
    draft.active_slot = slot;
    draft.active_slot
}

pub fn validate_param_entry(entry: &ParamPatchEntry) -> Result<(), TweakRollbackError> {
    let key = canonical_param_key(&entry.address);
    if !entry.min_value.is_finite()
        || !entry.max_value.is_finite()
        || entry.min_value > entry.max_value
    {
        return Err(TweakRollbackError::InvalidRangeBounds {
            key,
            min: entry.min_value,
            max: entry.max_value,
        });
    }
    if !entry.before_value.is_finite() || !entry.after_value.is_finite() {
        return Err(TweakRollbackError::NonFiniteValue { key });
    }
    if entry.after_value < entry.min_value || entry.after_value > entry.max_value {
        return Err(TweakRollbackError::OutOfRange {
            key,
            value: entry.after_value,
            min: entry.min_value,
            max: entry.max_value,
        });
    }
    Ok(())
}

pub fn validate_draft(draft: &TweakPatchDraft) -> Result<(), TweakRollbackError> {
    if draft.entries.is_empty() {
        return Err(TweakRollbackError::EmptyDraft);
    }
    if draft.entries.len() > MAX_PATCH_ENTRIES {
        return Err(TweakRollbackError::PatchLimitExceeded {
            max: MAX_PATCH_ENTRIES,
            actual: draft.entries.len(),
        });
    }
    if !draft.loudness_trim_db.is_finite() {
        return Err(TweakRollbackError::NonFiniteValue {
            key: "响度补偿增益".to_string(),
        });
    }
    let mut valid_selected = 0usize;
    for &idx in &draft.selected_indices {
        if let Some(entry) = draft.entries.get(idx) {
            validate_param_entry(entry)?;
            valid_selected += 1;
        }
    }
    if valid_selected == 0 {
        return Err(TweakRollbackError::NoSelectedEntries);
    }
    Ok(())
}

pub fn preview_params_for_slot(
    baseline_params: &BTreeMap<String, f32>,
    draft: &TweakPatchDraft,
) -> Result<BTreeMap<String, f32>, TweakRollbackError> {
    if !draft.loudness_trim_db.is_finite() {
        return Err(TweakRollbackError::NonFiniteValue {
            key: "响度补偿增益".to_string(),
        });
    }
    for (key, &val) in baseline_params {
        if !val.is_finite() {
            return Err(TweakRollbackError::NonFiniteValue { key: key.clone() });
        }
    }
    let mut result = baseline_params.clone();
    if draft.active_slot == AuditionSlot::BaselineA {
        return Ok(result);
    }
    if draft.entries.len() > MAX_PATCH_ENTRIES {
        return Err(TweakRollbackError::PatchLimitExceeded {
            max: MAX_PATCH_ENTRIES,
            actual: draft.entries.len(),
        });
    }
    for &idx in &draft.selected_indices {
        if let Some(entry) = draft.entries.get(idx) {
            validate_param_entry(entry)?;
            let key = canonical_param_key(&entry.address);
            result.insert(key, entry.after_value);
        }
    }
    Ok(result)
}

pub fn compute_param_diff_rows(
    baseline_params: &BTreeMap<String, f32>,
    candidate_params: &BTreeMap<String, f32>,
    draft: Option<&TweakPatchDraft>,
) -> Vec<ParamDiffRow> {
    let mut source_map: BTreeMap<String, Option<String>> = BTreeMap::new();
    if let Some(d) = draft {
        for &idx in &d.selected_indices {
            if let Some(entry) = d.entries.get(idx) {
                let key = canonical_param_key(&entry.address);
                source_map.insert(key, entry.source_finding_id.clone());
            }
        }
    }
    let mut all_keys: BTreeSet<String> = BTreeSet::new();
    for key in baseline_params.keys() {
        all_keys.insert(key.clone());
    }
    for key in candidate_params.keys() {
        all_keys.insert(key.clone());
    }
    let mut rows = Vec::new();
    for key in all_keys {
        let before = baseline_params.get(&key).copied().unwrap_or(0.0);
        let after = candidate_params.get(&key).copied().unwrap_or(before);
        let delta = after - before;
        if delta.abs() > f32::EPSILON {
            let source_finding_id = source_map.get(&key).cloned().flatten();
            rows.push(ParamDiffRow {
                canonical_key: key,
                before_value: before,
                after_value: after,
                delta_value: delta,
                source_finding_id,
            });
        }
    }
    rows
}
