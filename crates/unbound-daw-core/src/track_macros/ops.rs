use std::collections::BTreeSet;

use crate::model::Project;

use super::adapter::convert_legacy_macro_bank;
use super::types::{
    MAX_BINDINGS_PER_MACRO, MAX_MIDI_CC, MacroCommand, MacroDiffAction, MacroDiffChange,
    MacroDiffSummary, MacroUndoRecord, ProjectTrackMacrosState, TRACK_MACRO_SLOT_COUNT,
    TRACK_MACROS_EXTENSION_KEY, TrackMacroError,
};
use super::validate::{
    validate_norm_value, validate_project_track_macros, validate_track_macro_bank,
    validate_track_macro_binding, validate_track_macro_slot,
};

pub fn load_project_track_macros(
    project: &Project,
) -> Result<ProjectTrackMacrosState, TrackMacroError> {
    let Some(raw) = project.extra_fields.get(TRACK_MACROS_EXTENSION_KEY) else {
        return Ok(ProjectTrackMacrosState::default());
    };
    let state: ProjectTrackMacrosState = serde_json::from_value(raw.clone()).map_err(|err| {
        TrackMacroError::InvalidExtensionPayload {
            reason: err.to_string(),
        }
    })?;
    validate_project_track_macros(project, &state)?;
    Ok(state)
}

