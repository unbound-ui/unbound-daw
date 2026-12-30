use std::collections::BTreeSet;

use crate::model::{Project, Track};
use crate::project_alternatives::error::ProjectAlternativesError;
use crate::project_alternatives::types::{
    AutomationDiffEntry, AutomationDiffKind, MidiNoteDiffEntry, MidiNoteDiffKind,
    MixerChainDiffEntry, MixerChainDiffKind, ProjectAlternativesDocument, SemanticDiffSummary,
    SemanticProjectDiff, SnapshotId, TrackDiffEntry, TrackDiffKind,
};

pub fn compute_semantic_project_diff(
    doc: &ProjectAlternativesDocument,
    from_snapshot: SnapshotId,
    to_snapshot: SnapshotId,
) -> Result<SemanticProjectDiff, ProjectAlternativesError> {
    let from_project = doc.reconstruct_project(from_snapshot)?;
    let to_project = doc.reconstruct_project(to_snapshot)?;
    Ok(diff_projects(
        from_snapshot,
        to_snapshot,
        &from_project,
        &to_project,
    ))
}

fn diff_projects(
    from_snapshot: SnapshotId,
    to_snapshot: SnapshotId,
    from_project: &Project,
    to_project: &Project,
) -> SemanticProjectDiff {
    let mut track_changes = Vec::new();
    let mut midi_note_changes = Vec::new();
    let mut automation_changes = Vec::new();
    let mut mixer_chain_changes = Vec::new();

    let mut all_track_ids = BTreeSet::new();
    for &id in from_project.tracks.keys() {
        all_track_ids.insert(id);
    }
    for &id in to_project.tracks.keys() {
        all_track_ids.insert(id);
    }

    for track_id in all_track_ids {
        match (
            from_project.tracks.get(&track_id),
            to_project.tracks.get(&track_id),
        ) {
            (None, Some(to_track)) => {
                track_changes.push(TrackDiffEntry {
                    track_id,
                    kind: TrackDiffKind::Added,
                    from_name: None,
                    to_name: Some(to_track.name.as_str().to_string()),
                    detail_zh: format!("新增轨道「{}」", to_track.name.as_str()),
                });
                collect_added_track_notes(to_track, &mut midi_note_changes);
            }
            (Some(from_track), None) => {
                track_changes.push(TrackDiffEntry {
                    track_id,
                    kind: TrackDiffKind::Removed,
                    from_name: Some(from_track.name.as_str().to_string()),
                    to_name: None,
                    detail_zh: format!("删除轨道「{}」", from_track.name.as_str()),
                });
                collect_removed_track_notes(from_track, &mut midi_note_changes);
            }
            (Some(from_track), Some(to_track)) => {
                diff_existing_track(
                    from_track,
                    to_track,
                    &mut track_changes,
                    &mut midi_note_changes,
                    &mut mixer_chain_changes,
                );
            }
            (None, None) => {}
        }
    }

    diff_automation_lanes(from_project, to_project, &mut automation_changes);

    let summary = SemanticDiffSummary {
        track_change_count: track_changes.len(),
        midi_note_change_count: midi_note_changes.len(),
        automation_change_count: automation_changes.len(),
        mixer_chain_change_count: mixer_chain_changes.len(),
    };

    SemanticProjectDiff {
        from_snapshot,
        to_snapshot,
        track_changes,
        midi_note_changes,
        automation_changes,
        mixer_chain_changes,
        summary,
    }
}

fn collect_added_track_notes(track: &Track, out: &mut Vec<MidiNoteDiffEntry>) {
    for (&clip_id, clip) in &track.clips {
        for (&note_id, note) in &clip.notes {
            out.push(MidiNoteDiffEntry {
                track_id: track.id,
                clip_id,
                note_id,
                kind: MidiNoteDiffKind::Added,
                delta_pitch: i16::from(note.pitch.get()),
                delta_velocity: i16::from(note.velocity.get()),
                delta_start_tick: note.start_offset.get() as i64,
                delta_duration_tick: note.duration.get() as i64,
            });
        }
    }
}

