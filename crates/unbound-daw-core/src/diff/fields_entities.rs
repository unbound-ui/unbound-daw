use crate::id::{BusId, ClipId, NoteId, SendId, TrackId};
use crate::model::{BusSend, MidiClip, MidiNote, MixerBus, Track};

use super::fields::{diff_extra_fields, push_field_if_changed, to_json_opt};
use super::fields_graph::diff_patch_fields;
use super::types::FieldChange;

pub(super) fn diff_track_fields(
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

pub(super) fn diff_bus_fields(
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
