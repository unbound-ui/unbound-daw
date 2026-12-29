use crate::id::TrackId;
use crate::midi_fx::types::{
    MAX_MIDI_FX_SLOTS, MIDI_FX_RACK_EXTENSION_KEY, MidiFxCommand, MidiFxError, MidiFxUndoRecord,
    ProjectMidiFxState, TrackMidiFxRack,
};
use crate::midi_fx::validate::{
    ensure_track_not_frozen, validate_midi_fx_params, validate_project_midi_fx,
    validate_track_midi_fx_rack,
};
use crate::model::Project;

pub fn load_project_midi_fx(project: &Project) -> Result<ProjectMidiFxState, MidiFxError> {
    let Some(raw) = project.extra_fields.get(MIDI_FX_RACK_EXTENSION_KEY) else {
        return Ok(ProjectMidiFxState::default());
    };
    let state: ProjectMidiFxState = serde_json::from_value(raw.clone()).map_err(|err| {
        MidiFxError::InvalidExtensionPayload {
            message: err.to_string(),
        }
    })?;
    validate_project_midi_fx(project, &state)?;
    Ok(state)
}

pub fn store_project_midi_fx(
    project: &mut Project,
    state: &ProjectMidiFxState,
) -> Result<(), MidiFxError> {
    validate_project_midi_fx(project, state)?;
    let mut normalized = ProjectMidiFxState::default();
    for (&track_id, rack) in &state.tracks {
        if !rack.is_empty() {
            normalized.tracks.insert(track_id, rack.clone());
        }
    }
    if normalized.is_empty() {
        project.extra_fields.remove(MIDI_FX_RACK_EXTENSION_KEY);
    } else {
        let encoded = serde_json::to_value(&normalized).map_err(|err| {
            MidiFxError::InvalidExtensionPayload {
                message: err.to_string(),
            }
        })?;
        project
            .extra_fields
            .insert(MIDI_FX_RACK_EXTENSION_KEY.to_string(), encoded);
    }
    Ok(())
}

pub fn track_midi_fx_rack(
    project: &Project,
    track_id: TrackId,
) -> Result<TrackMidiFxRack, MidiFxError> {
    if !project.tracks.contains_key(&track_id) {
        return Err(MidiFxError::TrackNotFound { track_id });
    }
    let state = load_project_midi_fx(project)?;
    Ok(state.tracks.get(&track_id).cloned().unwrap_or_default())
}

pub fn apply_midi_fx_command(
    project: &mut Project,
    command: &MidiFxCommand,
) -> Result<MidiFxUndoRecord, MidiFxError> {
    let track_id = command.track_id();
    ensure_track_not_frozen(project, track_id)?;
    let mut state = load_project_midi_fx(project)?;
    let before_rack = state.tracks.get(&track_id).cloned();
    let before_revision = project.revision;
    let mut rack = before_rack.clone().unwrap_or_default();

    match command {
        MidiFxCommand::AddSlot { slot, index, .. } => {
            if rack.slots.len() >= MAX_MIDI_FX_SLOTS {
                return Err(MidiFxError::RackCapacityExceeded {
                    track_id,
                    count: rack.slots.len() + 1,
                    max: MAX_MIDI_FX_SLOTS,
                });
            }
            if rack.slots.iter().any(|existing| existing.id == slot.id) {
                return Err(MidiFxError::DuplicateSlotId {
                    track_id,
                    slot_id: slot.id,
                });
            }
            validate_midi_fx_params(&slot.params)?;
            let insert_at = index.unwrap_or(rack.slots.len());
            if insert_at > rack.slots.len() {
                return Err(MidiFxError::IndexOutOfBounds {
                    index: insert_at,
                    len: rack.slots.len(),
                });
            }
            rack.slots.insert(insert_at, slot.clone());
        }
        MidiFxCommand::RemoveSlot { slot_id, .. } => {
            let pos = rack.slots.iter().position(|s| s.id == *slot_id).ok_or(
                MidiFxError::SlotNotFound {
                    track_id,
                    slot_id: *slot_id,
                },
            )?;
            rack.slots.remove(pos);
        }
        MidiFxCommand::ReorderSlot {
            slot_id, new_index, ..
        } => {
            let pos = rack.slots.iter().position(|s| s.id == *slot_id).ok_or(
                MidiFxError::SlotNotFound {
                    track_id,
                    slot_id: *slot_id,
                },
            )?;
            if *new_index >= rack.slots.len() {
                return Err(MidiFxError::IndexOutOfBounds {
                    index: *new_index,
                    len: rack.slots.len(),
                });
            }
            let slot = rack.slots.remove(pos);
            rack.slots.insert(*new_index, slot);
        }
        MidiFxCommand::SetSlotBypass {
            slot_id, bypass, ..
        } => {
            let slot = rack.slots.iter_mut().find(|s| s.id == *slot_id).ok_or(
                MidiFxError::SlotNotFound {
                    track_id,
                    slot_id: *slot_id,
                },
            )?;
            slot.bypass = *bypass;
        }
        MidiFxCommand::SetRackBypass { bypass, .. } => {
            rack.bypass = *bypass;
        }
        MidiFxCommand::UpdateParams {
            slot_id, params, ..
        } => {
            validate_midi_fx_params(params)?;
            let slot = rack.slots.iter_mut().find(|s| s.id == *slot_id).ok_or(
                MidiFxError::SlotNotFound {
                    track_id,
                    slot_id: *slot_id,
                },
            )?;
            slot.params = params.clone();
        }
        MidiFxCommand::ClearTrackRack { .. } => {
            rack = TrackMidiFxRack::default();
        }
    }

    validate_track_midi_fx_rack(track_id, &rack)?;
    let after_rack = if rack.is_empty() {
        state.tracks.remove(&track_id);
        None
    } else {
        state.tracks.insert(track_id, rack.clone());
        Some(rack)
    };
    let after_revision = before_revision
        .next()
        .map_err(|_| MidiFxError::RevisionOverflow)?;
    store_project_midi_fx(project, &state)?;
    project.revision = after_revision;

    Ok(MidiFxUndoRecord {
        track_id,
        before_rack,
        after_rack,
        before_revision,
        after_revision,
    })
}

