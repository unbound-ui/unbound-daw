use std::collections::BTreeMap;

use crate::automation::{AutomationLane, AutomationTarget};
use crate::id::TrackId;
use crate::model::{MidiClip, Project, Track};
use crate::patch::{NodeKindId, PatchGraph, PatchNode};
use crate::session_merge_review::error::SessionMergeReviewError;
use crate::session_merge_review::types::{SelectiveImportReport, TrackImportMask};

pub fn import_selected_tracks(
    target: &mut Project,
    source: &Project,
    selected_tracks: &BTreeMap<TrackId, TrackImportMask>,
) -> Result<SelectiveImportReport, SessionMergeReviewError> {
    let mut report = SelectiveImportReport::default();

    for (&src_track_id, &mask) in selected_tracks {
        let src_track = source
            .tracks
            .get(&src_track_id)
            .ok_or(SessionMergeReviewError::SourceTrackNotFound(src_track_id))?;

        let target_track_id = if target.tracks.contains_key(&src_track_id) {
            report.updated_existing_tracks += 1;
            src_track_id
        } else {
            let new_id = target
                .id_allocator
                .allocate_track()
                .map_err(|e| SessionMergeReviewError::IdAllocation(e.to_string()))?;
            let mut new_track = create_skeleton_track(target, new_id, src_track)?;
            if mask.mixer_gain_pan {
                new_track.gain_db = src_track.gain_db;
                new_track.pan = src_track.pan;
            }
            if mask.plugin_chain {
                new_track.patch = src_track.patch.clone();
            }
            if mask.bus_sends {
                new_track.sends = src_track.sends.clone();
            }
            target.tracks.insert(new_id, new_track);
            report.created_new_tracks += 1;
            new_id
        };

        report
            .remapped_track_ids
            .insert(src_track_id, target_track_id);

        if mask.midi_clips {
            let mut remapped_clips = BTreeMap::new();
            for clip in src_track.clips.values() {
                let new_clip_id = target
                    .id_allocator
                    .allocate_clip()
                    .map_err(|e| SessionMergeReviewError::IdAllocation(e.to_string()))?;
                let mut new_notes = BTreeMap::new();
                for note in clip.notes.values() {
                    let new_note_id = target
                        .id_allocator
                        .allocate_note()
                        .map_err(|e| SessionMergeReviewError::IdAllocation(e.to_string()))?;
                    let mut cloned_note = note.clone();
                    cloned_note.id = new_note_id;
                    new_notes.insert(new_note_id, cloned_note);
                }
                let new_clip = MidiClip {
                    id: new_clip_id,
                    name: clip.name.clone(),
                    start: clip.start,
                    duration: clip.duration,
                    notes: new_notes,
                    extra_fields: clip.extra_fields.clone(),
                };
                remapped_clips.insert(new_clip_id, new_clip);
                report.imported_midi_clips += 1;
            }
            if let Some(dst) = target.tracks.get_mut(&target_track_id) {
                dst.clips = remapped_clips;
            }
        }

        if mask.audio_clips {
            let mut remapped_audio = BTreeMap::new();
            for clip in src_track.audio_clips.values() {
                let new_clip_id = target
                    .id_allocator
                    .allocate_audio_clip()
                    .map_err(|e| SessionMergeReviewError::IdAllocation(e.to_string()))?;
                let mut cloned = clip.clone();
                cloned.id = new_clip_id;
                if let Some(asset) = source.audio_assets.get(&clip.asset_id) {
                    target
                        .audio_assets
                        .entry(clip.asset_id)
                        .or_insert_with(|| asset.clone());
                }
                remapped_audio.insert(new_clip_id, cloned);
                report.imported_audio_clips += 1;
            }
            if let Some(dst) = target.tracks.get_mut(&target_track_id) {
                dst.audio_clips = remapped_audio;
            }
        }

        if mask.mixer_gain_pan
            && let Some(dst) = target.tracks.get_mut(&target_track_id)
        {
            dst.gain_db = src_track.gain_db;
            dst.pan = src_track.pan;
        }

        if mask.plugin_chain
            && let Some(dst) = target.tracks.get_mut(&target_track_id)
        {
            dst.patch = src_track.patch.clone();
        }

        if mask.bus_sends
            && let Some(dst) = target.tracks.get_mut(&target_track_id)
        {
            dst.sends = src_track.sends.clone();
        }

        if mask.automation_lanes {
            let src_lanes: Vec<AutomationLane> = source
                .automation_lanes
                .values()
                .filter(|lane| lane_belongs_to_track(&lane.target, src_track_id))
                .cloned()
                .collect();
            for lane in src_lanes {
                let new_lane_id = target
                    .id_allocator
                    .allocate_automation_lane()
                    .map_err(|e| SessionMergeReviewError::IdAllocation(e.to_string()))?;
                let mut new_points = BTreeMap::new();
                for pt in lane.points.values() {
                    let new_pt_id = target
                        .id_allocator
                        .allocate_automation_point()
                        .map_err(|e| SessionMergeReviewError::IdAllocation(e.to_string()))?;
                    let mut cloned_pt = pt.clone();
                    cloned_pt.id = new_pt_id;
                    new_points.insert(new_pt_id, cloned_pt);
                }
                let remapped_target = remap_lane_target(&lane.target, target_track_id);
                target.automation_lanes.insert(
                    new_lane_id,
                    AutomationLane {
                        id: new_lane_id,
                        target: remapped_target,
                        enabled: lane.enabled,
                        points: new_points,
                        extra_fields: lane.extra_fields,
                    },
                );
                report.imported_automation_lanes += 1;
            }
        }
    }

    Ok(report)
}

