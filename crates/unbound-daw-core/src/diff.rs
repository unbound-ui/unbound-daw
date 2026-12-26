use serde::{Deserialize, Serialize};

use crate::id::{ClipId, NoteId, ProjectRevision, TrackId};
use crate::model::{MidiClip, Project, Track};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EntityChange {
    ProjectMetadataUpdated,
    TrackAdded {
        track_id: TrackId,
    },
    TrackRemoved {
        track_id: TrackId,
    },
    TrackUpdated {
        track_id: TrackId,
    },
    PatchUpdated {
        track_id: TrackId,
    },
    ClipAdded {
        track_id: TrackId,
        clip_id: ClipId,
    },
    ClipRemoved {
        track_id: TrackId,
        clip_id: ClipId,
    },
    ClipUpdated {
        track_id: TrackId,
        clip_id: ClipId,
    },
    NoteAdded {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    NoteRemoved {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    NoteUpdated {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectDiff {
    pub before_revision: ProjectRevision,
    pub after_revision: ProjectRevision,
    pub changes: Vec<EntityChange>,
}

impl ProjectDiff {
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }
}

pub fn compute_project_diff(before: &Project, after: &Project) -> ProjectDiff {
    let mut changes = Vec::new();

    if before.name != after.name
        || before.timebase != after.timebase
        || before.extra_fields != after.extra_fields
    {
        changes.push(EntityChange::ProjectMetadataUpdated);
    }

    for &track_id in before.tracks.keys() {
        if !after.tracks.contains_key(&track_id) {
            changes.push(EntityChange::TrackRemoved { track_id });
        }
    }

    for (&track_id, after_track) in &after.tracks {
        match before.tracks.get(&track_id) {
            None => {
                changes.push(EntityChange::TrackAdded { track_id });
            }
            Some(before_track) => {
                diff_track(track_id, before_track, after_track, &mut changes);
            }
        }
    }

    ProjectDiff {
        before_revision: before.revision,
        after_revision: after.revision,
        changes,
    }
}

fn diff_track(track_id: TrackId, before: &Track, after: &Track, changes: &mut Vec<EntityChange>) {
    if before.name != after.name
        || before.mute != after.mute
        || before.solo != after.solo
        || before.gain_db != after.gain_db
        || before.pan != after.pan
        || before.extra_fields != after.extra_fields
    {
        changes.push(EntityChange::TrackUpdated { track_id });
    }

    if before.patch != after.patch {
        changes.push(EntityChange::PatchUpdated { track_id });
    }

    for &clip_id in before.clips.keys() {
        if !after.clips.contains_key(&clip_id) {
            changes.push(EntityChange::ClipRemoved { track_id, clip_id });
        }
    }

    for (&clip_id, after_clip) in &after.clips {
        match before.clips.get(&clip_id) {
            None => {
                changes.push(EntityChange::ClipAdded { track_id, clip_id });
            }
            Some(before_clip) => {
                diff_clip(track_id, clip_id, before_clip, after_clip, changes);
            }
        }
    }
}

fn diff_clip(
    track_id: TrackId,
    clip_id: ClipId,
    before: &MidiClip,
    after: &MidiClip,
    changes: &mut Vec<EntityChange>,
) {
    if before.name != after.name
        || before.start != after.start
        || before.duration != after.duration
        || before.extra_fields != after.extra_fields
    {
        changes.push(EntityChange::ClipUpdated { track_id, clip_id });
    }

    for &note_id in before.notes.keys() {
        if !after.notes.contains_key(&note_id) {
            changes.push(EntityChange::NoteRemoved {
                track_id,
                clip_id,
                note_id,
            });
        }
    }

    for (&note_id, after_note) in &after.notes {
        match before.notes.get(&note_id) {
            None => {
                changes.push(EntityChange::NoteAdded {
                    track_id,
                    clip_id,
                    note_id,
                });
            }
            Some(before_note) => {
                if before_note != after_note {
                    changes.push(EntityChange::NoteUpdated {
                        track_id,
                        clip_id,
                        note_id,
                    });
                }
            }
        }
    }
}