pub fn undo_midi_fx_record(
    project: &mut Project,
    record: &MidiFxUndoRecord,
) -> Result<(), MidiFxError> {
    ensure_track_not_frozen(project, record.track_id)?;
    let mut state = load_project_midi_fx(project)?;
    match &record.before_rack {
        Some(rack) => {
            validate_track_midi_fx_rack(record.track_id, rack)?;
            state.tracks.insert(record.track_id, rack.clone());
        }
        None => {
            state.tracks.remove(&record.track_id);
        }
    }
    store_project_midi_fx(project, &state)?;
    project.revision = record.before_revision;
    Ok(())
}

pub fn redo_midi_fx_record(
    project: &mut Project,
    record: &MidiFxUndoRecord,
) -> Result<(), MidiFxError> {
    ensure_track_not_frozen(project, record.track_id)?;
    let mut state = load_project_midi_fx(project)?;
    match &record.after_rack {
        Some(rack) => {
            validate_track_midi_fx_rack(record.track_id, rack)?;
            state.tracks.insert(record.track_id, rack.clone());
        }
        None => {
            state.tracks.remove(&record.track_id);
        }
    }
    store_project_midi_fx(project, &state)?;
    project.revision = record.after_revision;
    Ok(())
}

#[derive(Debug, Clone, Default)]
pub struct MidiFxHistory {
    undo_stack: Vec<MidiFxUndoRecord>,
    redo_stack: Vec<MidiFxUndoRecord>,
}

impl MidiFxHistory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn apply(
        &mut self,
        project: &mut Project,
        command: &MidiFxCommand,
    ) -> Result<MidiFxUndoRecord, MidiFxError> {
        let record = apply_midi_fx_command(project, command)?;
        self.undo_stack.push(record.clone());
        self.redo_stack.clear();
        Ok(record)
    }

    pub fn undo(&mut self, project: &mut Project) -> Result<Option<MidiFxUndoRecord>, MidiFxError> {
        let Some(record) = self.undo_stack.last().cloned() else {
            return Ok(None);
        };
        undo_midi_fx_record(project, &record)?;
        self.undo_stack.pop();
        self.redo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn redo(&mut self, project: &mut Project) -> Result<Option<MidiFxUndoRecord>, MidiFxError> {
        let Some(record) = self.redo_stack.last().cloned() else {
            return Ok(None);
        };
        redo_midi_fx_record(project, &record)?;
        self.redo_stack.pop();
        self.undo_stack.push(record.clone());
        Ok(Some(record))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}
