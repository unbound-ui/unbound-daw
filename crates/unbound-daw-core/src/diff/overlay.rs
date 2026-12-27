use serde::Serialize;

use crate::id::{BusId, PatchNodeId, PreviewSessionId, TrackId};
use crate::model::{MixerBus, Project, Track};
use crate::patch::PatchGraph;
use crate::preview::PreviewSlot;

use super::fields::{compute_detailed_project_diff, to_json_opt};
use super::types::{
    DiffOverlaySnapshot, GhostChangeKind, GhostClipOverlay, GhostNoteOverlay, GhostParamOverlay,
};

pub fn build_diff_overlay_snapshot(
    before: &Project,
    after: &Project,
    session_id: Option<PreviewSessionId>,
    active_slot: Option<PreviewSlot>,
) -> DiffOverlaySnapshot {
    let detailed = compute_detailed_project_diff(before, after);
    let bpm_change = if before.timebase.bpm_milli() != after.timebase.bpm_milli() {
        Some((
            before.timebase.bpm_milli().get(),
            after.timebase.bpm_milli().get(),
        ))
    } else {
        None
    };

    let mut clip_overlays = Vec::new();
    let mut note_overlays = Vec::new();
    let mut param_overlays = Vec::new();

    for (&track_id, before_track) in &before.tracks {
        if !after.tracks.contains_key(&track_id) {
            for (&clip_id, before_clip) in &before_track.clips {
                clip_overlays.push(GhostClipOverlay {
                    track_id,
                    clip_id,
                    change: GhostChangeKind::Removed,
                    before_start: Some(before_clip.start),
                    before_duration: Some(before_clip.duration),
                    after_start: None,
                    after_duration: None,
                });
                for (&note_id, before_note) in &before_clip.notes {
                    note_overlays.push(GhostNoteOverlay {
                        track_id,
                        clip_id,
                        note_id,
                        change: GhostChangeKind::Removed,
                        before: Some(before_note.clone()),
                        after: None,
                    });
                }
            }
        }
    }

    for (&track_id, after_track) in &after.tracks {
        match before.tracks.get(&track_id) {
            None => {
                for (&clip_id, after_clip) in &after_track.clips {
                    clip_overlays.push(GhostClipOverlay {
                        track_id,
                        clip_id,
                        change: GhostChangeKind::Added,
                        before_start: None,
                        before_duration: None,
                        after_start: Some(after_clip.start),
                        after_duration: Some(after_clip.duration),
                    });
                    for (&note_id, after_note) in &after_clip.notes {
                        note_overlays.push(GhostNoteOverlay {
                            track_id,
                            clip_id,
                            note_id,
                            change: GhostChangeKind::Added,
                            before: None,
                            after: Some(after_note.clone()),
                        });
                    }
                }
            }
            Some(before_track) => {
                collect_track_overlay_changes(
                    track_id,
                    before_track,
                    after_track,
                    &mut clip_overlays,
                    &mut note_overlays,
                    &mut param_overlays,
                );
            }
        }
    }

    for (&bus_id, after_bus) in &after.buses {
        if let Some(before_bus) = before.buses.get(&bus_id) {
            collect_bus_overlay_changes(bus_id, before_bus, after_bus, &mut param_overlays);
        }
    }

    if let (Some(before_fx), Some(after_fx)) = (&before.master_fx, &after.master_fx) {
        collect_patch_param_overlays(
            "master_fx",
            "master",
            before_fx,
            after_fx,
            &mut param_overlays,
        );
    }

    DiffOverlaySnapshot {
        session_id,
        before_revision: before.revision,
        after_revision: after.revision,
        active_slot,
        summary: detailed.summary,
        bpm_change,
        clip_overlays,
        note_overlays,
        param_overlays,
    }
}

