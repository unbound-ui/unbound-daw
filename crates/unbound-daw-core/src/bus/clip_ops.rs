use std::collections::BTreeMap;

use crate::id::{ClipId, NoteId, TrackId};
use crate::model::{MidiClip, MidiNote, ModelError, Project};
use crate::timebase::{Tick, TickDuration};

use super::error::BusError;

pub(super) fn apply_split_midi_clip(
    project: &mut Project,
    track_id: TrackId,
    clip_id: ClipId,
    split_tick: Tick,
    right_clip_id: ClipId,
    split_note_ids: &BTreeMap<NoteId, NoteId>,
) -> Result<(), BusError> {
    project.id_allocator.ensure_above(right_clip_id.get())?;
    let track = project
        .tracks
        .get_mut(&track_id)
        .ok_or(BusError::TrackNotFound(track_id))?;
    if track.clips.contains_key(&right_clip_id) {
        return Err(BusError::DuplicateClipId {
            track_id,
            clip_id: right_clip_id,
        });
    }
    let source = track
        .clips
        .get(&clip_id)
        .ok_or(BusError::ClipNotFound { track_id, clip_id })?
        .clone();
    let clip_range = source.tick_range()?;
    if split_tick <= clip_range.start() || split_tick >= clip_range.end() {
        return Err(BusError::InvalidClipSplitPoint {
            track_id,
            clip_id,
            split_tick,
        });
    }

    let left_offset = split_tick.get() - clip_range.start().get();
    let left_duration = TickDuration::new(left_offset).map_err(ModelError::from)?;
    let right_duration =
        TickDuration::new(clip_range.end().get() - split_tick.get()).map_err(ModelError::from)?;

    let mut left_notes = BTreeMap::new();
    let mut right_notes = BTreeMap::new();
    let mut allocated_note_ids = Vec::new();

    for (&note_id, note) in &source.notes {
        let note_start = note.start_offset.get();
        let note_end = note.end_offset()?.get();
        if note_end <= left_offset {
            left_notes.insert(note_id, note.clone());
        } else if note_start >= left_offset {
            let mut moved = note.clone();
            moved.start_offset = Tick::new(note_start - left_offset);
            right_notes.insert(note_id, moved);
        } else {
            let new_note_id =
                *split_note_ids
                    .get(&note_id)
                    .ok_or(BusError::MissingSplitNoteId {
                        track_id,
                        clip_id,
                        note_id,
                    })?;
            allocated_note_ids.push(new_note_id);
            if right_notes.contains_key(&new_note_id) || left_notes.contains_key(&new_note_id) {
                return Err(BusError::DuplicateNoteId {
                    track_id,
                    clip_id: right_clip_id,
                    note_id: new_note_id,
                });
            }
            let mut left_part = note.clone();
            left_part.duration =
                TickDuration::new(left_offset - note_start).map_err(ModelError::from)?;
            left_notes.insert(note_id, left_part);

            let right_part = MidiNote {
                id: new_note_id,
                start_offset: Tick::ZERO,
                duration: TickDuration::new(note_end - left_offset).map_err(ModelError::from)?,
                pitch: note.pitch,
                velocity: note.velocity,
                extra_fields: note.extra_fields.clone(),
            };
            right_notes.insert(new_note_id, right_part);
        }
    }

    for new_note_id in allocated_note_ids {
        project.id_allocator.ensure_above(new_note_id.get())?;
    }

    let track = project
        .tracks
        .get_mut(&track_id)
        .ok_or(BusError::TrackNotFound(track_id))?;
    if let Some(left_clip) = track.clips.get_mut(&clip_id) {
        left_clip.duration = left_duration;
        left_clip.notes = left_notes;
    }
    track.clips.insert(
        right_clip_id,
        MidiClip {
            id: right_clip_id,
            name: source.name,
            start: split_tick,
            duration: right_duration,
            notes: right_notes,
            extra_fields: source.extra_fields,
        },
    );
    Ok(())
}

pub(super) fn apply_duplicate_midi_clip(
    project: &mut Project,
    track_id: TrackId,
    source_clip_id: ClipId,
    new_clip_id: ClipId,
    target_start: Tick,
    note_id_map: &BTreeMap<NoteId, NoteId>,
) -> Result<(), BusError> {
    project.id_allocator.ensure_above(new_clip_id.get())?;
    let source = {
        let track = project
            .tracks
            .get(&track_id)
            .ok_or(BusError::TrackNotFound(track_id))?;
        if track.clips.contains_key(&new_clip_id) {
            return Err(BusError::DuplicateClipId {
                track_id,
                clip_id: new_clip_id,
            });
        }
        track
            .clips
            .get(&source_clip_id)
            .ok_or(BusError::ClipNotFound {
                track_id,
                clip_id: source_clip_id,
            })?
            .clone()
    };

    let mut duplicated_notes = BTreeMap::new();
    for (&old_note_id, note) in &source.notes {
        let new_note_id =
            *note_id_map
                .get(&old_note_id)
                .ok_or(BusError::MissingDuplicateNoteId {
                    track_id,
                    clip_id: source_clip_id,
                    note_id: old_note_id,
                })?;
        if duplicated_notes.contains_key(&new_note_id) {
            return Err(BusError::DuplicateNoteId {
                track_id,
                clip_id: new_clip_id,
                note_id: new_note_id,
            });
        }
        project.id_allocator.ensure_above(new_note_id.get())?;
        let mut cloned = note.clone();
        cloned.id = new_note_id;
        duplicated_notes.insert(new_note_id, cloned);
    }

    let track = project
        .tracks
        .get_mut(&track_id)
        .ok_or(BusError::TrackNotFound(track_id))?;
    track.clips.insert(
        new_clip_id,
        MidiClip {
            id: new_clip_id,
            name: source.name,
            start: target_start,
            duration: source.duration,
            notes: duplicated_notes,
            extra_fields: source.extra_fields,
        },
    );
    Ok(())
}