pub fn store_project_track_macros(
    project: &mut Project,
    state: &ProjectTrackMacrosState,
) -> Result<(), TrackMacroError> {
    validate_project_track_macros(project, state)?;
    if state.is_empty() {
        project.extra_fields.remove(TRACK_MACROS_EXTENSION_KEY);
    } else {
        let value = serde_json::to_value(state).map_err(|err| {
            TrackMacroError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?;
        project
            .extra_fields
            .insert(TRACK_MACROS_EXTENSION_KEY.to_string(), value);
    }
    Ok(())
}

pub fn compute_track_macros_diff(
    before: &ProjectTrackMacrosState,
    after: &ProjectTrackMacrosState,
) -> MacroDiffSummary {
    let mut summary = MacroDiffSummary::default();
    let mut all_tracks = BTreeSet::new();
    for &track_id in before.banks.keys() {
        all_tracks.insert(track_id);
    }
    for &track_id in after.banks.keys() {
        all_tracks.insert(track_id);
    }

    for track_id in all_tracks {
        match (before.banks.get(&track_id), after.banks.get(&track_id)) {
            (None, Some(new_bank)) => {
                summary.tracks_added.push(track_id);
                let total_bindings: usize = new_bank.slots.iter().map(|s| s.bindings.len()).sum();
                summary.changes.push(MacroDiffChange {
                    track_id,
                    slot_index: None,
                    action: MacroDiffAction::Added,
                    detail: format!("initialized 8 macro slots ({total_bindings} bindings)"),
                });
            }
            (Some(_), None) => {
                summary.tracks_removed.push(track_id);
                summary.changes.push(MacroDiffChange {
                    track_id,
                    slot_index: None,
                    action: MacroDiffAction::Removed,
                    detail: "track macro bank removed".to_string(),
                });
            }
            (Some(old_bank), Some(new_bank)) if old_bank != new_bank => {
                summary.tracks_modified.push(track_id);
                for idx in 0..TRACK_MACRO_SLOT_COUNT {
                    if old_bank.slots[idx] != new_bank.slots[idx] {
                        let old_slot = &old_bank.slots[idx];
                        let new_slot = &new_bank.slots[idx];
                        summary.changes.push(MacroDiffChange {
                            track_id,
                            slot_index: Some(new_slot.index),
                            action: MacroDiffAction::Modified,
                            detail: format!(
                                "value {:.3} -> {:.3}, bindings {} -> {}",
                                old_slot.value_norm,
                                new_slot.value_norm,
                                old_slot.bindings.len(),
                                new_slot.bindings.len()
                            ),
                        });
                    }
                }
            }
            _ => {}
        }
    }

    summary
}

pub fn apply_macro_command(
    project: &mut Project,
    command: &MacroCommand,
) -> Result<MacroUndoRecord, TrackMacroError> {
    let before_state = load_project_track_macros(project)?;
    let mut after_state = before_state.clone();

    match command {
        MacroCommand::UpsertTrackBank { bank } => {
            validate_track_macro_bank(bank, Some(project))?;
            after_state.banks.insert(bank.track_id, (**bank).clone());
        }
        MacroCommand::RemoveTrackBank { track_id } => {
            if after_state.banks.remove(track_id).is_none() {
                return Err(TrackMacroError::TrackBankNotFound(*track_id));
            }
        }
        MacroCommand::ImportLegacyBank {
            track_id,
            default_node_id,
            legacy_bank,
        } => {
            let track = project
                .tracks
                .get(track_id)
                .ok_or(TrackMacroError::TrackNotFound(*track_id))?;
            if !track.patch.nodes.contains_key(default_node_id) {
                return Err(TrackMacroError::PatchNodeNotFound {
                    track_id: *track_id,
                    node_id: *default_node_id,
                });
            }
            let converted = convert_legacy_macro_bank(
                *track_id,
                *default_node_id,
                legacy_bank,
                Some(&track.patch),
            )?;
            validate_track_macro_bank(&converted, Some(project))?;
            after_state.banks.insert(*track_id, converted);
        }
        MacroCommand::SetSlotValue {
            track_id,
            slot_index,
            value_norm,
        } => {
            let idx = usize::from(*slot_index);
            if idx >= TRACK_MACRO_SLOT_COUNT {
                return Err(TrackMacroError::InvalidSlotIndex { index: *slot_index });
            }
            validate_norm_value("slot.value_norm", *value_norm)?;
            let bank = after_state
                .banks
                .get_mut(track_id)
                .ok_or(TrackMacroError::TrackBankNotFound(*track_id))?;
            bank.slots[idx].value_norm = *value_norm;
        }
        MacroCommand::ResetSlotValue {
            track_id,
            slot_index,
        } => {
            let idx = usize::from(*slot_index);
            if idx >= TRACK_MACRO_SLOT_COUNT {
                return Err(TrackMacroError::InvalidSlotIndex { index: *slot_index });
            }
            let bank = after_state
                .banks
                .get_mut(track_id)
                .ok_or(TrackMacroError::TrackBankNotFound(*track_id))?;
            bank.slots[idx].value_norm = bank.slots[idx].default_norm;
        }
        MacroCommand::ResetTrackValues { track_id } => {
            let bank = after_state
                .banks
                .get_mut(track_id)
                .ok_or(TrackMacroError::TrackBankNotFound(*track_id))?;
            for slot in &mut bank.slots {
                slot.value_norm = slot.default_norm;
            }
        }
        MacroCommand::RenameSlot {
            track_id,
            slot_index,
            label,
        } => {
            let idx = usize::from(*slot_index);
            if idx >= TRACK_MACRO_SLOT_COUNT {
                return Err(TrackMacroError::InvalidSlotIndex { index: *slot_index });
            }
            let bank = after_state
                .banks
                .get_mut(track_id)
                .ok_or(TrackMacroError::TrackBankNotFound(*track_id))?;
            bank.slots[idx].label = label.clone();
        }
        MacroCommand::SetSlotMidiCc {
            track_id,
            slot_index,
            midi_cc,
        } => {
            let idx = usize::from(*slot_index);
            if idx >= TRACK_MACRO_SLOT_COUNT {
                return Err(TrackMacroError::InvalidSlotIndex { index: *slot_index });
            }
            if let Some(cc) = midi_cc
                && *cc > MAX_MIDI_CC
            {
                return Err(TrackMacroError::InvalidMidiCc { cc: *cc });
            }
            let bank = after_state
                .banks
                .get_mut(track_id)
                .ok_or(TrackMacroError::TrackBankNotFound(*track_id))?;
            bank.slots[idx].midi_cc = *midi_cc;
        }
        MacroCommand::SetSlotBipolarDisplay {
            track_id,
            slot_index,
            bipolar_display,
        } => {
            let idx = usize::from(*slot_index);
            if idx >= TRACK_MACRO_SLOT_COUNT {
                return Err(TrackMacroError::InvalidSlotIndex { index: *slot_index });
            }
            let bank = after_state
                .banks
                .get_mut(track_id)
                .ok_or(TrackMacroError::TrackBankNotFound(*track_id))?;
            bank.slots[idx].bipolar_display = *bipolar_display;
        }
        MacroCommand::UpsertBinding {
            track_id,
            slot_index,
            binding,
        } => {
            let idx = usize::from(*slot_index);
            if idx >= TRACK_MACRO_SLOT_COUNT {
                return Err(TrackMacroError::InvalidSlotIndex { index: *slot_index });
            }
            let track = project
                .tracks
                .get(track_id)
                .ok_or(TrackMacroError::TrackNotFound(*track_id))?;
            validate_track_macro_binding(binding, Some(track))?;
            let bank = after_state
                .banks
                .get_mut(track_id)
                .ok_or(TrackMacroError::TrackBankNotFound(*track_id))?;
            let slot = &mut bank.slots[idx];
            if let Some(existing) = slot
                .bindings
                .iter_mut()
                .find(|item| item.node_id == binding.node_id && item.param_key == binding.param_key)
            {
                *existing = binding.clone();
            } else {
                if slot.bindings.len() >= MAX_BINDINGS_PER_MACRO {
                    return Err(TrackMacroError::TooManyBindings {
                        slot_index: *slot_index,
                        count: slot.bindings.len() + 1,
                        max: MAX_BINDINGS_PER_MACRO,
                    });
                }
                slot.bindings.push(binding.clone());
            }
        }
        MacroCommand::RemoveBinding {
            track_id,
            slot_index,
            node_id,
            param_key,
        } => {
            let idx = usize::from(*slot_index);
            if idx >= TRACK_MACRO_SLOT_COUNT {
                return Err(TrackMacroError::InvalidSlotIndex { index: *slot_index });
            }
            let bank = after_state
                .banks
                .get_mut(track_id)
                .ok_or(TrackMacroError::TrackBankNotFound(*track_id))?;
            let slot = &mut bank.slots[idx];
            let pos = slot
                .bindings
                .iter()
                .position(|item| item.node_id == *node_id && item.param_key == *param_key)
                .ok_or_else(|| TrackMacroError::BindingNotFound {
                    track_id: *track_id,
                    slot_index: *slot_index,
                    node_id: *node_id,
                    param_key: param_key.as_str().to_string(),
                })?;
            slot.bindings.remove(pos);
        }
        MacroCommand::SetBindingEnabled {
            track_id,
            slot_index,
            node_id,
            param_key,
            enabled,
        } => {
            let idx = usize::from(*slot_index);
            if idx >= TRACK_MACRO_SLOT_COUNT {
                return Err(TrackMacroError::InvalidSlotIndex { index: *slot_index });
            }
            let bank = after_state
                .banks
                .get_mut(track_id)
                .ok_or(TrackMacroError::TrackBankNotFound(*track_id))?;
            let slot = &mut bank.slots[idx];
            let binding = slot
                .bindings
                .iter_mut()
                .find(|item| item.node_id == *node_id && item.param_key == *param_key)
                .ok_or_else(|| TrackMacroError::BindingNotFound {
                    track_id: *track_id,
                    slot_index: *slot_index,
                    node_id: *node_id,
                    param_key: param_key.as_str().to_string(),
                })?;
            binding.enabled = *enabled;
        }
        MacroCommand::UpdateSlot { track_id, slot } => {
            let idx = usize::from(slot.index);
            if idx >= TRACK_MACRO_SLOT_COUNT {
                return Err(TrackMacroError::InvalidSlotIndex { index: slot.index });
            }
            let track = project
                .tracks
                .get(track_id)
                .ok_or(TrackMacroError::TrackNotFound(*track_id))?;
            validate_track_macro_slot(slot.index, slot, Some(track))?;
            let bank = after_state
                .banks
                .get_mut(track_id)
                .ok_or(TrackMacroError::TrackBankNotFound(*track_id))?;
            bank.slots[idx] = (**slot).clone();
        }
    }

    validate_project_track_macros(project, &after_state)?;
    let encoded = if after_state.is_empty() {
        None
    } else {
        Some(serde_json::to_value(&after_state).map_err(|err| {
            TrackMacroError::InvalidExtensionPayload {
                reason: err.to_string(),
            }
        })?)
    };

    let previous_revision = project.revision;
    let next_revision = previous_revision
        .next()
        .map_err(|_| TrackMacroError::RevisionOverflow)?;

    match encoded {
        Some(value) => {
            project
                .extra_fields
                .insert(TRACK_MACROS_EXTENSION_KEY.to_string(), value);
        }
        None => {
            project.extra_fields.remove(TRACK_MACROS_EXTENSION_KEY);
        }
    }
    project.revision = next_revision;

    let diff = compute_track_macros_diff(&before_state, &after_state);

    Ok(MacroUndoRecord {
        command: command.clone(),
        previous_revision,
        next_revision,
        before_state,
        after_state,
        diff,
    })
}

pub fn undo_macro_record(
    project: &mut Project,
    record: &MacroUndoRecord,
) -> Result<(), TrackMacroError> {
    validate_project_track_macros(project, &record.before_state)?;
    store_project_track_macros(project, &record.before_state)?;
    project.revision = record.previous_revision;
    Ok(())
}

pub fn redo_macro_record(
    project: &mut Project,
    record: &MacroUndoRecord,
) -> Result<(), TrackMacroError> {
    validate_project_track_macros(project, &record.after_state)?;
    store_project_track_macros(project, &record.after_state)?;
    project.revision = record.next_revision;
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct MacroHistory {
    undo_stack: Vec<MacroUndoRecord>,
    redo_stack: Vec<MacroUndoRecord>,
}

impl MacroHistory {
    pub const fn new() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn apply(
        &mut self,
        project: &mut Project,
        command: &MacroCommand,
    ) -> Result<MacroUndoRecord, TrackMacroError> {
        let record = apply_macro_command(project, command)?;
        self.undo_stack.push(record.clone());
        self.redo_stack.clear();
        Ok(record)
    }

    pub fn undo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<MacroUndoRecord>, TrackMacroError> {
        let Some(record) = self.undo_stack.last().cloned() else {
            return Ok(None);
        };
        undo_macro_record(project, &record)?;
        self.undo_stack.pop();
        self.redo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn redo(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<MacroUndoRecord>, TrackMacroError> {
        let Some(record) = self.redo_stack.last().cloned() else {
            return Ok(None);
        };
        redo_macro_record(project, &record)?;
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

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}
