use crate::id::{BusId, ClipId, TrackId};
use crate::model::{MidiClip, MixerBus, Project, Track};

use super::types::{DiffSummary, EntityChange, ProjectDiff};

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
                let before_meta = before.group_bus_meta.get(&bus_id);
                let after_meta = after.group_bus_meta.get(&bus_id);
                diff_bus(
                    bus_id,
                    before_bus,
                    after_bus,
                    before_meta != after_meta,
                    &mut changes,
                );
            }
        }
    }

    if before.master_fx != after.master_fx {
        changes.push(EntityChange::MasterFxUpdated);
    }

    for &lane_id in before.automation_lanes.keys() {
        if !after.automation_lanes.contains_key(&lane_id) {
            changes.push(EntityChange::AutomationLaneRemoved { lane_id });
        }
    }

    for (&lane_id, after_lane) in &after.automation_lanes {
        match before.automation_lanes.get(&lane_id) {
            None => {
                changes.push(EntityChange::AutomationLaneAdded { lane_id });
            }
            Some(before_lane) => {
                if before_lane != after_lane {
                    changes.push(EntityChange::AutomationLaneUpdated { lane_id });
                }
            }
        }
    }

    for &modulator_id in before.modulators.keys() {
        if !after.modulators.contains_key(&modulator_id) {
            changes.push(EntityChange::ModulatorRemoved { modulator_id });
        }
    }

    for (&modulator_id, after_mod) in &after.modulators {
        match before.modulators.get(&modulator_id) {
            None => {
                changes.push(EntityChange::ModulatorAdded { modulator_id });
            }
            Some(before_mod) => {
                if before_mod != after_mod {
                    changes.push(EntityChange::ModulatorUpdated { modulator_id });
                }
            }
        }
    }

    for &route_id in before.modulation_routes.keys() {
        if !after.modulation_routes.contains_key(&route_id) {
            changes.push(EntityChange::ModulationRouteRemoved { route_id });
        }
    }

    for (&route_id, after_route) in &after.modulation_routes {
        match before.modulation_routes.get(&route_id) {
            None => {
                changes.push(EntityChange::ModulationRouteAdded { route_id });
            }
            Some(before_route) => {
                if before_route != after_route {
                    changes.push(EntityChange::ModulationRouteUpdated { route_id });
                }
            }
        }
    }

    ProjectDiff {
        before_revision: before.revision,
        after_revision: after.revision,
        changes,
    }
}

pub(super) fn summarize_changes(
    entity_changes: &[EntityChange],
    total_field_changes: usize,
) -> DiffSummary {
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
            EntityChange::AutomationLaneAdded { .. } => summary.automation_lanes_added += 1,
            EntityChange::AutomationLaneRemoved { .. } => summary.automation_lanes_removed += 1,
            EntityChange::AutomationLaneUpdated { .. } => summary.automation_lanes_updated += 1,
            EntityChange::ModulatorAdded { .. } => summary.modulators_added += 1,
            EntityChange::ModulatorRemoved { .. } => summary.modulators_removed += 1,
            EntityChange::ModulatorUpdated { .. } => summary.modulators_updated += 1,
            EntityChange::ModulationRouteAdded { .. } => summary.modulation_routes_added += 1,
            EntityChange::ModulationRouteRemoved { .. } => summary.modulation_routes_removed += 1,
            EntityChange::ModulationRouteUpdated { .. } => summary.modulation_routes_updated += 1,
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

fn diff_bus(
    bus_id: BusId,
    before: &MixerBus,
    after: &MixerBus,
    meta_changed: bool,
    changes: &mut Vec<EntityChange>,
) {
    if meta_changed
        || before.name != after.name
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
