use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::id::{BusId, ClipId, NoteId, ProjectRevision, SendId, TrackId};
use crate::model::{BusSend, MidiClip, MidiNote, MixerBus, Project, Track};
use crate::patch::PatchGraph;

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
    BusAdded {
        bus_id: BusId,
    },
    BusRemoved {
        bus_id: BusId,
    },
    BusUpdated {
        bus_id: BusId,
    },
    BusFxUpdated {
        bus_id: BusId,
    },
    TrackSendAdded {
        track_id: TrackId,
        send_id: SendId,
    },
    TrackSendRemoved {
        track_id: TrackId,
        send_id: SendId,
    },
    TrackSendUpdated {
        track_id: TrackId,
        send_id: SendId,
    },
    MasterFxUpdated,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldChange {
    pub entity_kind: String,
    pub entity_id: String,
    pub path: String,
    pub before: Option<serde_json::Value>,
    pub after: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffSummary {
    pub project_metadata_changed: bool,
    pub tracks_added: usize,
    pub tracks_removed: usize,
    pub tracks_updated: usize,
    pub clips_added: usize,
    pub clips_removed: usize,
    pub clips_updated: usize,
    pub notes_added: usize,
    pub notes_removed: usize,
    pub notes_updated: usize,
    pub patch_changes: usize,
    pub buses_added: usize,
    pub buses_removed: usize,
    pub buses_updated: usize,
    pub sends_added: usize,
    pub sends_removed: usize,
    pub sends_updated: usize,
    pub master_fx_changed: bool,
    pub total_field_changes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailedProjectDiff {
    pub before_revision: ProjectRevision,
    pub after_revision: ProjectRevision,
    pub summary: DiffSummary,
    pub entity_changes: Vec<EntityChange>,
    pub field_changes: Vec<FieldChange>,
}

impl DetailedProjectDiff {
    pub fn is_empty(&self) -> bool {
        self.entity_changes.is_empty() && self.field_changes.is_empty()
    }
}

pub fn compute_project_diff(before: &Project, after: &Project) -> ProjectDiff {
    let mut changes = Vec::new();

    if before.name != after.name
        || before.timebase != after.timebase
        || before.loop_enabled != after.loop_enabled
        || before.loop_region != after.loop_region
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

    for &bus_id in before.buses.keys() {
        if !after.buses.contains_key(&bus_id) {
            changes.push(EntityChange::BusRemoved { bus_id });
        }
    }

    for (&bus_id, after_bus) in &after.buses {
        match before.buses.get(&bus_id) {
            None => {
                changes.push(EntityChange::BusAdded { bus_id });
            }
            Some(before_bus) => {
                diff_bus(bus_id, before_bus, after_bus, &mut changes);
            }
        }
    }

    if before.master_fx != after.master_fx {
        changes.push(EntityChange::MasterFxUpdated);
    }

    ProjectDiff {
        before_revision: before.revision,
        after_revision: after.revision,
        changes,
    }
}

pub fn compute_detailed_project_diff(before: &Project, after: &Project) -> DetailedProjectDiff {
    let entity_diff = compute_project_diff(before, after);
    let mut field_changes = Vec::new();

    push_field_if_changed(
        &mut field_changes,
        "project",
        "project",
        "name",
        &before.name,
        &after.name,
    );
    push_field_if_changed(
        &mut field_changes,
        "project",
        "project",
        "timebase",
        &before.timebase,
        &after.timebase,
    );
    push_field_if_changed(
        &mut field_changes,
        "project",
        "project",
        "loop_enabled",
        &before.loop_enabled,
        &after.loop_enabled,
    );
    push_field_if_changed(
        &mut field_changes,
        "project",
        "project",
        "loop_region",
        &before.loop_region,
        &after.loop_region,
    );
    diff_extra_fields(
        &mut field_changes,
        "project",
        "project",
        "extra_fields",
        &before.extra_fields,
        &after.extra_fields,
    );

    for (&track_id, before_track) in &before.tracks {
        if !after.tracks.contains_key(&track_id) {
            field_changes.push(FieldChange {
                entity_kind: "track".to_string(),
                entity_id: track_id.get().to_string(),
                path: format!("tracks.{}", track_id.get()),
                before: to_json_opt(before_track),
                after: None,
            });
        }
    }

    for (&track_id, after_track) in &after.tracks {
        let entity_id = track_id.get().to_string();
        match before.tracks.get(&track_id) {
            None => {
                field_changes.push(FieldChange {
                    entity_kind: "track".to_string(),
                    entity_id,
                    path: format!("tracks.{}", track_id.get()),
                    before: None,
                    after: to_json_opt(after_track),
                });
            }
            Some(before_track) => {
                diff_track_fields(track_id, before_track, after_track, &mut field_changes);
            }
        }
    }

    for (&bus_id, before_bus) in &before.buses {
        if !after.buses.contains_key(&bus_id) {
            field_changes.push(FieldChange {
                entity_kind: "bus".to_string(),
                entity_id: bus_id.get().to_string(),
                path: format!("buses.{}", bus_id.get()),
                before: to_json_opt(before_bus),
                after: None,
            });
        }
    }

    for (&bus_id, after_bus) in &after.buses {
        let entity_id = bus_id.get().to_string();
        match before.buses.get(&bus_id) {
            None => {
                field_changes.push(FieldChange {
                    entity_kind: "bus".to_string(),
                    entity_id,
                    path: format!("buses.{}", bus_id.get()),
                    before: None,
                    after: to_json_opt(after_bus),
                });
            }
            Some(before_bus) => {
                diff_bus_fields(bus_id, before_bus, after_bus, &mut field_changes);
            }
        }
    }

    match (&before.master_fx, &after.master_fx) {
        (None, None) => {}
        (Some(before_fx), None) => {
            field_changes.push(FieldChange {
                entity_kind: "master_fx".to_string(),
                entity_id: "master".to_string(),
                path: "master_fx".to_string(),
                before: to_json_opt(before_fx),
                after: None,
            });
        }
        (None, Some(after_fx)) => {
            field_changes.push(FieldChange {
                entity_kind: "master_fx".to_string(),
                entity_id: "master".to_string(),
                path: "master_fx".to_string(),
                before: None,
                after: to_json_opt(after_fx),
            });
        }
        (Some(before_fx), Some(after_fx)) => {
            diff_patch_fields(
                &mut field_changes,
                "master_fx",
                "master",
                "master_fx",
                before_fx,
                after_fx,
            );
        }
    }

    let summary = summarize_changes(&entity_diff.changes, field_changes.len());

    DetailedProjectDiff {
        before_revision: before.revision,
        after_revision: after.revision,
        summary,
        entity_changes: entity_diff.changes,
        field_changes,
    }
}

fn summarize_changes(entity_changes: &[EntityChange], total_field_changes: usize) -> DiffSummary {
    let mut summary = DiffSummary {
        total_field_changes,
        ..DiffSummary::default()
    };
    for change in entity_changes {
        match change {
            EntityChange::ProjectMetadataUpdated => summary.project_metadata_changed = true,
            EntityChange::TrackAdded { .. } => summary.tracks_added += 1,
            EntityChange::TrackRemoved { .. } => summary.tracks_removed += 1,
            EntityChange::TrackUpdated { .. } => summary.tracks_updated += 1,
            EntityChange::PatchUpdated { .. } | EntityChange::BusFxUpdated { .. } => {
                summary.patch_changes += 1;
            }
            EntityChange::ClipAdded { .. } => summary.clips_added += 1,
            EntityChange::ClipRemoved { .. } => summary.clips_removed += 1,
            EntityChange::ClipUpdated { .. } => summary.clips_updated += 1,
            EntityChange::NoteAdded { .. } => summary.notes_added += 1,
            EntityChange::NoteRemoved { .. } => summary.notes_removed += 1,
            EntityChange::NoteUpdated { .. } => summary.notes_updated += 1,
            EntityChange::BusAdded { .. } => summary.buses_added += 1,
            EntityChange::BusRemoved { .. } => summary.buses_removed += 1,
            EntityChange::BusUpdated { .. } => summary.buses_updated += 1,
            EntityChange::TrackSendAdded { .. } => summary.sends_added += 1,
            EntityChange::TrackSendRemoved { .. } => summary.sends_removed += 1,
            EntityChange::TrackSendUpdated { .. } => summary.sends_updated += 1,
            EntityChange::MasterFxUpdated => summary.master_fx_changed = true,
        }
    }
    summary
}

fn diff_track(track_id: TrackId, before: &Track, after: &Track, changes: &mut Vec<EntityChange>) {
    if before.name != after.name
        || before.mute != after.mute
        || before.solo != after.solo
        || before.gain_db != after.gain_db
        || before.pan != after.pan
        || before.color_index != after.color_index
        || before.output_target != after.output_target
        || before.extra_fields != after.extra_fields
    {
        changes.push(EntityChange::TrackUpdated { track_id });
    }

    if before.patch != after.patch {
        changes.push(EntityChange::PatchUpdated { track_id });
    }

    for &send_id in before.sends.keys() {
        if !after.sends.contains_key(&send_id) {
            changes.push(EntityChange::TrackSendRemoved { track_id, send_id });
        }
    }

    for (&send_id, after_send) in &after.sends {
        match before.sends.get(&send_id) {
            None => {
                changes.push(EntityChange::TrackSendAdded { track_id, send_id });
            }
            Some(before_send) => {
                if before_send != after_send {
                    changes.push(EntityChange::TrackSendUpdated { track_id, send_id });
                }
            }
        }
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

fn diff_bus(bus_id: BusId, before: &MixerBus, after: &MixerBus, changes: &mut Vec<EntityChange>) {
    if before.name != after.name
        || before.kind != after.kind
        || before.mute != after.mute
        || before.solo != after.solo
        || before.gain_db != after.gain_db
        || before.pan != after.pan
        || before.output_target != after.output_target
        || before.extra_fields != after.extra_fields
    {
        changes.push(EntityChange::BusUpdated { bus_id });
    }

    if before.fx_chain != after.fx_chain {
        changes.push(EntityChange::BusFxUpdated { bus_id });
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

fn diff_track_fields(
    track_id: TrackId,
    before: &Track,
    after: &Track,
    changes: &mut Vec<FieldChange>,
) {
    let id_str = track_id.get().to_string();
    let prefix = format!("tracks.{}", track_id.get());

    push_field_if_changed(
        changes,
        "track",
        &id_str,
        &format!("{prefix}.name"),
        &before.name,
        &after.name,
    );
    push_field_if_changed(
        changes,
        "track",
        &id_str,
        &format!("{prefix}.mute"),
        &before.mute,
        &after.mute,
    );
    push_field_if_changed(
        changes,
        "track",
        &id_str,
        &format!("{prefix}.solo"),
        &before.solo,
        &after.solo,
    );
    push_field_if_changed(
        changes,
        "track",
        &id_str,
        &format!("{prefix}.gain_db"),
        &before.gain_db,
        &after.gain_db,
    );
    push_field_if_changed(
        changes,
        "track",
        &id_str,
        &format!("{prefix}.pan"),
        &before.pan,
        &after.pan,
    );
    push_field_if_changed(
        changes,
        "track",
        &id_str,
        &format!("{prefix}.color_index"),
        &before.color_index,
        &after.color_index,
    );
    push_field_if_changed(
        changes,
        "track",
        &id_str,
        &format!("{prefix}.output_target"),
        &before.output_target,
        &after.output_target,
    );
    diff_extra_fields(
        changes,
        "track",
        &id_str,
        &format!("{prefix}.extra_fields"),
        &before.extra_fields,
        &after.extra_fields,
    );

    diff_patch_fields(
        changes,
        "patch",
        &id_str,
        &format!("{prefix}.patch"),
        &before.patch,
        &after.patch,
    );

    for (&send_id, before_send) in &before.sends {
        if !after.sends.contains_key(&send_id) {
            changes.push(FieldChange {
                entity_kind: "send".to_string(),
                entity_id: format!("{}:{}", track_id.get(), send_id.get()),
                path: format!("{prefix}.sends.{}", send_id.get()),
                before: to_json_opt(before_send),
                after: None,
            });
        }
    }

    for (&send_id, after_send) in &after.sends {
        match before.sends.get(&send_id) {
            None => {
                changes.push(FieldChange {
                    entity_kind: "send".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), send_id.get()),
                    path: format!("{prefix}.sends.{}", send_id.get()),
                    before: None,
                    after: to_json_opt(after_send),
                });
            }
            Some(before_send) => {
                diff_send_fields(track_id, send_id, before_send, after_send, changes);
            }
        }
    }

    for (&clip_id, before_clip) in &before.clips {
        if !after.clips.contains_key(&clip_id) {
            changes.push(FieldChange {
                entity_kind: "clip".to_string(),
                entity_id: format!("{}:{}", track_id.get(), clip_id.get()),
                path: format!("{prefix}.clips.{}", clip_id.get()),
                before: to_json_opt(before_clip),
                after: None,
            });
        }
    }

    for (&clip_id, after_clip) in &after.clips {
        match before.clips.get(&clip_id) {
            None => {
                changes.push(FieldChange {
                    entity_kind: "clip".to_string(),
                    entity_id: format!("{}:{}", track_id.get(), clip_id.get()),
                    path: format!("{prefix}.clips.{}", clip_id.get()),
                    before: None,
                    after: to_json_opt(after_clip),
                });
            }
            Some(before_clip) => {
                diff_clip_fields(track_id, clip_id, before_clip, after_clip, changes);
            }
        }
    }
}

fn diff_send_fields(
    track_id: TrackId,
    send_id: SendId,
    before: &BusSend,
    after: &BusSend,
    changes: &mut Vec<FieldChange>,
) {
    let entity_id = format!("{}:{}", track_id.get(), send_id.get());
    let prefix = format!("tracks.{}.sends.{}", track_id.get(), send_id.get());
    push_field_if_changed(
        changes,
        "send",
        &entity_id,
        &format!("{prefix}.target_bus"),
        &before.target_bus,
        &after.target_bus,
    );
    push_field_if_changed(
        changes,
        "send",
        &entity_id,
        &format!("{prefix}.gain_db"),
        &before.gain_db,
        &after.gain_db,
    );
    push_field_if_changed(
        changes,
        "send",
        &entity_id,
        &format!("{prefix}.tap"),
        &before.tap,
        &after.tap,
    );
    push_field_if_changed(
        changes,
        "send",
        &entity_id,
        &format!("{prefix}.enabled"),
        &before.enabled,
        &after.enabled,
    );
    diff_extra_fields(
        changes,
        "send",
        &entity_id,
        &format!("{prefix}.extra_fields"),
        &before.extra_fields,
        &after.extra_fields,
    );
}

fn diff_bus_fields(
    bus_id: BusId,
    before: &MixerBus,
    after: &MixerBus,
    changes: &mut Vec<FieldChange>,
) {
    let id_str = bus_id.get().to_string();
    let prefix = format!("buses.{}", bus_id.get());

    push_field_if_changed(
        changes,
        "bus",
        &id_str,
        &format!("{prefix}.name"),
        &before.name,
        &after.name,
    );
    push_field_if_changed(
        changes,
        "bus",
        &id_str,
        &format!("{prefix}.kind"),
        &before.kind,
        &after.kind,
    );
    push_field_if_changed(
        changes,
        "bus",
        &id_str,
        &format!("{prefix}.mute"),
        &before.mute,
        &after.mute,
    );
    push_field_if_changed(
        changes,
        "bus",
        &id_str,
        &format!("{prefix}.solo"),
        &before.solo,
        &after.solo,
    );
    push_field_if_changed(
        changes,
        "bus",
        &id_str,
        &format!("{prefix}.gain_db"),
        &before.gain_db,
        &after.gain_db,
    );
    push_field_if_changed(
        changes,
        "bus",
        &id_str,
        &format!("{prefix}.pan"),
        &before.pan,
        &after.pan,
    );
    push_field_if_changed(
        changes,
        "bus",
        &id_str,
        &format!("{prefix}.output_target"),
        &before.output_target,
        &after.output_target,
    );
    diff_extra_fields(
        changes,
        "bus",
        &id_str,
        &format!("{prefix}.extra_fields"),
        &before.extra_fields,
        &after.extra_fields,
    );
    diff_patch_fields(
        changes,
        "bus_fx",
        &id_str,
        &format!("{prefix}.fx_chain"),
        &before.fx_chain,
        &after.fx_chain,
    );
}

fn diff_clip_fields(
    track_id: TrackId,
    clip_id: ClipId,
    before: &MidiClip,
    after: &MidiClip,
    changes: &mut Vec<FieldChange>,
) {
    let entity_id = format!("{}:{}", track_id.get(), clip_id.get());
    let prefix = format!("tracks.{}.clips.{}", track_id.get(), clip_id.get());

    push_field_if_changed(
        changes,
        "clip",
        &entity_id,
        &format!("{prefix}.name"),
        &before.name,
        &after.name,
    );
    push_field_if_changed(
        changes,
        "clip",
        &entity_id,
        &format!("{prefix}.start"),
        &before.start,
        &after.start,
    );
    push_field_if_changed(
        changes,
        "clip",
        &entity_id,
        &format!("{prefix}.duration"),
        &before.duration,
        &after.duration,
    );
    diff_extra_fields(
        changes,
        "clip",
        &entity_id,
        &format!("{prefix}.extra_fields"),
        &before.extra_fields,
        &after.extra_fields,
    );

    for (&note_id, before_note) in &before.notes {
        if !after.notes.contains_key(&note_id) {
            changes.push(FieldChange {
                entity_kind: "note".to_string(),
                entity_id: format!("{}:{}:{}", track_id.get(), clip_id.get(), note_id.get()),
                path: format!("{prefix}.notes.{}", note_id.get()),
                before: to_json_opt(before_note),
                after: None,
            });
        }
    }

    for (&note_id, after_note) in &after.notes {
        match before.notes.get(&note_id) {
            None => {
                changes.push(FieldChange {
                    entity_kind: "note".to_string(),
                    entity_id: format!("{}:{}:{}", track_id.get(), clip_id.get(), note_id.get()),
                    path: format!("{prefix}.notes.{}", note_id.get()),
                    before: None,
                    after: to_json_opt(after_note),
                });
            }
            Some(before_note) => {
                diff_note_fields(track_id, clip_id, note_id, before_note, after_note, changes);
            }
        }
    }
}

fn diff_note_fields(
    track_id: TrackId,
    clip_id: ClipId,
    note_id: NoteId,
    before: &MidiNote,
    after: &MidiNote,
    changes: &mut Vec<FieldChange>,
) {
    let entity_id = format!("{}:{}:{}", track_id.get(), clip_id.get(), note_id.get());
    let prefix = format!(
        "tracks.{}.clips.{}.notes.{}",
        track_id.get(),
        clip_id.get(),
        note_id.get()
    );

    push_field_if_changed(
        changes,
        "note",
        &entity_id,
        &format!("{prefix}.start_offset"),
        &before.start_offset,
        &after.start_offset,
    );
    push_field_if_changed(
        changes,
        "note",
        &entity_id,
        &format!("{prefix}.duration"),
        &before.duration,
        &after.duration,
    );
    push_field_if_changed(
        changes,
        "note",
        &entity_id,
        &format!("{prefix}.pitch"),
        &before.pitch,
        &after.pitch,
    );
    push_field_if_changed(
        changes,
        "note",
        &entity_id,
        &format!("{prefix}.velocity"),
        &before.velocity,
        &after.velocity,
    );
    diff_extra_fields(
        changes,
        "note",
        &entity_id,
        &format!("{prefix}.extra_fields"),
        &before.extra_fields,
        &after.extra_fields,
    );
}

fn diff_patch_fields(
    changes: &mut Vec<FieldChange>,
    entity_kind: &str,
    entity_id: &str,
    prefix: &str,
    before: &PatchGraph,
    after: &PatchGraph,
) {
    push_field_if_changed(
        changes,
        entity_kind,
        entity_id,
        &format!("{prefix}.output_node"),
        &before.output_node,
        &after.output_node,
    );

    for (&node_id, before_node) in &before.nodes {
        if !after.nodes.contains_key(&node_id) {
            changes.push(FieldChange {
                entity_kind: entity_kind.to_string(),
                entity_id: entity_id.to_string(),
                path: format!("{prefix}.nodes.{}", node_id.get()),
                before: to_json_opt(before_node),
                after: None,
            });
        }
    }

    for (&node_id, after_node) in &after.nodes {
        let node_prefix = format!("{prefix}.nodes.{}", node_id.get());
        match before.nodes.get(&node_id) {
            None => {
                changes.push(FieldChange {
                    entity_kind: entity_kind.to_string(),
                    entity_id: entity_id.to_string(),
                    path: node_prefix,
                    before: None,
                    after: to_json_opt(after_node),
                });
            }
            Some(before_node) => {
                push_field_if_changed(
                    changes,
                    entity_kind,
                    entity_id,
                    &format!("{node_prefix}.kind"),
                    &before_node.kind,
                    &after_node.kind,
                );
                push_field_if_changed(
                    changes,
                    entity_kind,
                    entity_id,
                    &format!("{node_prefix}.bypass"),
                    &before_node.bypass,
                    &after_node.bypass,
                );
                for (key, before_val) in &before_node.params {
                    if !after_node.params.contains_key(key) {
                        changes.push(FieldChange {
                            entity_kind: entity_kind.to_string(),
                            entity_id: entity_id.to_string(),
                            path: format!("{node_prefix}.params.{}", key.as_str()),
                            before: to_json_opt(before_val),
                            after: None,
                        });
                    }
                }
                for (key, after_val) in &after_node.params {
                    match before_node.params.get(key) {
                        None => {
                            changes.push(FieldChange {
                                entity_kind: entity_kind.to_string(),
                                entity_id: entity_id.to_string(),
                                path: format!("{node_prefix}.params.{}", key.as_str()),
                                before: None,
                                after: to_json_opt(after_val),
                            });
                        }
                        Some(before_val) => {
                            push_field_if_changed(
                                changes,
                                entity_kind,
                                entity_id,
                                &format!("{node_prefix}.params.{}", key.as_str()),
                                before_val,
                                after_val,
                            );
                        }
                    }
                }
                diff_extra_fields(
                    changes,
                    entity_kind,
                    entity_id,
                    &format!("{node_prefix}.extra_fields"),
                    &before_node.extra_fields,
                    &after_node.extra_fields,
                );
            }
        }
    }

    for (&edge_id, before_edge) in &before.edges {
        if !after.edges.contains_key(&edge_id) {
            changes.push(FieldChange {
                entity_kind: entity_kind.to_string(),
                entity_id: entity_id.to_string(),
                path: format!("{prefix}.edges.{}", edge_id.get()),
                before: to_json_opt(before_edge),
                after: None,
            });
        }
    }

    for (&edge_id, after_edge) in &after.edges {
        let edge_path = format!("{prefix}.edges.{}", edge_id.get());
        match before.edges.get(&edge_id) {
            None => {
                changes.push(FieldChange {
                    entity_kind: entity_kind.to_string(),
                    entity_id: entity_id.to_string(),
                    path: edge_path,
                    before: None,
                    after: to_json_opt(after_edge),
                });
            }
            Some(before_edge) => {
                push_field_if_changed(
                    changes,
                    entity_kind,
                    entity_id,
                    &edge_path,
                    before_edge,
                    after_edge,
                );
            }
        }
    }

    diff_extra_fields(
        changes,
        entity_kind,
        entity_id,
        &format!("{prefix}.extra_fields"),
        &before.extra_fields,
        &after.extra_fields,
    );
}

fn diff_extra_fields(
    changes: &mut Vec<FieldChange>,
    entity_kind: &str,
    entity_id: &str,
    prefix: &str,
    before: &BTreeMap<String, serde_json::Value>,
    after: &BTreeMap<String, serde_json::Value>,
) {
    for (key, before_val) in before {
        if !after.contains_key(key) {
            changes.push(FieldChange {
                entity_kind: entity_kind.to_string(),
                entity_id: entity_id.to_string(),
                path: format!("{prefix}.{key}"),
                before: Some(before_val.clone()),
                after: None,
            });
        }
    }
    for (key, after_val) in after {
        match before.get(key) {
            None => {
                changes.push(FieldChange {
                    entity_kind: entity_kind.to_string(),
                    entity_id: entity_id.to_string(),
                    path: format!("{prefix}.{key}"),
                    before: None,
                    after: Some(after_val.clone()),
                });
            }
            Some(before_val) => {
                if before_val != after_val {
                    changes.push(FieldChange {
                        entity_kind: entity_kind.to_string(),
                        entity_id: entity_id.to_string(),
                        path: format!("{prefix}.{key}"),
                        before: Some(before_val.clone()),
                        after: Some(after_val.clone()),
                    });
                }
            }
        }
    }
}

fn push_field_if_changed<T: PartialEq + Serialize>(
    changes: &mut Vec<FieldChange>,
    entity_kind: &str,
    entity_id: &str,
    path: &str,
    before: &T,
    after: &T,
) {
    if before != after {
        changes.push(FieldChange {
            entity_kind: entity_kind.to_string(),
            entity_id: entity_id.to_string(),
            path: path.to_string(),
            before: to_json_opt(before),
            after: to_json_opt(after),
        });
    }
}

fn to_json_opt<T: Serialize>(value: &T) -> Option<serde_json::Value> {
    serde_json::to_value(value).ok()
}