fn collect_track_overlay_changes(
    track_id: TrackId,
    before: &Track,
    after: &Track,
    clip_overlays: &mut Vec<GhostClipOverlay>,
    note_overlays: &mut Vec<GhostNoteOverlay>,
    param_overlays: &mut Vec<GhostParamOverlay>,
) {
    let entity_id = track_id.get().to_string();
    push_param_overlay_if_changed(
        param_overlays,
        "track",
        &entity_id,
        None,
        "gain_db",
        &before.gain_db,
        &after.gain_db,
    );
    push_param_overlay_if_changed(
        param_overlays,
        "track",
        &entity_id,
        None,
        "pan",
        &before.pan,
        &after.pan,
    );
    push_param_overlay_if_changed(
        param_overlays,
        "track",
        &entity_id,
        None,
        "mute",
        &before.mute,
        &after.mute,
    );
    push_param_overlay_if_changed(
        param_overlays,
        "track",
        &entity_id,
        None,
        "solo",
        &before.solo,
        &after.solo,
    );

    for (&send_id, before_send) in &before.sends {
        let send_entity_id = format!("{}:{}", track_id.get(), send_id.get());
        if !after.sends.contains_key(&send_id) {
            param_overlays.push(GhostParamOverlay {
                scope: "send".to_string(),
                entity_id: send_entity_id,
                node_id: None,
                path: "gain_db".to_string(),
                change: GhostChangeKind::Removed,
                before: to_json_opt(&before_send.gain_db),
                after: None,
            });
        }
    }

    for (&send_id, after_send) in &after.sends {
        let send_entity_id = format!("{}:{}", track_id.get(), send_id.get());
        match before.sends.get(&send_id) {
            None => {
                param_overlays.push(GhostParamOverlay {
                    scope: "send".to_string(),
                    entity_id: send_entity_id,
                    node_id: None,
                    path: "gain_db".to_string(),
                    change: GhostChangeKind::Added,
                    before: None,
                    after: to_json_opt(&after_send.gain_db),
                });
            }
            Some(before_send) => {
                push_param_overlay_if_changed(
                    param_overlays,
                    "send",
                    &send_entity_id,
                    None,
                    "gain_db",
                    &before_send.gain_db,
                    &after_send.gain_db,
                );
                push_param_overlay_if_changed(
                    param_overlays,
                    "send",
                    &send_entity_id,
                    None,
                    "enabled",
                    &before_send.enabled,
                    &after_send.enabled,
                );
            }
        }
    }

    collect_patch_param_overlays(
        "track_patch",
        &entity_id,
        &before.patch,
        &after.patch,
        param_overlays,
    );

    for (&clip_id, before_clip) in &before.clips {
        if !after.clips.contains_key(&clip_id) {
            clip_overlays.push(GhostClipOverlay {
                track_id,
                clip_id,
                change: GhostChangeKind::Removed,
                before_start: Some(before_clip.start),
                before_duration: Some(before_clip.duration),
                after_start: None,
                after_duration: None,
            });
            for (&note_id, before_note) in &before_clip.notes {
                note_overlays.push(GhostNoteOverlay {
                    track_id,
                    clip_id,
                    note_id,
                    change: GhostChangeKind::Removed,
                    before: Some(before_note.clone()),
                    after: None,
                });
            }
        }
    }

    for (&clip_id, after_clip) in &after.clips {
        match before.clips.get(&clip_id) {
            None => {
                clip_overlays.push(GhostClipOverlay {
                    track_id,
                    clip_id,
                    change: GhostChangeKind::Added,
                    before_start: None,
                    before_duration: None,
                    after_start: Some(after_clip.start),
                    after_duration: Some(after_clip.duration),
                });
                for (&note_id, after_note) in &after_clip.notes {
                    note_overlays.push(GhostNoteOverlay {
                        track_id,
                        clip_id,
                        note_id,
                        change: GhostChangeKind::Added,
                        before: None,
                        after: Some(after_note.clone()),
                    });
                }
            }
            Some(before_clip) => {
                if before_clip.start != after_clip.start
                    || before_clip.duration != after_clip.duration
                    || before_clip.name != after_clip.name
                {
                    clip_overlays.push(GhostClipOverlay {
                        track_id,
                        clip_id,
                        change: GhostChangeKind::Modified,
                        before_start: Some(before_clip.start),
                        before_duration: Some(before_clip.duration),
                        after_start: Some(after_clip.start),
                        after_duration: Some(after_clip.duration),
                    });
                }
                for (&note_id, before_note) in &before_clip.notes {
                    if !after_clip.notes.contains_key(&note_id) {
                        note_overlays.push(GhostNoteOverlay {
                            track_id,
                            clip_id,
                            note_id,
                            change: GhostChangeKind::Removed,
                            before: Some(before_note.clone()),
                            after: None,
                        });
                    }
                }
                for (&note_id, after_note) in &after_clip.notes {
                    match before_clip.notes.get(&note_id) {
                        None => {
                            note_overlays.push(GhostNoteOverlay {
                                track_id,
                                clip_id,
                                note_id,
                                change: GhostChangeKind::Added,
                                before: None,
                                after: Some(after_note.clone()),
                            });
                        }
                        Some(before_note) => {
                            if before_note != after_note {
                                note_overlays.push(GhostNoteOverlay {
                                    track_id,
                                    clip_id,
                                    note_id,
                                    change: GhostChangeKind::Modified,
                                    before: Some(before_note.clone()),
                                    after: Some(after_note.clone()),
                                });
                            }
                        }
                    }
                }
            }
        }
    }
}