fn create_skeleton_track(
    target: &mut Project,
    new_id: TrackId,
    src_track: &Track,
) -> Result<Track, SessionMergeReviewError> {
    let out_id = target
        .id_allocator
        .allocate_patch_node()
        .map_err(|e| SessionMergeReviewError::IdAllocation(e.to_string()))?;
    let kind = NodeKindId::new("output")
        .map_err(|e| SessionMergeReviewError::Serialization(e.to_string()))?;
    let out_node = PatchNode {
        id: out_id,
        kind,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    Ok(Track {
        id: new_id,
        name: src_track.name.clone(),
        mute: src_track.mute,
        solo: src_track.solo,
        gain_db: src_track.gain_db,
        pan: src_track.pan,
        color_index: src_track.color_index,
        output_target: src_track.output_target,
        sends: BTreeMap::new(),
        record_arm: src_track.record_arm.clone(),
        patch: PatchGraph::new(out_node),
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        freeze_state: src_track.freeze_state.clone(),
        extra_fields: src_track.extra_fields.clone(),
    })
}

pub(crate) fn lane_belongs_to_track(target: &AutomationTarget, track_id: TrackId) -> bool {
    match target {
        AutomationTarget::TrackGainDb { track_id: tid }
        | AutomationTarget::TrackPan { track_id: tid }
        | AutomationTarget::TrackSendGainDb { track_id: tid, .. }
        | AutomationTarget::TrackNodeParam { track_id: tid, .. } => *tid == track_id,
        AutomationTarget::BusGainDb { .. }
        | AutomationTarget::BusPan { .. }
        | AutomationTarget::BusNodeParam { .. }
        | AutomationTarget::MasterNodeParam { .. } => false,
    }
}

fn remap_lane_target(target: &AutomationTarget, new_track_id: TrackId) -> AutomationTarget {
    match target {
        AutomationTarget::TrackGainDb { .. } => AutomationTarget::TrackGainDb {
            track_id: new_track_id,
        },
        AutomationTarget::TrackPan { .. } => AutomationTarget::TrackPan {
            track_id: new_track_id,
        },
        AutomationTarget::TrackSendGainDb { send_id, .. } => AutomationTarget::TrackSendGainDb {
            track_id: new_track_id,
            send_id: *send_id,
        },
        AutomationTarget::TrackNodeParam {
            node_id, param_key, ..
        } => AutomationTarget::TrackNodeParam {
            track_id: new_track_id,
            node_id: *node_id,
            param_key: param_key.clone(),
        },
        other => other.clone(),
    }
}