fn collect_removed_track_notes(track: &Track, out: &mut Vec<MidiNoteDiffEntry>) {
    for (&clip_id, clip) in &track.clips {
        for (&note_id, note) in &clip.notes {
            out.push(MidiNoteDiffEntry {
                track_id: track.id,
                clip_id,
                note_id,
                kind: MidiNoteDiffKind::Removed,
                delta_pitch: -i16::from(note.pitch.get()),
                delta_velocity: -i16::from(note.velocity.get()),
                delta_start_tick: -(note.start_offset.get() as i64),
                delta_duration_tick: -(note.duration.get() as i64),
            });
        }
    }
}

fn diff_existing_track(
    from_track: &Track,
    to_track: &Track,
    track_changes: &mut Vec<TrackDiffEntry>,
    midi_note_changes: &mut Vec<MidiNoteDiffEntry>,
    mixer_chain_changes: &mut Vec<MixerChainDiffEntry>,
) {
    if from_track.name != to_track.name {
        track_changes.push(TrackDiffEntry {
            track_id: from_track.id,
            kind: TrackDiffKind::Renamed,
            from_name: Some(from_track.name.as_str().to_string()),
            to_name: Some(to_track.name.as_str().to_string()),
            detail_zh: format!(
                "轨道更名：「{}」→「{}」",
                from_track.name.as_str(),
                to_track.name.as_str()
            ),
        });
    }

    if from_track.mute != to_track.mute
        || from_track.solo != to_track.solo
        || from_track.freeze_state != to_track.freeze_state
    {
        track_changes.push(TrackDiffEntry {
            track_id: from_track.id,
            kind: TrackDiffKind::StateChanged,
            from_name: Some(from_track.name.as_str().to_string()),
            to_name: Some(to_track.name.as_str().to_string()),
            detail_zh: "轨道静音、独奏或冻结状态已变更".to_string(),
        });
    }

    diff_track_notes(from_track, to_track, midi_note_changes);
    diff_track_mixer_and_patch(from_track, to_track, mixer_chain_changes);
}

fn diff_track_notes(from_track: &Track, to_track: &Track, out: &mut Vec<MidiNoteDiffEntry>) {
    let mut clip_ids = BTreeSet::new();
    for &cid in from_track.clips.keys() {
        clip_ids.insert(cid);
    }
    for &cid in to_track.clips.keys() {
        clip_ids.insert(cid);
    }

    for clip_id in clip_ids {
        match (from_track.clips.get(&clip_id), to_track.clips.get(&clip_id)) {
            (None, Some(to_clip)) => {
                for (&note_id, note) in &to_clip.notes {
                    out.push(MidiNoteDiffEntry {
                        track_id: from_track.id,
                        clip_id,
                        note_id,
                        kind: MidiNoteDiffKind::Added,
                        delta_pitch: i16::from(note.pitch.get()),
                        delta_velocity: i16::from(note.velocity.get()),
                        delta_start_tick: note.start_offset.get() as i64,
                        delta_duration_tick: note.duration.get() as i64,
                    });
                }
            }
            (Some(from_clip), None) => {
                for (&note_id, note) in &from_clip.notes {
                    out.push(MidiNoteDiffEntry {
                        track_id: from_track.id,
                        clip_id,
                        note_id,
                        kind: MidiNoteDiffKind::Removed,
                        delta_pitch: -i16::from(note.pitch.get()),
                        delta_velocity: -i16::from(note.velocity.get()),
                        delta_start_tick: -(note.start_offset.get() as i64),
                        delta_duration_tick: -(note.duration.get() as i64),
                    });
                }
            }
            (Some(from_clip), Some(to_clip)) => {
                let mut note_ids = BTreeSet::new();
                for &nid in from_clip.notes.keys() {
                    note_ids.insert(nid);
                }
                for &nid in to_clip.notes.keys() {
                    note_ids.insert(nid);
                }
                for note_id in note_ids {
                    match (from_clip.notes.get(&note_id), to_clip.notes.get(&note_id)) {
                        (None, Some(to_note)) => {
                            out.push(MidiNoteDiffEntry {
                                track_id: from_track.id,
                                clip_id,
                                note_id,
                                kind: MidiNoteDiffKind::Added,
                                delta_pitch: i16::from(to_note.pitch.get()),
                                delta_velocity: i16::from(to_note.velocity.get()),
                                delta_start_tick: to_note.start_offset.get() as i64,
                                delta_duration_tick: to_note.duration.get() as i64,
                            });
                        }
                        (Some(from_note), None) => {
                            out.push(MidiNoteDiffEntry {
                                track_id: from_track.id,
                                clip_id,
                                note_id,
                                kind: MidiNoteDiffKind::Removed,
                                delta_pitch: -i16::from(from_note.pitch.get()),
                                delta_velocity: -i16::from(from_note.velocity.get()),
                                delta_start_tick: -(from_note.start_offset.get() as i64),
                                delta_duration_tick: -(from_note.duration.get() as i64),
                            });
                        }
                        (Some(from_note), Some(to_note)) => {
                            let dp =
                                i16::from(to_note.pitch.get()) - i16::from(from_note.pitch.get());
                            let dv = i16::from(to_note.velocity.get())
                                - i16::from(from_note.velocity.get());
                            let ds = to_note.start_offset.get() as i64
                                - from_note.start_offset.get() as i64;
                            let dd =
                                to_note.duration.get() as i64 - from_note.duration.get() as i64;
                            if dp != 0 || dv != 0 || ds != 0 || dd != 0 {
                                out.push(MidiNoteDiffEntry {
                                    track_id: from_track.id,
                                    clip_id,
                                    note_id,
                                    kind: MidiNoteDiffKind::Modified,
                                    delta_pitch: dp,
                                    delta_velocity: dv,
                                    delta_start_tick: ds,
                                    delta_duration_tick: dd,
                                });
                            }
                        }
                        (None, None) => {}
                    }
                }
            }
            (None, None) => {}
        }
    }
}

