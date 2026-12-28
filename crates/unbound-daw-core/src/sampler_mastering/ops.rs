use std::collections::BTreeSet;

use crate::model::Project;

use super::presets::build_mastering_preset;
use super::types::{
    MACRO_SLOT_COUNT, MAX_MACRO_VALUE, MIN_MACRO_VALUE, ProjectSamplerMasteringState,
    SAMPLER_MASTERING_EXTENSION_KEY, SamplerMasteringCommand, SamplerMasteringDiffAction,
    SamplerMasteringDiffChange, SamplerMasteringDiffSummary, SamplerMasteringEntityKind,
    SamplerMasteringError, SamplerMasteringUndoRecord,
};
use super::validate::{
    validate_finite_in_range, validate_macro_bank, validate_macro_slot, validate_mastering_chain,
    validate_project_sampler_mastering, validate_sampler_matrix, validate_sampler_zone,
};

pub fn load_project_sampler_mastering(
    project: &Project,
) -> Result<ProjectSamplerMasteringState, SamplerMasteringError> {
    let Some(raw) = project.extra_fields.get(SAMPLER_MASTERING_EXTENSION_KEY) else {
        return Ok(ProjectSamplerMasteringState::default());
    };
    let state: ProjectSamplerMasteringState =
        serde_json::from_value(raw.clone()).map_err(|err| {
            SamplerMasteringError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?;
    validate_project_sampler_mastering(project, &state)?;
    Ok(state)
}

pub fn store_project_sampler_mastering(
    project: &mut Project,
    state: &ProjectSamplerMasteringState,
) -> Result<(), SamplerMasteringError> {
    validate_project_sampler_mastering(project, state)?;
    if state.is_empty() {
        project.extra_fields.remove(SAMPLER_MASTERING_EXTENSION_KEY);
    } else {
        let value = serde_json::to_value(state).map_err(|err| {
            SamplerMasteringError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?;
        project
            .extra_fields
            .insert(SAMPLER_MASTERING_EXTENSION_KEY.to_string(), value);
    }
    Ok(())
}

pub fn compute_sampler_mastering_diff(
    before: &ProjectSamplerMasteringState,
    after: &ProjectSamplerMasteringState,
) -> SamplerMasteringDiffSummary {
    let mut summary = SamplerMasteringDiffSummary::default();

    let mut all_tracks = BTreeSet::new();
    for &track_id in before.sampler_matrices.keys() {
        all_tracks.insert(track_id);
    }
    for &track_id in after.sampler_matrices.keys() {
        all_tracks.insert(track_id);
    }

    for track_id in all_tracks {
        match (
            before.sampler_matrices.get(&track_id),
            after.sampler_matrices.get(&track_id),
        ) {
            (None, Some(new_matrix)) => {
                summary.sampler_matrices_added.push(track_id);
                summary.changes.push(SamplerMasteringDiffChange {
                    entity_kind: SamplerMasteringEntityKind::SamplerMatrix,
                    entity_id: format!("track:{}", track_id.get()),
                    action: SamplerMasteringDiffAction::Added,
                    detail: format!(
                        "matrix '{}' with {} zones",
                        new_matrix.name.as_str(),
                        new_matrix.zones.len()
                    ),
                });
            }
            (Some(old_matrix), None) => {
                summary.sampler_matrices_removed.push(track_id);
                summary.changes.push(SamplerMasteringDiffChange {
                    entity_kind: SamplerMasteringEntityKind::SamplerMatrix,
                    entity_id: format!("track:{}", track_id.get()),
                    action: SamplerMasteringDiffAction::Removed,
                    detail: format!(
                        "matrix '{}' removed ({} zones)",
                        old_matrix.name.as_str(),
                        old_matrix.zones.len()
                    ),
                });
            }
            (Some(old_matrix), Some(new_matrix)) if old_matrix != new_matrix => {
                summary.sampler_matrices_modified.push(track_id);
                summary.changes.push(SamplerMasteringDiffChange {
                    entity_kind: SamplerMasteringEntityKind::SamplerMatrix,
                    entity_id: format!("track:{}", track_id.get()),
                    action: SamplerMasteringDiffAction::Modified,
                    detail: format!(
                        "zones {} -> {}",
                        old_matrix.zones.len(),
                        new_matrix.zones.len()
                    ),
                });
            }
            _ => {}
        }
    }

    if before.mastering_chain != after.mastering_chain {
        summary.mastering_chain_changed = true;
        let (action, detail) = match (&before.mastering_chain, &after.mastering_chain) {
            (None, Some(chain)) => (
                SamplerMasteringDiffAction::Added,
                format!(
                    "preset {:?}, ceiling {:.2} dBTP, {} EQ bands",
                    chain.preset,
                    chain.limiter.true_peak_ceiling_dbtp,
                    chain.dynamic_eq_bands.len()
                ),
            ),
            (Some(_), None) => (
                SamplerMasteringDiffAction::Removed,
                "mastering chain cleared".to_string(),
            ),
            (Some(old_chain), Some(new_chain)) => (
                SamplerMasteringDiffAction::Modified,
                format!(
                    "preset {:?} -> {:?}, ceiling {:.2} -> {:.2} dBTP",
                    old_chain.preset,
                    new_chain.preset,
                    old_chain.limiter.true_peak_ceiling_dbtp,
                    new_chain.limiter.true_peak_ceiling_dbtp
                ),
            ),
            (None, None) => (SamplerMasteringDiffAction::Modified, String::new()),
        };
        summary.changes.push(SamplerMasteringDiffChange {
            entity_kind: SamplerMasteringEntityKind::MasteringChain,
            entity_id: "master".to_string(),
            action,
            detail,
        });
    }

    match (&before.macro_bank, &after.macro_bank) {
        (None, Some(new_bank)) => {
            for slot in &new_bank.slots {
                summary.macro_slots_changed.push(slot.index);
            }
            summary.changes.push(SamplerMasteringDiffChange {
                entity_kind: SamplerMasteringEntityKind::MacroBank,
                entity_id: "macro_bank".to_string(),
                action: SamplerMasteringDiffAction::Added,
                detail: format!("initialized {} macro slots", new_bank.slots.len()),
            });
        }
        (Some(_), None) => {
            for idx in 0..MACRO_SLOT_COUNT {
                if let Ok(slot_idx) = u8::try_from(idx) {
                    summary.macro_slots_changed.push(slot_idx);
                }
            }
            summary.changes.push(SamplerMasteringDiffChange {
                entity_kind: SamplerMasteringEntityKind::MacroBank,
                entity_id: "macro_bank".to_string(),
                action: SamplerMasteringDiffAction::Removed,
                detail: "macro bank cleared".to_string(),
            });
        }
        (Some(old_bank), Some(new_bank)) => {
            for idx in 0..MACRO_SLOT_COUNT {
                if old_bank.slots[idx] != new_bank.slots[idx] {
                    let slot_idx = new_bank.slots[idx].index;
                    summary.macro_slots_changed.push(slot_idx);
                    summary.changes.push(SamplerMasteringDiffChange {
                        entity_kind: SamplerMasteringEntityKind::MacroSlot,
                        entity_id: format!("macro:{slot_idx}"),
                        action: SamplerMasteringDiffAction::Modified,
                        detail: format!(
                            "value {:.3} -> {:.3}, bindings {} -> {}",
                            old_bank.slots[idx].value,
                            new_bank.slots[idx].value,
                            old_bank.slots[idx].bindings.len(),
                            new_bank.slots[idx].bindings.len()
                        ),
                    });
                }
            }
        }
        (None, None) => {}
    }

    summary
}

pub fn apply_sampler_mastering_command(
    project: &mut Project,
    command: &SamplerMasteringCommand,
) -> Result<SamplerMasteringUndoRecord, SamplerMasteringError> {
    let before_state = load_project_sampler_mastering(project)?;
    let mut after_state = before_state.clone();

    match command {
        SamplerMasteringCommand::UpsertSamplerMatrix { matrix } => {
            validate_sampler_matrix(matrix, Some(project))?;
            after_state
                .sampler_matrices
                .insert(matrix.track_id, matrix.clone());
        }
        SamplerMasteringCommand::RemoveSamplerMatrix { track_id } => {
            if after_state.sampler_matrices.remove(track_id).is_none() {
                return Err(SamplerMasteringError::SamplerMatrixNotFound(*track_id));
            }
        }
        SamplerMasteringCommand::UpsertSamplerZone { track_id, zone } => {
            let asset = project
                .audio_assets
                .get(&zone.asset_id)
                .ok_or(SamplerMasteringError::AudioAssetNotFound(zone.asset_id))?;
            validate_sampler_zone(zone, Some(asset.frame_count))?;
            let matrix = after_state
                .sampler_matrices
                .get_mut(track_id)
                .ok_or(SamplerMasteringError::SamplerMatrixNotFound(*track_id))?;
            if let Some(existing) = matrix
                .zones
                .iter_mut()
                .find(|item| item.zone_id == zone.zone_id)
            {
                *existing = zone.clone();
            } else {
                matrix.zones.push(zone.clone());
                matrix.zones.sort_by_key(|item| item.zone_id);
            }
        }
        SamplerMasteringCommand::RemoveSamplerZone { track_id, zone_id } => {
            let matrix = after_state
                .sampler_matrices
                .get_mut(track_id)
                .ok_or(SamplerMasteringError::SamplerMatrixNotFound(*track_id))?;
            let pos = matrix
                .zones
                .iter()
                .position(|item| item.zone_id == *zone_id)
                .ok_or(SamplerMasteringError::SamplerZoneNotFound {
                    track_id: *track_id,
                    zone_id: *zone_id,
                })?;
            matrix.zones.remove(pos);
        }
        SamplerMasteringCommand::SetMasteringChain { chain } => {
            validate_mastering_chain(chain, Some(project))?;
            after_state.mastering_chain = Some(chain.clone());
        }
        SamplerMasteringCommand::ApplyMasteringPreset { preset, sidechain } => {
            let chain = build_mastering_preset(*preset, *sidechain)?;
            validate_mastering_chain(&chain, Some(project))?;
            after_state.mastering_chain = Some(chain);
        }
        SamplerMasteringCommand::ClearMasteringChain => {
            after_state.mastering_chain = None;
        }
        SamplerMasteringCommand::SetMacroBank { bank } => {
            validate_macro_bank(bank)?;
            after_state.macro_bank = Some((**bank).clone());
        }
        SamplerMasteringCommand::UpdateMacroSlot { slot } => {
            let idx = usize::from(slot.index);
            if idx >= MACRO_SLOT_COUNT {
                return Err(SamplerMasteringError::InvalidMacroSlotIndex { index: slot.index });
            }
            validate_macro_slot(slot.index, slot)?;
            let bank = after_state
                .macro_bank
                .as_mut()
                .ok_or(SamplerMasteringError::MacroBankNotInitialized)?;
            bank.slots[idx] = slot.clone();
        }
        SamplerMasteringCommand::SetMacroValue { slot_index, value } => {
            let idx = usize::from(*slot_index);
            if idx >= MACRO_SLOT_COUNT {
                return Err(SamplerMasteringError::InvalidMacroSlotIndex { index: *slot_index });
            }
            validate_finite_in_range("macro_slot.value", *value, MIN_MACRO_VALUE, MAX_MACRO_VALUE)?;
            let bank = after_state
                .macro_bank
                .as_mut()
                .ok_or(SamplerMasteringError::MacroBankNotInitialized)?;
            bank.slots[idx].value = *value;
        }
        SamplerMasteringCommand::ClearMacroBank => {
            after_state.macro_bank = None;
        }
    }

    validate_project_sampler_mastering(project, &after_state)?;
    let encoded = if after_state.is_empty() {
        None
    } else {
        Some(serde_json::to_value(&after_state).map_err(|err| {
            SamplerMasteringError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?)
    };

    let previous_revision = project.revision;
    let next_revision = previous_revision
        .next()
        .map_err(|_| SamplerMasteringError::RevisionOverflow)?;

    match encoded {
        Some(value) => {
            project
                .extra_fields
                .insert(SAMPLER_MASTERING_EXTENSION_KEY.to_string(), value);
        }
        None => {
            project.extra_fields.remove(SAMPLER_MASTERING_EXTENSION_KEY);
        }
    }
    project.revision = next_revision;

    let diff = compute_sampler_mastering_diff(&before_state, &after_state);

    Ok(SamplerMasteringUndoRecord {
        command: command.clone(),
        previous_revision,
        next_revision,
        before_state,
        after_state,
        diff,
    })
}

pub fn undo_sampler_mastering_record(
    project: &mut Project,
    record: &SamplerMasteringUndoRecord,
) -> Result<(), SamplerMasteringError> {
    validate_project_sampler_mastering(project, &record.before_state)?;
    store_project_sampler_mastering(project, &record.before_state)?;
    project.revision = record.previous_revision;
    Ok(())
}

pub fn redo_sampler_mastering_record(
    project: &mut Project,
    record: &SamplerMasteringUndoRecord,
) -> Result<(), SamplerMasteringError> {
    validate_project_sampler_mastering(project, &record.after_state)?;
    store_project_sampler_mastering(project, &record.after_state)?;
    project.revision = record.next_revision;
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct SamplerMasteringHistory {
    undo_stack: Vec<SamplerMasteringUndoRecord>,
    redo_stack: Vec<SamplerMasteringUndoRecord>,
}

impl SamplerMasteringHistory {
    pub const fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn apply(
        &mut self,
        project: &mut Project,
        command: &SamplerMasteringCommand,
    ) -> Result<SamplerMasteringUndoRecord, SamplerMasteringError> {
        let record = apply_sampler_mastering_command(project, command)?;
        self.undo_stack.push(record.clone());
        self.redo_stack.clear();
        Ok(record)
    }

    pub fn undo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<SamplerMasteringUndoRecord>, SamplerMasteringError> {
        let Some(record) = self.undo_stack.last().cloned() else {
            return Ok(None);
        };
        undo_sampler_mastering_record(project, &record)?;
        self.undo_stack.pop();
        self.redo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn redo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<SamplerMasteringUndoRecord>, SamplerMasteringError> {
        let Some(record) = self.redo_stack.last().cloned() else {
            return Ok(None);
        };
        redo_sampler_mastering_record(project, &record)?;
        self.redo_stack.pop();
        self.undo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
}
