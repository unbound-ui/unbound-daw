use std::collections::BTreeMap;

use crate::id::NoteId;
use crate::model::{MidiClip, MidiVelocity};
use crate::mpe_expression::error::MpeExpressionError;
use crate::mpe_expression::model::{ClipMpeExpressionStore, NoteExpression};
use crate::mpe_expression::velocity::VelocityDeltaBatch;

pub const DEFAULT_MPE_HISTORY_LIMIT: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub struct MpeExpressionUndoRecord {
    pub label: String,
    pub velocity_before: BTreeMap<NoteId, u8>,
    pub velocity_after: BTreeMap<NoteId, u8>,
    pub expression_before: BTreeMap<NoteId, Option<NoteExpression>>,
    pub expression_after: BTreeMap<NoteId, Option<NoteExpression>>,
}

impl MpeExpressionUndoRecord {
    pub fn from_velocity_batch(label: impl Into<String>, batch: VelocityDeltaBatch) -> Self {
        Self {
            label: label.into(),
            velocity_before: batch.before,
            velocity_after: batch.after,
            expression_before: BTreeMap::new(),
            expression_after: BTreeMap::new(),
        }
    }

    pub fn from_note_expression(
        label: impl Into<String>,
        note_id: NoteId,
        before: Option<NoteExpression>,
        after: Option<NoteExpression>,
    ) -> Self {
        let mut expression_before = BTreeMap::new();
        let mut expression_after = BTreeMap::new();
        expression_before.insert(note_id, before);
        expression_after.insert(note_id, after);
        Self {
            label: label.into(),
            velocity_before: BTreeMap::new(),
            velocity_after: BTreeMap::new(),
            expression_before,
            expression_after,
        }
    }

    fn apply_state(
        clip: &mut MidiClip,
        store: &mut ClipMpeExpressionStore,
        velocities: &BTreeMap<NoteId, u8>,
        expressions: &BTreeMap<NoteId, Option<NoteExpression>>,
    ) -> Result<(), MpeExpressionError> {
        for (&note_id, &vel) in velocities {
            let midi_vel = MidiVelocity::new(vel).map_err(|_| MpeExpressionError::OutOfRange {
                field: "velocity",
                value: f64::from(vel),
                min: 1.0,
                max: 127.0,
            })?;
            if let Some(note) = clip.notes.get_mut(&note_id) {
                note.velocity = midi_vel;
            }
        }
        for (&note_id, expr) in expressions {
            match expr {
                Some(value) => {
                    store.notes.insert(note_id, value.clone());
                }
                None => {
                    store.notes.remove(&note_id);
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeExpressionHistory {
    undo_stack: Vec<MpeExpressionUndoRecord>,
    redo_stack: Vec<MpeExpressionUndoRecord>,
    max_entries: usize,
}

impl Default for MpeExpressionHistory {
    fn default() -> Self {
        Self::new(DEFAULT_MPE_HISTORY_LIMIT)
    }
}

impl MpeExpressionHistory {
    pub fn new(max_entries: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_entries: max_entries.max(1),
        }
    }

    pub fn push(&mut self, record: MpeExpressionUndoRecord) {
        if self.undo_stack.len() >= self.max_entries {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(record);
        self.redo_stack.clear();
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

    pub fn undo(
        &mut self,
        clip: &mut MidiClip,
        store: &mut ClipMpeExpressionStore,
    ) -> Result<String, MpeExpressionError> {
        let record = self
            .undo_stack
            .pop()
            .ok_or(MpeExpressionError::NothingToUndo)?;
        MpeExpressionUndoRecord::apply_state(
            clip,
            store,
            &record.velocity_before,
            &record.expression_before,
        )?;
        let label = record.label.clone();
        self.redo_stack.push(record);
        Ok(label)
    }

    pub fn redo(
        &mut self,
        clip: &mut MidiClip,
        store: &mut ClipMpeExpressionStore,
    ) -> Result<String, MpeExpressionError> {
        let record = self
            .redo_stack
            .pop()
            .ok_or(MpeExpressionError::NothingToRedo)?;
        MpeExpressionUndoRecord::apply_state(
            clip,
            store,
            &record.velocity_after,
            &record.expression_after,
        )?;
        let label = record.label.clone();
        self.undo_stack.push(record);
        Ok(label)
    }
}