fn diff_track_mixer_and_patch(
    from_track: &Track,
    to_track: &Track,
    out: &mut Vec<MixerChainDiffEntry>,
) {
    if (from_track.gain_db.get() - to_track.gain_db.get()).abs() > 1e-9 {
        out.push(MixerChainDiffEntry {
            track_id: from_track.id,
            node_id: None,
            kind: MixerChainDiffKind::TrackGainChanged,
            field_key: "gain_db".to_string(),
            from_value: format!("{:+.2} dB", from_track.gain_db.get()),
            to_value: format!("{:+.2} dB", to_track.gain_db.get()),
        });
    }

    if (from_track.pan.get() - to_track.pan.get()).abs() > 1e-9 {
        out.push(MixerChainDiffEntry {
            track_id: from_track.id,
            node_id: None,
            kind: MixerChainDiffKind::TrackPanChanged,
            field_key: "pan".to_string(),
            from_value: format!("{:+.2}", from_track.pan.get()),
            to_value: format!("{:+.2}", to_track.pan.get()),
        });
    }

    let mut send_ids = BTreeSet::new();
    for &sid in from_track.sends.keys() {
        send_ids.insert(sid);
    }
    for &sid in to_track.sends.keys() {
        send_ids.insert(sid);
    }
    for sid in send_ids {
        let from_s = from_track.sends.get(&sid);
        let to_s = to_track.sends.get(&sid);
        if from_s != to_s {
            out.push(MixerChainDiffEntry {
                track_id: from_track.id,
                node_id: None,
                kind: MixerChainDiffKind::SendChanged,
                field_key: format!("send.{}", sid.get()),
                from_value: from_s
                    .map(|s| format!("{:+.1} dB", s.gain_db.get()))
                    .unwrap_or_else(|| "无".to_string()),
                to_value: to_s
                    .map(|s| format!("{:+.1} dB", s.gain_db.get()))
                    .unwrap_or_else(|| "无".to_string()),
            });
        }
    }

    let mut node_ids = BTreeSet::new();
    for &nid in from_track.patch.nodes.keys() {
        node_ids.insert(nid);
    }
    for &nid in to_track.patch.nodes.keys() {
        node_ids.insert(nid);
    }
    for nid in node_ids {
        match (
            from_track.patch.nodes.get(&nid),
            to_track.patch.nodes.get(&nid),
        ) {
            (None, Some(to_node)) => {
                out.push(MixerChainDiffEntry {
                    track_id: from_track.id,
                    node_id: Some(nid),
                    kind: MixerChainDiffKind::PluginNodeAdded,
                    field_key: to_node.kind.as_str().to_string(),
                    from_value: "无".to_string(),
                    to_value: to_node.kind.as_str().to_string(),
                });
            }
            (Some(from_node), None) => {
                out.push(MixerChainDiffEntry {
                    track_id: from_track.id,
                    node_id: Some(nid),
                    kind: MixerChainDiffKind::PluginNodeRemoved,
                    field_key: from_node.kind.as_str().to_string(),
                    from_value: from_node.kind.as_str().to_string(),
                    to_value: "无".to_string(),
                });
            }
            (Some(from_node), Some(to_node)) => {
                let mut keys = BTreeSet::new();
                for k in from_node.params.keys() {
                    keys.insert(k.clone());
                }
                for k in to_node.params.keys() {
                    keys.insert(k.clone());
                }
                for key in keys {
                    let fv = from_node.params.get(&key);
                    let tv = to_node.params.get(&key);
                    if fv != tv {
                        out.push(MixerChainDiffEntry {
                            track_id: from_track.id,
                            node_id: Some(nid),
                            kind: MixerChainDiffKind::PluginParamChanged,
                            field_key: key.as_str().to_string(),
                            from_value: format!("{fv:?}"),
                            to_value: format!("{tv:?}"),
                        });
                    }
                }
            }
            (None, None) => {}
        }
    }

    if from_track.patch.edges != to_track.patch.edges {
        out.push(MixerChainDiffEntry {
            track_id: from_track.id,
            node_id: None,
            kind: MixerChainDiffKind::PluginTopologyChanged,
            field_key: "patch.edges".to_string(),
            from_value: format!("{} 条连线", from_track.patch.edges.len()),
            to_value: format!("{} 条连线", to_track.patch.edges.len()),
        });
    }
}