fn collect_bus_overlay_changes(
    bus_id: BusId,
    before: &MixerBus,
    after: &MixerBus,
    param_overlays: &mut Vec<GhostParamOverlay>,
) {
    let entity_id = bus_id.get().to_string();
    push_param_overlay_if_changed(
        param_overlays,
        "bus",
        &entity_id,
        None,
        "gain_db",
        &before.gain_db,
        &after.gain_db,
    );
    push_param_overlay_if_changed(
        param_overlays,
        "bus",
        &entity_id,
        None,
        "pan",
        &before.pan,
        &after.pan,
    );
    push_param_overlay_if_changed(
        param_overlays,
        "bus",
        &entity_id,
        None,
        "mute",
        &before.mute,
        &after.mute,
    );
    push_param_overlay_if_changed(
        param_overlays,
        "bus",
        &entity_id,
        None,
        "solo",
        &before.solo,
        &after.solo,
    );
    collect_patch_param_overlays(
        "bus_fx",
        &entity_id,
        &before.fx_chain,
        &after.fx_chain,
        param_overlays,
    );
}

fn collect_patch_param_overlays(
    scope: &str,
    entity_id: &str,
    before: &PatchGraph,
    after: &PatchGraph,
    overlays: &mut Vec<GhostParamOverlay>,
) {
    for (&node_id, before_node) in &before.nodes {
        if !after.nodes.contains_key(&node_id) {
            for (key, before_val) in &before_node.params {
                overlays.push(GhostParamOverlay {
                    scope: scope.to_string(),
                    entity_id: entity_id.to_string(),
                    node_id: Some(node_id),
                    path: key.as_str().to_string(),
                    change: GhostChangeKind::Removed,
                    before: to_json_opt(before_val),
                    after: None,
                });
            }
        }
    }

    for (&node_id, after_node) in &after.nodes {
        match before.nodes.get(&node_id) {
            None => {
                for (key, after_val) in &after_node.params {
                    overlays.push(GhostParamOverlay {
                        scope: scope.to_string(),
                        entity_id: entity_id.to_string(),
                        node_id: Some(node_id),
                        path: key.as_str().to_string(),
                        change: GhostChangeKind::Added,
                        before: None,
                        after: to_json_opt(after_val),
                    });
                }
            }
            Some(before_node) => {
                push_param_overlay_if_changed(
                    overlays,
                    scope,
                    entity_id,
                    Some(node_id),
                    "bypass",
                    &before_node.bypass,
                    &after_node.bypass,
                );
                for (key, before_val) in &before_node.params {
                    if !after_node.params.contains_key(key) {
                        overlays.push(GhostParamOverlay {
                            scope: scope.to_string(),
                            entity_id: entity_id.to_string(),
                            node_id: Some(node_id),
                            path: key.as_str().to_string(),
                            change: GhostChangeKind::Removed,
                            before: to_json_opt(before_val),
                            after: None,
                        });
                    }
                }
                for (key, after_val) in &after_node.params {
                    match before_node.params.get(key) {
                        None => {
                            overlays.push(GhostParamOverlay {
                                scope: scope.to_string(),
                                entity_id: entity_id.to_string(),
                                node_id: Some(node_id),
                                path: key.as_str().to_string(),
                                change: GhostChangeKind::Added,
                                before: None,
                                after: to_json_opt(after_val),
                            });
                        }
                        Some(before_val) => {
                            push_param_overlay_if_changed(
                                overlays,
                                scope,
                                entity_id,
                                Some(node_id),
                                key.as_str(),
                                before_val,
                                after_val,
                            );
                        }
                    }
                }
            }
        }
    }
}

fn push_param_overlay_if_changed<T: PartialEq + Serialize>(
    overlays: &mut Vec<GhostParamOverlay>,
    scope: &str,
    entity_id: &str,
    node_id: Option<PatchNodeId>,
    path: &str,
    before: &T,
    after: &T,
) {
    if before != after {
        overlays.push(GhostParamOverlay {
            scope: scope.to_string(),
            entity_id: entity_id.to_string(),
            node_id,
            path: path.to_string(),
            change: GhostChangeKind::Modified,
            before: to_json_opt(before),
            after: to_json_opt(after),
        });
    }
}