fn diff_automation_lanes(
    from_project: &Project,
    to_project: &Project,
    out: &mut Vec<AutomationDiffEntry>,
) {
    let mut lane_ids = BTreeSet::new();
    for &lid in from_project.automation_lanes.keys() {
        lane_ids.insert(lid);
    }
    for &lid in to_project.automation_lanes.keys() {
        lane_ids.insert(lid);
    }

    for lane_id in lane_ids {
        match (
            from_project.automation_lanes.get(&lane_id),
            to_project.automation_lanes.get(&lane_id),
        ) {
            (None, Some(to_lane)) => {
                out.push(AutomationDiffEntry {
                    lane_id,
                    target: to_lane.target.clone(),
                    kind: AutomationDiffKind::LaneAdded,
                    changed_point_count: to_lane.points.len(),
                    max_abs_value_delta: 0.0,
                });
            }
            (Some(from_lane), None) => {
                out.push(AutomationDiffEntry {
                    lane_id,
                    target: from_lane.target.clone(),
                    kind: AutomationDiffKind::LaneRemoved,
                    changed_point_count: from_lane.points.len(),
                    max_abs_value_delta: 0.0,
                });
            }
            (Some(from_lane), Some(to_lane)) => {
                let mut point_ids = BTreeSet::new();
                for &pid in from_lane.points.keys() {
                    point_ids.insert(pid);
                }
                for &pid in to_lane.points.keys() {
                    point_ids.insert(pid);
                }
                let mut changed_point_count = 0usize;
                let mut max_abs_value_delta = 0.0f64;
                for pid in point_ids {
                    match (from_lane.points.get(&pid), to_lane.points.get(&pid)) {
                        (Some(fp), Some(tp)) => {
                            if fp != tp {
                                changed_point_count += 1;
                                let dv = (tp.value.get() - fp.value.get()).abs();
                                if dv > max_abs_value_delta {
                                    max_abs_value_delta = dv;
                                }
                            }
                        }
                        (None, Some(_)) | (Some(_), None) => {
                            changed_point_count += 1;
                        }
                        (None, None) => {}
                    }
                }
                if changed_point_count > 0 || from_lane.enabled != to_lane.enabled {
                    out.push(AutomationDiffEntry {
                        lane_id,
                        target: to_lane.target.clone(),
                        kind: AutomationDiffKind::PointsChanged,
                        changed_point_count,
                        max_abs_value_delta,
                    });
                }
            }
            (None, None) => {}
        }
    }
}
